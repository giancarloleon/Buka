//! Página pública de reservas de cada negocio (`/b/<slug>`), sin sesión.

pub mod dto;
pub mod handlers;
pub mod repo;

use axum::{
    Router,
    routing::{get, post},
};

use crate::{rate_limit, state::AppState};

pub fn router(trust_proxy_headers: bool) -> Router<AppState> {
    // Lectura: generosa (el cliente navega por días). Escritura: estricta (anti-abuso).
    let read = Router::new()
        .route("/public/{slug}", get(handlers::profile))
        .route("/public/{slug}/availability", get(handlers::availability))
        .route("/public/{slug}/availability/days", get(handlers::available_days))
        .route("/public/{slug}/bookings/{id}", get(handlers::view_booking));
    let write = Router::new()
        .route("/public/{slug}/bookings", post(handlers::create_booking_public))
        .route("/public/{slug}/bookings/{id}/cancel", post(handlers::cancel_booking))
        .route("/public/{slug}/bookings/{id}/reschedule", post(handlers::reschedule_booking));

    rate_limit::apply(read, trust_proxy_headers, rate_limit::PUBLIC_READ).merge(rate_limit::apply(
        write,
        trust_proxy_headers,
        rate_limit::PUBLIC_WRITE,
    ))
}
