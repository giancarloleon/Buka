//! Casos de uso de autenticación. Sin conocimiento de HTTP ni de cookies.

use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    dto::{
        ChangeEmailRequest, ChangePasswordRequest, ForgotPasswordRequest, LoginRequest, MeResponse,
        RegisterRequest, ResetPasswordRequest, normalize_email,
    },
    password, repo, session, two_factor,
};
use crate::{
    authz::Role,
    error::{AppError, AppResult, is_unique_violation},
    mail::{Email, Mailer},
    modules::billing,
};

const RESET_TOKEN_TTL_MINUTES: i32 = 30;
const VERIFY_TOKEN_TTL_HOURS: i32 = 24;
const EMAIL_CHANGE_TTL_HOURS: i32 = 24;

/// Resultado de autenticarse: el token para la cookie y a quién pertenece.
pub struct NewSession {
    pub token: String,
    pub user_id: Uuid,
    pub tenant_id: Option<Uuid>,
}

pub async fn register(
    pool: &PgPool,
    mailer: &Mailer,
    public_url: &str,
    req: RegisterRequest,
    device: &str,
    trial_days: u32,
) -> AppResult<NewSession> {
    let email = normalize_email(&req.email);
    let slug = req.business_slug.trim().to_lowercase();
    // Se calcula antes de abrir la transacción: no retener conexiones durante Argon2.
    let password_hash = password::hash(req.password).await?;

    let mut tx = pool.begin().await?;

    let user_id = repo::insert_user(&mut tx, &email, &password_hash, req.full_name.trim())
        .await
        .map_err(|e| {
            if is_unique_violation(&e, "users_email_key") {
                AppError::Conflict {
                    message: "Este email ya está registrado".into(),
                    field: Some("email"),
                }
            } else {
                e.into()
            }
        })?;

    let tenant_id = repo::insert_tenant(
        &mut tx,
        repo::NewTenant {
            slug: &slug,
            name: req.business_name.trim(),
            business_type: req.business_type,
            timezone: &req.timezone,
            currency: &req.currency,
        },
    )
    .await
    .map_err(|e| {
        if is_unique_violation(&e, "tenants_slug_key") {
            AppError::Conflict {
                message: "Esta dirección ya está en uso; elige otra".into(),
                field: Some("business_slug"),
            }
        } else {
            e.into()
        }
    })?;

    repo::insert_main_branch(&mut tx, tenant_id).await?;
    billing::service::start_trial(&mut tx, tenant_id, trial_days, Utc::now()).await?;
    repo::insert_membership(&mut tx, tenant_id, user_id, Role::Owner).await?;
    let token = session::create(&mut tx, user_id, Some(tenant_id), device).await?;
    let verify_token = issue_verification(&mut tx, user_id).await?;
    tx.commit().await?;
    mailer.send_in_background(verification_email(&email, public_url, &verify_token));

    tracing::info!(%user_id, %tenant_id, "negocio registrado");
    Ok(NewSession { token, user_id, tenant_id: Some(tenant_id) })
}

/// Resultado de una contraseña correcta.
pub enum LoginOutcome {
    Session(NewSession),
    /// La cuenta tiene 2FA: token del login a medias (cookie `rp_2fa`).
    TwoFactorRequired {
        challenge_token: String,
    },
}

pub async fn login(pool: &PgPool, req: LoginRequest, device: &str) -> AppResult<LoginOutcome> {
    let email = normalize_email(&req.email);
    let mut conn = pool.acquire().await?;

    let Some(creds) = repo::find_credentials(&mut conn, &email).await? else {
        // Mismo coste que con un usuario real: no revelar qué emails existen.
        password::verify_dummy(req.password).await;
        return Err(AppError::InvalidCredentials);
    };

    if !password::verify(req.password, creds.password_hash).await? {
        tracing::info!(user_id = %creds.id, "login fallido: contraseña incorrecta");
        return Err(AppError::InvalidCredentials);
    }

    if creds.two_factor {
        let challenge_token = two_factor::start_login(&mut conn, creds.id).await?;
        return Ok(LoginOutcome::TwoFactorRequired { challenge_token });
    }

    let tenant_id = repo::default_tenant_for(&mut conn, creds.id).await?;
    let token = session::create(&mut conn, creds.id, tenant_id, device).await?;
    tracing::info!(user_id = %creds.id, "login correcto");
    Ok(LoginOutcome::Session(NewSession { token, user_id: creds.id, tenant_id }))
}

pub async fn me(pool: &PgPool, user_id: Uuid, tenant_id: Option<Uuid>) -> AppResult<MeResponse> {
    let mut conn = pool.acquire().await?;
    let user = repo::find_user(&mut conn, user_id).await?;
    let tenant = match tenant_id {
        Some(id) => repo::find_tenant_summary(&mut conn, id, user_id).await?,
        None => None,
    };
    Ok(MeResponse { user, tenant })
}

