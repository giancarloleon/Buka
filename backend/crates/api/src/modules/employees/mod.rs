//! Empleados (recursos reservables) y los servicios que realiza cada uno.

pub mod dto;
pub mod handlers;
pub mod repo;

use axum::{
    Router,
    routing::{get, put},
};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/employees", get(handlers::list).post(handlers::create))
        .route(
            "/employees/{id}",
            get(handlers::get).patch(handlers::update).delete(handlers::delete),
        )
        .route("/employees/{id}/services", put(handlers::put_services))
        .route("/employees/{id}/schedule", get(handlers::get_schedule).put(handlers::put_schedule))
}
