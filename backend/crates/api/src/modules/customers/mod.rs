//! Clientes de la empresa y su historial de reservas.

pub mod dto;
pub mod handlers;
pub mod repo;

use axum::{Router, routing::get};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/customers", get(handlers::list).post(handlers::create))
        .route("/customers/{id}", get(handlers::get).patch(handlers::update))
}
