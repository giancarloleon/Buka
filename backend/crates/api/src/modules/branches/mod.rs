//! Sucursales y horario comercial.

pub mod domain;
pub mod dto;
pub mod handlers;
pub mod repo;

use axum::{Router, routing::get};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/branches", get(handlers::list).post(handlers::create))
        .route(
            "/branches/{id}",
            get(handlers::get).patch(handlers::update).delete(handlers::delete),
        )
        .route("/branches/{id}/hours", get(handlers::get_hours).put(handlers::put_hours))
}
