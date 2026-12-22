//! SQL del módulo de autenticación. Estas consultas no tienen empresa activa
//! (login, registro), así que se ejecutan con el rol de conexión, sin RLS.

use sqlx::PgConnection;
use uuid::Uuid;

use super::dto::{MembershipSummary, SessionDto, TenantSummary, UserDto};
use crate::{authz::Role, modules::tenants::domain::BusinessType};

#[derive(sqlx::FromRow)]
pub struct Credentials {
    pub id: Uuid,
    pub password_hash: String,
    /// Tiene la verificación en dos pasos activada: el login necesita un segundo paso.
    pub two_factor: bool,
}

pub async fn insert_user(
    conn: &mut PgConnection,
    email: &str,
    password_hash: &str,
    full_name: &str,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO users (email, password_hash, full_name) VALUES ($1, $2, $3) RETURNING id",
    )
    .bind(email)
    .bind(password_hash)
    .bind(full_name)
    .fetch_one(conn)
    .await
}

pub struct NewTenant<'a> {
    pub slug: &'a str,
    pub name: &'a str,
    pub business_type: BusinessType,
    pub timezone: &'a str,
    pub currency: &'a str,
}

pub async fn insert_tenant(conn: &mut PgConnection, t: NewTenant<'_>) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO tenants (slug, name, business_type, timezone, currency, max_public_slots)
         VALUES ($1, $2, $3, $4, $5, CASE WHEN $3 = 'sports_court' THEN 2 ELSE 1 END)
         RETURNING id",
    )
    .bind(t.slug)
    .bind(t.name)
    .bind(t.business_type)
    .bind(t.timezone)
    .bind(t.currency)
    .fetch_one(conn)
    .await
}

/// Sucursal principal creada con la empresa (la interfaz del MVP muestra una sola).
pub async fn insert_main_branch(conn: &mut PgConnection, tenant_id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO branches (tenant_id, name, timezone)
         SELECT id, name, timezone FROM tenants WHERE id = $1",
    )
    .bind(tenant_id)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn insert_membership(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    user_id: Uuid,
    role: Role,
) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO memberships (tenant_id, user_id, role) VALUES ($1, $2, $3)")
        .bind(tenant_id)
        .bind(user_id)
        .bind(role)
        .execute(conn)
        .await?;
    Ok(())
}

pub async fn find_credentials(
    conn: &mut PgConnection,
    email: &str,
) -> sqlx::Result<Option<Credentials>> {
    sqlx::query_as(
        "SELECT id, password_hash, totp_enabled_at IS NOT NULL AS two_factor
         FROM users WHERE email = $1",
    )
    .bind(email)
    .fetch_optional(conn)
    .await
}

pub async fn find_user_id_by_email(
    conn: &mut PgConnection,
    email: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT id FROM users WHERE email = $1")
        .bind(email)
        .fetch_optional(conn)
        .await
}

/// Empresa por defecto al iniciar sesión: la membresía más antigua.
pub async fn default_tenant_for(
    conn: &mut PgConnection,
    user_id: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "SELECT tenant_id FROM memberships WHERE user_id = $1 ORDER BY created_at, tenant_id LIMIT 1",
    )
    .bind(user_id)
    .fetch_optional(conn)
    .await
}

pub async fn find_user(conn: &mut PgConnection, user_id: Uuid) -> sqlx::Result<UserDto> {
    sqlx::query_as(
        "SELECT u.id, u.email::text AS email, u.full_name, u.is_superadmin,
                u.email_verified_at IS NOT NULL AS email_verified,
                u.totp_enabled_at IS NOT NULL AS two_factor_enabled,
                (SELECT r.new_email::text FROM email_change_requests r
                 WHERE r.user_id = u.id AND r.used_at IS NULL AND r.expires_at > now()
                 ORDER BY r.created_at DESC LIMIT 1) AS pending_email
         FROM users u WHERE u.id = $1",
    )
    .bind(user_id)
    .fetch_one(conn)
    .await
}

