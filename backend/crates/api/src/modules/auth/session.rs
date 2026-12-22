//! Sesiones opacas en base de datos (ADR 0004).
//!
//! - La cookie `rp_session` contiene 32 bytes aleatorios en base64url.
//! - La base de datos solo guarda su SHA-256: si se filtra la tabla, los
//!   tokens no sirven para suplantar a nadie.
//! - Caducidad por inactividad (7 días, deslizante) y absoluta (30 días).
//! - Cerrar sesión o cambiar la contraseña revoca la sesión al instante.

use axum::{extract::FromRequestParts, http::request::Parts};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    authz::Role,
    error::{AppError, AppResult},
    modules::tenants::domain::BusinessType,
    state::AppState,
};

pub const SESSION_COOKIE: &str = "rp_session";
pub const CSRF_COOKIE: &str = "rp_csrf";
pub const CSRF_HEADER: &str = "x-csrf-token";
/// Login a medias (contraseña correcta, falta el código de la 2FA).
pub const CHALLENGE_COOKIE: &str = "rp_2fa";

const IDLE_TIMEOUT_DAYS: i32 = 7;
const ABSOLUTE_TIMEOUT_DAYS: i64 = 30;
/// La última actividad se persiste como mucho cada 5 minutos, no en cada petición.
const TOUCH_INTERVAL_MINUTES: i32 = 5;

/// Genera un token aleatorio y su hash. El token va al cliente; el hash, a la BD.
pub fn new_token() -> AppResult<(String, Vec<u8>)> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|e| AppError::Internal(format!("getrandom: {e}").into()))?;
    let token = URL_SAFE_NO_PAD.encode(bytes);
    let hash = hash_token(&token);
    Ok((token, hash))
}

pub fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

/// Crea una sesión nueva y devuelve el token para la cookie. Siempre se crea
/// una sesión nueva al autenticarse (evita la fijación de sesión).
///
/// `device` es el resumen del `User-Agent` (ver `device::describe`).
pub async fn create(
    conn: &mut PgConnection,
    user_id: Uuid,
    tenant_id: Option<Uuid>,
    device: &str,
) -> AppResult<String> {
    let (token, hash) = new_token()?;
    sqlx::query(
        "INSERT INTO sessions (user_id, tenant_id, token_hash, idle_expires_at, absolute_expires_at, device)
         VALUES ($1, $2, $3, now() + make_interval(days => $4), now() + make_interval(days => $5),
                 left($6, 100))",
    )
    .bind(user_id)
    .bind(tenant_id)
    .bind(hash)
    .bind(IDLE_TIMEOUT_DAYS)
    .bind(ABSOLUTE_TIMEOUT_DAYS as i32)
    .bind(device)
    .execute(conn)
    .await?;
    Ok(token)
}

pub async fn revoke_by_token(conn: &mut PgConnection, token: &str) -> AppResult<()> {
    sqlx::query(
        "UPDATE sessions SET revoked_at = now() WHERE token_hash = $1 AND revoked_at IS NULL",
    )
    .bind(hash_token(token))
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn revoke_all_for_user(conn: &mut PgConnection, user_id: Uuid) -> AppResult<()> {
    sqlx::query("UPDATE sessions SET revoked_at = now() WHERE user_id = $1 AND revoked_at IS NULL")
        .bind(user_id)
        .execute(conn)
        .await?;
    Ok(())
}

fn base_cookie(name: &'static str, value: String, secure: bool) -> Cookie<'static> {
    Cookie::build((name, value))
        .path("/")
        .secure(secure)
        .same_site(SameSite::Lax)
        .max_age(time::Duration::days(ABSOLUTE_TIMEOUT_DAYS))
        .build()
}

/// Cookie de sesión: `HttpOnly`, inaccesible desde JavaScript.
pub fn session_cookie(token: String, secure: bool) -> Cookie<'static> {
    let mut cookie = base_cookie(SESSION_COOKIE, token, secure);
    cookie.set_http_only(true);
    cookie
}

/// Cookie del login a medias: `HttpOnly` y de vida corta, como el reto en BD.
pub fn challenge_cookie(token: String, secure: bool) -> Cookie<'static> {
    let mut cookie = session_cookie(token, secure);
    cookie.set_name(CHALLENGE_COOKIE);
    cookie
        .set_max_age(time::Duration::minutes(i64::from(super::two_factor::CHALLENGE_TTL_MINUTES)));
    cookie
}

