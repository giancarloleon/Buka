//! Bloqueos puntuales de agenda (vacaciones, citas, festivos).

pub mod dto;
pub mod handlers;
pub mod repo;

use axum::{
    Router,
    routing::{delete, get},
};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/time-blocks", get(handlers::list).post(handlers::create))
        .route("/time-blocks/{id}", delete(handlers::delete))
}