pub async fn find_tenant_summary(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Option<TenantSummary>> {
    sqlx::query_as(
        "SELECT t.id, t.slug, t.name, m.role,
                CASE WHEN t.business_type = 'sports_court' THEN NULL ELSE e.id END AS employee_id,
                t.business_type
         FROM tenants t
         JOIN memberships m ON m.tenant_id = t.id
         LEFT JOIN employees e ON e.tenant_id = t.id AND e.user_id = m.user_id
         WHERE t.id = $1 AND m.user_id = $2",
    )
    .bind(tenant_id)
    .bind(user_id)
    .fetch_optional(conn)
    .await
}

pub async fn update_password(
    conn: &mut PgConnection,
    user_id: Uuid,
    hash: &str,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET password_hash = $2 WHERE id = $1")
        .bind(user_id)
        .bind(hash)
        .execute(conn)
        .await?;
    Ok(())
}

// --- Recuperación de contraseña -------------------------------------------

pub async fn replace_reset_token(
    conn: &mut PgConnection,
    user_id: Uuid,
    token_hash: &[u8],
    ttl_minutes: i32,
) -> sqlx::Result<()> {
    // Solo el último enlace enviado es válido.
    sqlx::query(
        "UPDATE password_reset_tokens SET used_at = now() WHERE user_id = $1 AND used_at IS NULL",
    )
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "INSERT INTO password_reset_tokens (user_id, token_hash, expires_at)
         VALUES ($1, $2, now() + make_interval(mins => $3))",
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(ttl_minutes)
    .execute(conn)
    .await?;
    Ok(())
}

/// Consume un token vigente y devuelve su usuario. `FOR UPDATE` impide que dos
/// peticiones simultáneas usen el mismo token.
pub async fn consume_reset_token(
    conn: &mut PgConnection,
    token_hash: &[u8],
) -> sqlx::Result<Option<Uuid>> {
    let user_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT user_id FROM password_reset_tokens
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now()
         FOR UPDATE",
    )
    .bind(token_hash)
    .fetch_optional(&mut *conn)
    .await?;

    if user_id.is_some() {
        sqlx::query("UPDATE password_reset_tokens SET used_at = now() WHERE token_hash = $1")
            .bind(token_hash)
            .execute(conn)
            .await?;
    }
    Ok(user_id)
}

pub async fn memberships_of(
    conn: &mut PgConnection,
    user_id: Uuid,
) -> sqlx::Result<Vec<MembershipSummary>> {
    sqlx::query_as(
        "SELECT t.id, t.slug, t.name, m.role FROM memberships m JOIN tenants t ON t.id = m.tenant_id
         WHERE m.user_id = $1 ORDER BY lower(t.name), t.id",
    )
    .bind(user_id)
    .fetch_all(conn)
    .await
}

/// Cambia la empresa activa de la sesión, solo si el usuario pertenece a ella.
pub async fn switch_session_tenant(
    conn: &mut PgConnection,
    session_id: Uuid,
    user_id: Uuid,
    tenant_id: Uuid,
) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE sessions SET tenant_id = $3
         WHERE id = $1 AND user_id = $2
           AND EXISTS (SELECT 1 FROM memberships WHERE tenant_id = $3 AND user_id = $2)",
    )
    .bind(session_id)
    .bind(user_id)
    .bind(tenant_id)
    .execute(conn)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn password_hash_of(conn: &mut PgConnection, user_id: Uuid) -> sqlx::Result<String> {
    sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(conn)
        .await
}

// --- Verificación de email ------------------------------------------------

/// Marca el email como verificado (no cambia la fecha si ya lo estaba).
pub async fn mark_email_verified(conn: &mut PgConnection, user_id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE users SET email_verified_at = now() WHERE id = $1 AND email_verified_at IS NULL",
    )
    .bind(user_id)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn is_email_verified(conn: &mut PgConnection, user_id: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT email_verified_at IS NOT NULL FROM users WHERE id = $1")
        .bind(user_id)
        .fetch_one(conn)
        .await
}

/// Guarda un enlace nuevo de verificación; los anteriores dejan de valer.
pub async fn replace_verification_token(
    conn: &mut PgConnection,
    user_id: Uuid,
    token_hash: &[u8],
    ttl_hours: i32,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE email_verification_tokens SET used_at = now() WHERE user_id = $1 AND used_at IS NULL",
    )
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "INSERT INTO email_verification_tokens (user_id, token_hash, expires_at)
         VALUES ($1, $2, now() + make_interval(hours => $3))",
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(ttl_hours)
    .execute(conn)
    .await?;
    Ok(())
}

/// Consume un enlace vigente y devuelve su usuario (un solo uso, como los de recuperación).
pub async fn consume_verification_token(
    conn: &mut PgConnection,
    token_hash: &[u8],
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "UPDATE email_verification_tokens SET used_at = now()
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now()
         RETURNING user_id",
    )
    .bind(token_hash)
    .fetch_optional(conn)
    .await
}

// --- Sesiones del propio usuario --------------------------------------------

pub async fn active_sessions(
    conn: &mut PgConnection,
    user_id: Uuid,
    current: Uuid,
) -> sqlx::Result<Vec<SessionDto>> {
    sqlx::query_as(
        "SELECT id, COALESCE(device, 'Dispositivo desconocido') AS device, created_at, last_seen_at,
                id = $2 AS current
         FROM sessions
         WHERE user_id = $1 AND revoked_at IS NULL
           AND idle_expires_at > now() AND absolute_expires_at > now()
         ORDER BY id = $2 DESC, last_seen_at DESC",
    )
    .bind(user_id)
    .bind(current)
    .fetch_all(conn)
    .await
}

