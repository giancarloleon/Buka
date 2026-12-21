//! Autenticación: registro, login (con verificación en dos pasos opcional), logout,
//! sesión actual, recuperación de contraseña y cambio de email.

pub mod csrf;
pub mod device;
pub mod dto;
pub mod handlers;
pub mod password;
pub mod repo;
pub mod service;
pub mod session;
pub mod totp;
pub mod two_factor;

use axum::{
    Router,
    routing::{delete, get, post},
};

use crate::{rate_limit, state::AppState};

pub fn router(trust_proxy_headers: bool) -> Router<AppState> {
    // Endpoints expuestos a fuerza bruta: comparten un límite por IP.
    let limited = Router::new()
        .route("/auth/register", post(handlers::register))
        .route("/auth/login", post(handlers::login))
        .route("/auth/password/forgot", post(handlers::forgot_password))
        .route("/auth/password/reset", post(handlers::reset_password))
        // Verificar (token por fuerza bruta), reenviar (envía correos) y cambiar la
        // contraseña (comprueba la actual) también se limitan.
        .route("/auth/email/verify", post(handlers::verify_email))
        .route("/auth/email/resend", post(handlers::resend_verification))
        .route("/auth/password/change", post(handlers::change_password))
        // Segundo paso del login y gestión de la 2FA (comprueban códigos y contraseñas).
        .route("/auth/login/2fa", post(handlers::login_two_factor))
        .route("/auth/2fa/setup", post(handlers::two_factor_setup))
        .route("/auth/2fa/enable", post(handlers::two_factor_enable))
        .route("/auth/2fa/disable", post(handlers::two_factor_disable))
        .route("/auth/2fa/recovery-codes", post(handlers::two_factor_recovery_codes))
        // Cambio de email: comprueba la contraseña y envía correos; el enlace, por fuerza bruta.
        .route("/auth/email/change", post(handlers::request_email_change))
        .route("/auth/email/change/confirm", post(handlers::confirm_email_change));

    rate_limit::apply(limited, trust_proxy_headers, rate_limit::AUTH)
        .route("/auth/csrf", get(handlers::csrf))
        .route("/auth/logout", post(handlers::logout))
        .route("/auth/me", get(handlers::me))
        .route("/auth/2fa", get(handlers::two_factor_status))
        .route("/auth/tenants", get(handlers::tenants))
        .route("/auth/switch-tenant", post(handlers::switch_tenant))
        .route("/auth/sessions", get(handlers::list_sessions))
        .route("/auth/sessions/revoke-others", post(handlers::revoke_other_sessions))
        .route("/auth/sessions/{id}", delete(handlers::revoke_session))
}
