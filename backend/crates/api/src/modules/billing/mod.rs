//! Planes y suscripciones (F6.2): Free y Pro, prueba al registrarse y límites.
//!
//! Aún no hay pasarela de pago: el operador activa Pro con `api billing` (ver
//! `cli.rs`). Cuando llegue la pasarela, su webhook llamará a
//! `service::apply_change`, igual que el subcomando. `notices` avisa por email al
//! propietario y a los administradores antes y después del fin de cada periodo Pro.

pub mod cli;
pub mod domain;
pub mod dto;
pub mod handlers;
pub mod notices;
pub mod repo;
pub mod service;

use axum::{Router, routing::get};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/billing", get(handlers::get))
}
