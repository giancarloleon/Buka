//! Servicios que ofrece la empresa (corte, barba, tinte…).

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
        .route("/services", get(handlers::list).post(handlers::create))
        .route(
            "/services/{id}",
            get(handlers::get).patch(handlers::update).delete(handlers::delete),
        )
        .route("/services/{id}/employees", put(handlers::put_employees))
}