/// Siempre termina bien para el cliente: la respuesta no revela si el email existe.
pub async fn forgot_password(
    pool: &PgPool,
    mailer: &Mailer,
    public_url: &str,
    req: ForgotPasswordRequest,
) -> AppResult<()> {
    let email = normalize_email(&req.email);
    let mut tx = pool.begin().await?;

    let Some(user_id) = repo::find_user_id_by_email(&mut tx, &email).await? else {
        return Ok(());
    };

    let (token, hash) = session::new_token()?;
    repo::replace_reset_token(&mut tx, user_id, &hash, RESET_TOKEN_TTL_MINUTES).await?;
    tx.commit().await?;

    mailer.send_in_background(Email {
        to: email,
        subject: "Restablece tu contraseña de ReservaPro".into(),
        text: format!(
            "Hemos recibido una solicitud para restablecer tu contraseña.\n\n\
             Abre este enlace (válido durante {RESET_TOKEN_TTL_MINUTES} minutos):\n\
             {public_url}/reset-password?token={token}\n\n\
             Si no fuiste tú, ignora este mensaje: tu contraseña no cambiará."
        ),
    });
    tracing::info!(%user_id, "enlace de recuperación de contraseña generado");
    Ok(())
}

pub async fn reset_password(pool: &PgPool, req: ResetPasswordRequest) -> AppResult<()> {
    let new_hash = password::hash(req.new_password).await?;
    let mut tx = pool.begin().await?;

    let user_id = repo::consume_reset_token(&mut tx, &session::hash_token(&req.token))
        .await?
        .ok_or_else(|| AppError::BadRequest("El enlace no es válido o ha caducado".into()))?;

    repo::update_password(&mut tx, user_id, &new_hash).await?;
    // El enlace llegó a su buzón: el email queda verificado.
    repo::mark_email_verified(&mut tx, user_id).await?;
    // Si alguien tenía la sesión robada, deja de servirle.
    session::revoke_all_for_user(&mut tx, user_id).await?;
    tx.commit().await?;

    tracing::info!(%user_id, "contraseña restablecida; sesiones revocadas");
    Ok(())
}

// --- Verificación de email ------------------------------------------------

/// Crea un enlace de verificación (invalida los anteriores) y devuelve el token.
async fn issue_verification(conn: &mut sqlx::PgConnection, user_id: Uuid) -> AppResult<String> {
    let (token, hash) = session::new_token()?;
    repo::replace_verification_token(conn, user_id, &hash, VERIFY_TOKEN_TTL_HOURS).await?;
    Ok(token)
}

fn verification_email(to: &str, public_url: &str, token: &str) -> Email {
    Email {
        to: to.into(),
        subject: "Confirma tu email de ReservaPro".into(),
        text: format!(
            "Gracias por registrarte en ReservaPro.\n\n\
             Confirma tu email para publicar tu página de reservas e invitar a tu equipo\n\
             (enlace válido durante {VERIFY_TOKEN_TTL_HOURS} horas):\n\
             {public_url}/verificar-email?token={token}\n\n\
             Si no fuiste tú, ignora este mensaje."
        ),
    }
}

/// Abre el enlace del correo. No requiere sesión: basta con el token.
pub async fn verify_email(pool: &PgPool, token: &str) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    let user_id = repo::consume_verification_token(&mut tx, &session::hash_token(token))
        .await?
        .ok_or_else(|| AppError::BadRequest("El enlace no es válido o ha caducado".into()))?;
    repo::mark_email_verified(&mut tx, user_id).await?;
    tx.commit().await?;
    tracing::info!(%user_id, "email verificado");
    Ok(())
}

/// Reenvía el enlace al usuario de la sesión. Si ya está verificado, no hace nada.
pub async fn resend_verification(
    pool: &PgPool,
    mailer: &Mailer,
    public_url: &str,
    user_id: Uuid,
) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    if repo::is_email_verified(&mut tx, user_id).await? {
        return Ok(());
    }
    let email = repo::find_user(&mut tx, user_id).await?.email;
    let token = issue_verification(&mut tx, user_id).await?;
    tx.commit().await?;
    mailer.send_in_background(verification_email(&email, public_url, &token));
    tracing::info!(%user_id, "enlace de verificación reenviado");
    Ok(())
}

// --- Contraseña y sesiones ----------------------------------------------------

