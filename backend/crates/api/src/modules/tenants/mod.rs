//! Empresas (tenants): perfil y configuración.

pub mod domain;
pub mod dto;
pub mod handlers;
pub mod repo;

use axum::{Router, routing::get};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/tenant", get(handlers::get_current).patch(handlers::update_current))
}
