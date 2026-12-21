//! Casos de uso de la verificación en dos pasos: activarla, desactivarla, códigos de
//! recuperación y el segundo paso del login. La criptografía vive en `totp`.

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    dto::{PasswordAndCode, RecoveryCodes, TwoFactorSetup, TwoFactorStatus},
    repo,
    service::{self, NewSession},
    session, totp,
};
use crate::{
    error::{AppError, AppResult, FieldError},
    mail::{Email, Mailer},
};

/// Minutos que dura un login a medias (contraseña correcta, falta el código).
pub const CHALLENGE_TTL_MINUTES: i32 = 5;
/// Códigos incorrectos permitidos en un login a medias antes de pedir otra vez la contraseña.
pub const CHALLENGE_MAX_ATTEMPTS: i32 = 5;

fn now_unix() -> i64 {
    chrono::Utc::now().timestamp()
}

fn wrong_code() -> AppError {
    AppError::Validation(vec![FieldError {
        field: "code".into(),
        message: "El código no es correcto".into(),
    }])
}

fn login_expired(message: &str) -> AppError {
    AppError::BadRequest(message.into())
}

fn not_enabled() -> AppError {
    AppError::Conflict {
        message: "La verificación en dos pasos no está activada".into(),
        field: None,
    }
}

/// Comprueba el segundo factor de un usuario con 2FA activa: un código TOTP o uno de
/// recuperación. Lo que se usa queda gastado (el periodo TOTP o el código de recuperación).
async fn check_code(
    conn: &mut PgConnection,
    key: &[u8; 32],
    user_id: Uuid,
    code: &str,
) -> AppResult<bool> {
    let state = repo::totp_state(conn, user_id).await?;
    let (true, Some(encrypted)) = (state.enabled, state.secret) else {
        return Ok(false);
    };
    if let Some(number) = totp::parse_code(code) {
        let secret = totp::decrypt_secret(key, user_id, &encrypted)?;
        return match totp::verify(&secret, number, now_unix(), state.last_step)? {
            Some(step) => Ok(repo::advance_totp_step(conn, user_id, step).await?),
            None => Ok(false),
        };
    }
    let used = repo::consume_recovery_code(conn, user_id, &totp::hash_recovery_code(code)).await?;
    if used {
        let left = repo::remaining_recovery_codes(conn, user_id).await?;
        tracing::info!(%user_id, recovery_codes_left = left, "código de recuperación usado");
    }
    Ok(used)
}

fn notice(to: String, subject: &str, body: &str) -> Email {
    Email {
        to,
        subject: subject.into(),
        text: format!(
            "{body}\n\nSi no fuiste tú, cambia tu contraseña cuanto antes desde «Mi cuenta» \
             o con «¿Olvidaste tu contraseña?»."
        ),
    }
}

pub async fn status(pool: &PgPool, user_id: Uuid) -> AppResult<TwoFactorStatus> {
    let mut conn = pool.acquire().await?;
    let enabled = repo::totp_state(&mut conn, user_id).await?.enabled;
    let remaining =
        if enabled { repo::remaining_recovery_codes(&mut conn, user_id).await? } else { 0 };
    Ok(TwoFactorStatus { enabled, recovery_codes_remaining: remaining })
}

/// Primer paso de la activación: genera el secreto (cifrado en BD) y lo devuelve para la app.
/// Repetirlo sustituye el secreto anterior aún sin confirmar.
pub async fn setup(
    pool: &PgPool,
    key: &[u8; 32],
    user_id: Uuid,
    password: String,
) -> AppResult<TwoFactorSetup> {
    service::require_password(pool, user_id, password, "password").await?;
    let secret = totp::new_secret()?;
    let encrypted = totp::encrypt_secret(key, user_id, &secret)?;

    let mut conn = pool.acquire().await?;
    if !repo::set_pending_totp(&mut conn, user_id, &encrypted).await? {
        return Err(AppError::Conflict {
            message: "La verificación en dos pasos ya está activada".into(),
            field: None,
        });
    }
    let email = repo::find_user(&mut conn, user_id).await?.email;
    let secret_b32 = totp::base32(&secret);
    Ok(TwoFactorSetup { otpauth_uri: totp::otpauth_uri(&email, &secret_b32), secret: secret_b32 })
}