/// Cookie CSRF: legible por JavaScript a propósito (patrón double-submit).
pub fn csrf_cookie(token: String, secure: bool) -> Cookie<'static> {
    base_cookie(CSRF_COOKIE, token, secure)
}

pub fn removal_cookie(name: &'static str) -> Cookie<'static> {
    Cookie::build((name, "")).path("/").build()
}

/// Sesión válida del usuario que hace la petición.
#[derive(Clone, Debug)]
pub struct AuthSession {
    pub session_id: Uuid,
    pub user_id: Uuid,
    pub is_superadmin: bool,
    /// Empresa activa y rol, si la membresía sigue vigente.
    pub tenant: Option<(Uuid, Role)>,
    /// Ficha de empleado vinculada a esta cuenta en la empresa activa, si la hay.
    pub employee_id: Option<Uuid>,
    /// Tipo de la empresa activa (decide, p. ej., qué ve el rol empleado).
    pub business_type: Option<BusinessType>,
}

#[derive(sqlx::FromRow)]
struct SessionRow {
    id: Uuid,
    user_id: Uuid,
    is_superadmin: bool,
    tenant_id: Option<Uuid>,
    role: Option<Role>,
    employee_id: Option<Uuid>,
    business_type: Option<BusinessType>,
    needs_touch: bool,
}

impl FromRequestParts<AppState> for AuthSession {
    type Rejection = AppError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if let Some(cached) = parts.extensions.get::<AuthSession>() {
            return Ok(cached.clone());
        }

        let jar = CookieJar::from_headers(&parts.headers);
        let token = jar.get(SESSION_COOKIE).map(|c| c.value()).ok_or(AppError::Unauthorized)?;

        let row = sqlx::query_as::<_, SessionRow>(
            "SELECT s.id, s.user_id, u.is_superadmin, s.tenant_id, m.role, e.id AS employee_id,
                    t.business_type, s.last_seen_at < now() - make_interval(mins => $2) AS needs_touch
             FROM sessions s
             JOIN users u ON u.id = s.user_id
             LEFT JOIN memberships m ON m.tenant_id = s.tenant_id AND m.user_id = s.user_id
             LEFT JOIN employees e ON e.tenant_id = s.tenant_id AND e.user_id = s.user_id
             LEFT JOIN tenants t ON t.id = s.tenant_id
             WHERE s.token_hash = $1
               AND s.revoked_at IS NULL
               AND s.idle_expires_at > now()
               AND s.absolute_expires_at > now()",
        )
        .bind(hash_token(token))
        .bind(TOUCH_INTERVAL_MINUTES)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::Unauthorized)?;

        if row.needs_touch {
            sqlx::query(
                "UPDATE sessions
                 SET last_seen_at = now(),
                     idle_expires_at = LEAST(now() + make_interval(days => $2), absolute_expires_at)
                 WHERE id = $1",
            )
            .bind(row.id)
            .bind(IDLE_TIMEOUT_DAYS)
            .execute(&state.db)
            .await?;
        }

        let session = AuthSession {
            session_id: row.id,
            user_id: row.user_id,
            is_superadmin: row.is_superadmin,
            tenant: row.tenant_id.zip(row.role),
            employee_id: row.employee_id.filter(|_| row.role.is_some()),
            business_type: row.business_type.filter(|_| row.role.is_some()),
        };
        parts.extensions.insert(session.clone());
        Ok(session)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_random_and_hash_matches() {
        let (a, ha) = new_token().unwrap();
        let (b, _) = new_token().unwrap();
        assert_ne!(a, b);
        assert_eq!(a.len(), 43, "32 bytes en base64url sin relleno");
        assert_eq!(ha, hash_token(&a));
        assert_eq!(ha.len(), 32);
    }

    #[test]
    fn session_cookie_is_http_only() {
        let c = session_cookie("t".into(), true);
        assert_eq!(c.http_only(), Some(true));
        assert_eq!(c.secure(), Some(true));
        assert_eq!(c.same_site(), Some(SameSite::Lax));
    }

    #[test]
    fn challenge_cookie_is_http_only_and_short_lived() {
        let c = challenge_cookie("t".into(), true);
        assert_eq!(c.name(), CHALLENGE_COOKIE);
        assert_eq!(c.http_only(), Some(true));
        assert_eq!(c.max_age(), Some(time::Duration::minutes(5)));
    }

    #[test]
    fn csrf_cookie_is_readable_by_js() {
        assert_ne!(csrf_cookie("t".into(), true).http_only(), Some(true));
    }
}
