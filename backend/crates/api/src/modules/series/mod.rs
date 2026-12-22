//! Reservas fijas (F7.4): la misma hora cada semana durante N semanas, creada desde
//! el panel. Cada fecha es una reserva normal (`bookings.series_id`), con la misma
//! validación de horario, bloqueos y solapes; las semanas ocupadas se saltan.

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
        .route("/booking-series", get(handlers::list).post(handlers::create))
        .route("/booking-series/preview", post(handlers::preview))
        .route("/booking-series/{id}/cancel", post(handlers::cancel))
}
