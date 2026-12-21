//! Disponibilidad: horas libres por servicio, día y empleado.

pub mod domain;
pub mod dto;
pub mod handlers;
pub mod service;

use axum::{Router, routing::get};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/availability", get(handlers::get))
}