/// Cierra una sesión del usuario. `false` si no existe, no es suya o ya estaba cerrada.
pub async fn revoke_session(
    conn: &mut PgConnection,
    user_id: Uuid,
    session_id: Uuid,
) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE sessions SET revoked_at = now()
         WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL",
    )
    .bind(session_id)
    .bind(user_id)
    .execute(conn)
    .await?;
    Ok(r.rows_affected() == 1)
}

/// Cierra todas las sesiones del usuario menos `keep`. Devuelve cuántas cerró.
pub async fn revoke_other_sessions(
    conn: &mut PgConnection,
    user_id: Uuid,
    keep: Uuid,
) -> sqlx::Result<u64> {
    let r = sqlx::query(
        "UPDATE sessions SET revoked_at = now()
         WHERE user_id = $1 AND id <> $2 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .bind(keep)
    .execute(conn)
    .await?;
    Ok(r.rows_affected())
}

// --- Cambio de email -----------------------------------------------------------

/// ¿Usa ya otra cuenta este email?
pub async fn email_taken(conn: &mut PgConnection, email: &str) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE email = $1)")
        .bind(email)
        .fetch_one(conn)
        .await
}

/// Guarda una petición de cambio; las anteriores del usuario dejan de valer.
pub async fn replace_email_change(
    conn: &mut PgConnection,
    user_id: Uuid,
    new_email: &str,
    token_hash: &[u8],
    ttl_hours: i32,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE email_change_requests SET used_at = now() WHERE user_id = $1 AND used_at IS NULL",
    )
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query(
        "INSERT INTO email_change_requests (user_id, new_email, token_hash, expires_at)
         VALUES ($1, $2, $3, now() + make_interval(hours => $4))",
    )
    .bind(user_id)
    .bind(new_email)
    .bind(token_hash)
    .bind(ttl_hours)
    .execute(conn)
    .await?;
    Ok(())
}

/// Consume un enlace vigente y devuelve el usuario y su email nuevo.
pub async fn consume_email_change(
    conn: &mut PgConnection,
    token_hash: &[u8],
) -> sqlx::Result<Option<(Uuid, String)>> {
    sqlx::query_as(
        "UPDATE email_change_requests SET used_at = now()
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now()
         RETURNING user_id, new_email::text",
    )
    .bind(token_hash)
    .fetch_optional(conn)
    .await
}

/// Cambia el email (queda verificado: el enlace llegó a esa dirección). Falla con
/// `users_email_key` si otra cuenta lo registró entretanto.
pub async fn update_email(conn: &mut PgConnection, user_id: Uuid, email: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET email = $2, email_verified_at = now() WHERE id = $1")
        .bind(user_id)
        .bind(email)
        .execute(conn)
        .await?;
    Ok(())
}

/// Tras cambiar el email, los enlaces enviados a la dirección anterior dejan de valer.
pub async fn invalidate_mailed_tokens(conn: &mut PgConnection, user_id: Uuid) -> sqlx::Result<()> {
    for table in ["password_reset_tokens", "email_verification_tokens", "email_change_requests"] {
        // Nombres de tabla constantes del propio código, nunca valores (ver CLAUDE.md).
        let sql =
            format!("UPDATE {table} SET used_at = now() WHERE user_id = $1 AND used_at IS NULL");
        sqlx::query(sqlx::AssertSqlSafe(sql)).bind(user_id).execute(&mut *conn).await?;
    }
    Ok(())
}

/// Cierra las sesiones del usuario salvo la de la cookie `keep` (si es suya).
pub async fn revoke_sessions_except_token(
    conn: &mut PgConnection,
    user_id: Uuid,
    keep: Option<&[u8]>,
) -> sqlx::Result<u64> {
    let r = sqlx::query(
        "UPDATE sessions SET revoked_at = now()
         WHERE user_id = $1 AND revoked_at IS NULL AND token_hash IS DISTINCT FROM $2",
    )
    .bind(user_id)
    .bind(keep)
    .execute(conn)
    .await?;
    Ok(r.rows_affected())
}

// --- Verificación en dos pasos -------------------------------------------------

#[derive(sqlx::FromRow)]
pub struct TotpState {
    /// `nonce || secreto cifrado`.
    pub secret: Option<Vec<u8>>,
    pub enabled: bool,
    pub last_step: Option<i64>,
}

pub async fn totp_state(conn: &mut PgConnection, user_id: Uuid) -> sqlx::Result<TotpState> {
    sqlx::query_as(
        "SELECT totp_secret AS secret, totp_enabled_at IS NOT NULL AS enabled,
                totp_last_step AS last_step
         FROM users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_one(conn)
    .await
}

/// Guarda el secreto de una activación a medias. `false` si la 2FA ya está activa.
pub async fn set_pending_totp(
    conn: &mut PgConnection,
    user_id: Uuid,
    secret: &[u8],
) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE users SET totp_secret = $2, totp_last_step = NULL
         WHERE id = $1 AND totp_enabled_at IS NULL",
    )
    .bind(user_id)
    .bind(secret)
    .execute(conn)
    .await?;
    Ok(r.rows_affected() == 1)
}

