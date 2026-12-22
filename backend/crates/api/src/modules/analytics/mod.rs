//! Analítica avanzada del panel (F8, solo plan Pro). Cada informe vive en su
//! submódulo y comparte el rango de fechas locales del panel (`SummaryQuery`).
//!
//! - [`occupancy`] (F8.1): qué parte del horario abierto está reservada.
//! - [`customers`] (F8.2): clientes nuevos y recurrentes, mejores clientes y canal.
//! - [`comparison`] y [`export`] (F8.3): comparar con otro periodo y exportar a CSV.

pub mod comparison;
pub mod customers;
pub mod domain;
pub mod export;
pub mod occupancy;

use axum::{Router, routing::get};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/analytics/occupancy", get(occupancy::occupancy))
        .route("/analytics/customers", get(customers::customers))
        .route("/analytics/comparison", get(comparison::comparison))
        .route("/analytics/bookings.csv", get(export::bookings_csv))
}