/// Cambia la contraseña con la actual. Cierra las demás sesiones; la actual sigue abierta.
pub async fn change_password(
    pool: &PgPool,
    user_id: Uuid,
    current_session: Uuid,
    req: ChangePasswordRequest,
) -> AppResult<()> {
    require_password(pool, user_id, req.current_password, "current_password").await?;
    let new_hash = password::hash(req.new_password).await?;

    let mut tx = pool.begin().await?;
    repo::update_password(&mut tx, user_id, &new_hash).await?;
    let closed = repo::revoke_other_sessions(&mut tx, user_id, current_session).await?;
    tx.commit().await?;
    tracing::info!(%user_id, closed_sessions = closed, "contraseña cambiada");
    Ok(())
}

/// Confirma la identidad con la contraseña actual antes de una operación sensible.
/// Si no coincide, responde 422 señalando `field`.
pub async fn require_password(
    pool: &PgPool,
    user_id: Uuid,
    candidate: String,
    field: &str,
) -> AppResult<()> {
    let mut conn = pool.acquire().await?;
    let stored = repo::password_hash_of(&mut conn, user_id).await?;
    // No retener la conexión durante Argon2.
    drop(conn);
    if password::verify(candidate, stored).await? {
        return Ok(());
    }
    tracing::info!(%user_id, "contraseña de confirmación incorrecta");
    Err(AppError::Validation(vec![crate::error::FieldError {
        field: field.into(),
        message: "La contraseña no es correcta".into(),
    }]))
}

// --- Cambio de email -------------------------------------------------------------

/// Pide cambiar el email: el enlace va a la dirección nueva y la antigua recibe un aviso.
/// El email no cambia hasta abrir el enlace.
pub async fn request_email_change(
    pool: &PgPool,
    mailer: &Mailer,
    public_url: &str,
    user_id: Uuid,
    req: ChangeEmailRequest,
) -> AppResult<()> {
    require_password(pool, user_id, req.password, "password").await?;
    let new_email = normalize_email(&req.new_email);

    let mut tx = pool.begin().await?;
    let current = repo::find_user(&mut tx, user_id).await?.email;
    if current == new_email {
        return Err(AppError::Validation(vec![crate::error::FieldError {
            field: "new_email".into(),
            message: "Ya es el email de tu cuenta".into(),
        }]));
    }
    if repo::email_taken(&mut tx, &new_email).await? {
        return Err(email_in_use());
    }
    let (token, hash) = session::new_token()?;
    repo::replace_email_change(&mut tx, user_id, &new_email, &hash, EMAIL_CHANGE_TTL_HOURS).await?;
    tx.commit().await?;

    mailer.send_in_background(Email {
        to: new_email.clone(),
        subject: "Confirma tu nuevo email de ReservaPro".into(),
        text: format!(
            "Has pedido usar este email en tu cuenta de ReservaPro.\n\n\
             Confírmalo con este enlace (válido durante {EMAIL_CHANGE_TTL_HOURS} horas):\n\
             {public_url}/confirmar-email?token={token}\n\n\
             Si no fuiste tú, ignora este mensaje: la cuenta seguirá con su email actual."
        ),
    });
    mailer.send_in_background(Email {
        to: current,
        subject: "Cambio de email solicitado en ReservaPro".into(),
        text: format!(
            "Se ha pedido cambiar el email de tu cuenta de ReservaPro a {new_email}.\n\
             El cambio solo se hará si se abre el enlace enviado a esa dirección.\n\n\
             Si no fuiste tú, cambia tu contraseña cuanto antes desde «Mi cuenta» \
             o con «¿Olvidaste tu contraseña?»."
        ),
    });
    tracing::info!(%user_id, "cambio de email solicitado");
    Ok(())
}

fn email_in_use() -> AppError {
    AppError::Conflict {
        message: "Este email ya lo usa otra cuenta".into(),
        field: Some("new_email"),
    }
}

/// Abre el enlace del email nuevo. No requiere sesión; si la petición trae la de la
/// cuenta (`keep_session`), esa sigue abierta y se cierran las demás.
pub async fn confirm_email_change(
    pool: &PgPool,
    token: &str,
    keep_session: Option<&str>,
) -> AppResult<()> {
    let mut tx = pool.begin().await?;
    let (user_id, new_email) = repo::consume_email_change(&mut tx, &session::hash_token(token))
        .await?
        .ok_or_else(|| AppError::BadRequest("El enlace no es válido o ha caducado".into()))?;

    repo::update_email(&mut tx, user_id, &new_email).await.map_err(|e| {
        if is_unique_violation(&e, "users_email_key") { email_in_use() } else { e.into() }
    })?;
    repo::invalidate_mailed_tokens(&mut tx, user_id).await?;
    let keep = keep_session.map(session::hash_token);
    let closed = repo::revoke_sessions_except_token(&mut tx, user_id, keep.as_deref()).await?;
    tx.commit().await?;
    tracing::info!(%user_id, closed_sessions = closed, "email cambiado");
    Ok(())
}
