//! Equipo: miembros, invitaciones y aceptación de invitaciones.

pub mod dto;
pub mod handlers;
pub mod repo;

use axum::{
    Router,
    routing::{delete, get, post},
};

use crate::{rate_limit, state::AppState};

pub fn router(trust_proxy_headers: bool) -> Router<AppState> {
    let panel = Router::new()
        .route("/team/members", get(handlers::list_members))
        .route("/team/members/{id}", delete(handlers::remove_member))
        .route(
            "/team/invitations",
            get(handlers::list_invitations).post(handlers::create_invitation),
        )
        .route("/team/invitations/{id}", delete(handlers::revoke_invitation));

    // Abrir y aceptar una invitación no requiere sesión: se limita como el login
    // (aceptar con una cuenta existente comprueba su contraseña).
    let public = Router::new()
        .route("/invitations/lookup", get(handlers::lookup))
        .route("/invitations/accept", post(handlers::accept));

    panel.merge(rate_limit::apply(public, trust_proxy_headers, rate_limit::AUTH))
}
