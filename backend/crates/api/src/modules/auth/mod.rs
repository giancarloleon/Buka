//! Autenticación: registro, login, logout, sesión actual y recuperación de contraseña.

pub mod csrf;
pub mod dto;
pub mod handlers;
pub mod password;
pub mod repo;
pub mod service;
pub mod session;

use axum::{
    Router,
    routing::{get, post},
};

use crate::{rate_limit, state::AppState};

pub fn router(trust_proxy_headers: bool) -> Router<AppState> {
    // Endpoints expuestos a fuerza bruta: comparten un límite por IP.
    let limited = Router::new()
        .route("/auth/register", post(handlers::register))
        .route("/auth/login", post(handlers::login))
        .route("/auth/password/forgot", post(handlers::forgot_password))
        .route("/auth/password/reset", post(handlers::reset_password));

    rate_limit::apply(limited, trust_proxy_headers, rate_limit::AUTH)
        .route("/auth/csrf", get(handlers::csrf))
        .route("/auth/logout", post(handlers::logout))
        .route("/auth/me", get(handlers::me))
        .route("/auth/tenants", get(handlers::tenants))
        .route("/auth/switch-tenant", post(handlers::switch_tenant))
}
