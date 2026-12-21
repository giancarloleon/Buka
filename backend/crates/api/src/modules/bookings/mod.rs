//! Reservas: crear, reprogramar, cambiar de estado y consultar.

pub mod domain;
pub mod dto;
pub mod handlers;
pub mod repo;
pub mod service;

use axum::{
    Router,
    routing::{get, post},
};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/bookings", get(handlers::list).post(handlers::create))
        .route("/bookings/{id}", get(handlers::get))
        .route("/bookings/{id}/reschedule", post(handlers::reschedule))
        .route("/bookings/{id}/status", post(handlers::change_status))
}