/// Segundo paso de la activación: el primer código de la app demuestra que el secreto
/// quedó bien guardado. Devuelve los códigos de recuperación y cierra las demás sesiones.
pub async fn enable(
    pool: &PgPool,
    mailer: &Mailer,
    key: &[u8; 32],
    user_id: Uuid,
    current_session: Uuid,
    code: &str,
) -> AppResult<RecoveryCodes> {
    let mut tx = pool.begin().await?;
    let state = repo::totp_state(&mut tx, user_id).await?;
    if state.enabled {
        return Err(AppError::Conflict {
            message: "La verificación en dos pasos ya está activada".into(),
            field: None,
        });
    }
    let Some(encrypted) = state.secret else {
        return Err(AppError::Conflict {
            message: "Empieza la activación de nuevo".into(),
            field: None,
        });
    };
    let secret = totp::decrypt_secret(key, user_id, &encrypted)?;
    let step = match totp::parse_code(code) {
        Some(number) => totp::verify(&secret, number, now_unix(), state.last_step)?,
        None => None,
    }
    .ok_or_else(wrong_code)?;
    if !repo::advance_totp_step(&mut tx, user_id, step).await? {
        return Err(wrong_code());
    }
    repo::enable_totp(&mut tx, user_id).await?;

    let codes = totp::new_recovery_codes()?;
    let hashes: Vec<Vec<u8>> = codes.iter().map(|c| totp::hash_recovery_code(c)).collect();
    repo::replace_recovery_codes(&mut tx, user_id, &hashes).await?;
    // Si alguien tenía una sesión robada, no la conserva con la 2FA recién activada.
    let closed = repo::revoke_other_sessions(&mut tx, user_id, current_session).await?;
    let email = repo::find_user(&mut tx, user_id).await?.email;
    tx.commit().await?;

    mailer.send_in_background(notice(
        email,
        "Verificación en dos pasos activada en ReservaPro",
        "Has activado la verificación en dos pasos: al iniciar sesión te pediremos un código \
         de tu app de autenticación.",
    ));
    tracing::info!(%user_id, closed_sessions = closed, "2FA activada");
    Ok(RecoveryCodes { recovery_codes: codes })
}

/// Desactiva la 2FA con la contraseña y un código (o uno de recuperación).
pub async fn disable(
    pool: &PgPool,
    mailer: &Mailer,
    key: &[u8; 32],
    user_id: Uuid,
    req: PasswordAndCode,
) -> AppResult<()> {
    service::require_password(pool, user_id, req.password, "password").await?;
    let mut tx = pool.begin().await?;
    if !repo::totp_state(&mut tx, user_id).await?.enabled {
        return Err(not_enabled());
    }
    if !check_code(&mut tx, key, user_id, &req.code).await? {
        return Err(wrong_code());
    }
    repo::disable_totp(&mut tx, user_id).await?;
    let email = repo::find_user(&mut tx, user_id).await?.email;
    tx.commit().await?;

    mailer.send_in_background(notice(
        email,
        "Verificación en dos pasos desactivada en ReservaPro",
        "Has desactivado la verificación en dos pasos: para entrar basta con tu contraseña.",
    ));
    tracing::info!(%user_id, "2FA desactivada");
    Ok(())
}

/// Sustituye los códigos de recuperación por diez nuevos.
pub async fn regenerate_recovery_codes(
    pool: &PgPool,
    key: &[u8; 32],
    user_id: Uuid,
    req: PasswordAndCode,
) -> AppResult<RecoveryCodes> {
    service::require_password(pool, user_id, req.password, "password").await?;
    let mut tx = pool.begin().await?;
    if !repo::totp_state(&mut tx, user_id).await?.enabled {
        return Err(not_enabled());
    }
    if !check_code(&mut tx, key, user_id, &req.code).await? {
        return Err(wrong_code());
    }
    let codes = totp::new_recovery_codes()?;
    let hashes: Vec<Vec<u8>> = codes.iter().map(|c| totp::hash_recovery_code(c)).collect();
    repo::replace_recovery_codes(&mut tx, user_id, &hashes).await?;
    tx.commit().await?;
    tracing::info!(%user_id, "códigos de recuperación regenerados");
    Ok(RecoveryCodes { recovery_codes: codes })
}

/// Crea un login a medias tras una contraseña correcta y devuelve el token de su cookie.
pub async fn start_login(conn: &mut PgConnection, user_id: Uuid) -> AppResult<String> {
    let (token, hash) = session::new_token()?;
    repo::insert_login_challenge(conn, user_id, &hash, CHALLENGE_TTL_MINUTES).await?;
    tracing::info!(%user_id, "contraseña correcta; falta el segundo paso");
    Ok(token)
}

/// Segundo paso del login: con el código correcto, abre la sesión.
pub async fn complete_login(
    pool: &PgPool,
    key: &[u8; 32],
    challenge_token: Option<&str>,
    code: &str,
    device: &str,
) -> AppResult<NewSession> {
    const EXPIRED: &str = "El inicio de sesión ha caducado; vuelve a introducir tu contraseña";
    let challenge_token = challenge_token.ok_or_else(|| login_expired(EXPIRED))?;
    let mut tx = pool.begin().await?;
    let challenge = repo::lock_login_challenge(&mut tx, &session::hash_token(challenge_token))
        .await?
        .ok_or_else(|| login_expired(EXPIRED))?;

    if !check_code(&mut tx, key, challenge.user_id, code).await? {
        let left =
            repo::fail_login_challenge(&mut tx, challenge.id, CHALLENGE_MAX_ATTEMPTS).await?;
        // El intento fallido cuenta aunque se responda con error.
        tx.commit().await?;
        tracing::info!(user_id = %challenge.user_id, attempts_left = left, "segundo paso fallido");
        return Err(if left == 0 {
            login_expired("Demasiados códigos incorrectos; vuelve a introducir tu contraseña")
        } else {
            wrong_code()
        });
    }

    repo::finish_login_challenge(&mut tx, challenge.id).await?;
    let tenant_id = repo::default_tenant_for(&mut tx, challenge.user_id).await?;
    let token = session::create(&mut tx, challenge.user_id, tenant_id, device).await?;
    tx.commit().await?;
    tracing::info!(user_id = %challenge.user_id, "login correcto con 2FA");
    Ok(NewSession { token, user_id: challenge.user_id, tenant_id })
}
