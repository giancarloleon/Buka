//! Servicios que ofrece la empresa (corte, barba, tinte…) o modalidades de una cancha,
//! con su precio base y tarifas por franja opcionales.

pub mod domain;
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
        .route("/services/{id}/rates", get(handlers::get_rates).put(handlers::put_rates))
}