/// Registra `step` como último periodo usado, solo si es posterior al anterior.
/// Es atómico: si dos peticiones usan el mismo código a la vez, solo una gana.
pub async fn advance_totp_step(
    conn: &mut PgConnection,
    user_id: Uuid,
    step: i64,
) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE users SET totp_last_step = $2
         WHERE id = $1 AND totp_secret IS NOT NULL
           AND (totp_last_step IS NULL OR totp_last_step < $2)",
    )
    .bind(user_id)
    .bind(step)
    .execute(conn)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn enable_totp(conn: &mut PgConnection, user_id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE users SET totp_enabled_at = now() WHERE id = $1 AND totp_secret IS NOT NULL",
    )
    .bind(user_id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Desactiva la 2FA y borra su secreto y sus códigos de recuperación.
pub async fn disable_totp(conn: &mut PgConnection, user_id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE users SET totp_secret = NULL, totp_enabled_at = NULL, totp_last_step = NULL
         WHERE id = $1",
    )
    .bind(user_id)
    .execute(&mut *conn)
    .await?;
    sqlx::query("DELETE FROM recovery_codes WHERE user_id = $1")
        .bind(user_id)
        .execute(conn)
        .await?;
    Ok(())
}

/// Sustituye todos los códigos de recuperación por los nuevos (los anteriores dejan de valer).
pub async fn replace_recovery_codes(
    conn: &mut PgConnection,
    user_id: Uuid,
    hashes: &[Vec<u8>],
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM recovery_codes WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    sqlx::query(
        "INSERT INTO recovery_codes (user_id, code_hash) SELECT $1, h FROM unnest($2::bytea[]) AS h",
    )
    .bind(user_id)
    .bind(hashes)
    .execute(conn)
    .await?;
    Ok(())
}

/// Gasta un código de recuperación. `false` si no existe o ya se usó.
pub async fn consume_recovery_code(
    conn: &mut PgConnection,
    user_id: Uuid,
    code_hash: &[u8],
) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE recovery_codes SET used_at = now()
         WHERE user_id = $1 AND code_hash = $2 AND used_at IS NULL",
    )
    .bind(user_id)
    .bind(code_hash)
    .execute(conn)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn remaining_recovery_codes(conn: &mut PgConnection, user_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM recovery_codes WHERE user_id = $1 AND used_at IS NULL")
        .bind(user_id)
        .fetch_one(conn)
        .await
}

// --- Login en dos pasos ----------------------------------------------------------

pub async fn insert_login_challenge(
    conn: &mut PgConnection,
    user_id: Uuid,
    token_hash: &[u8],
    ttl_minutes: i32,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO login_challenges (user_id, token_hash, expires_at)
         VALUES ($1, $2, now() + make_interval(mins => $3))",
    )
    .bind(user_id)
    .bind(token_hash)
    .bind(ttl_minutes)
    .execute(conn)
    .await?;
    Ok(())
}

#[derive(sqlx::FromRow)]
pub struct LoginChallenge {
    pub id: Uuid,
    pub user_id: Uuid,
}

/// Bloquea un login a medias vigente. `FOR UPDATE` serializa los intentos simultáneos.
pub async fn lock_login_challenge(
    conn: &mut PgConnection,
    token_hash: &[u8],
) -> sqlx::Result<Option<LoginChallenge>> {
    sqlx::query_as(
        "SELECT id, user_id FROM login_challenges
         WHERE token_hash = $1 AND used_at IS NULL AND expires_at > now()
         FOR UPDATE",
    )
    .bind(token_hash)
    .fetch_optional(conn)
    .await
}

/// Cuenta un código incorrecto. Al llegar a `max`, el login a medias deja de valer.
/// Devuelve los intentos que quedan.
pub async fn fail_login_challenge(
    conn: &mut PgConnection,
    id: Uuid,
    max: i32,
) -> sqlx::Result<i32> {
    let attempts: i32 = sqlx::query_scalar(
        "UPDATE login_challenges
         SET attempts = attempts + 1,
             used_at = CASE WHEN attempts + 1 >= $2 THEN now() ELSE used_at END
         WHERE id = $1 RETURNING attempts",
    )
    .bind(id)
    .bind(max)
    .fetch_one(conn)
    .await?;
    Ok((max - attempts).max(0))
}

pub async fn finish_login_challenge(conn: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE login_challenges SET used_at = now() WHERE id = $1")
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}
