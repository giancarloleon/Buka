//! Endpoints de salud para el orquestador (Docker, Kubernetes, balanceador).
//!
//! - `/health/live`: el proceso responde. No toca dependencias.
//! - `/health/ready`: el proceso puede atender tráfico (la base de datos responde).

use axum::{Json, Router, extract::State, routing::get};
use serde::Serialize;
use utoipa::ToSchema;

use crate::{
    error::{AppError, AppResult},
    state::AppState,
};

#[derive(Serialize, ToSchema)]
pub struct HealthResponse {
    pub status: &'static str,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/live", get(live)).route("/ready", get(ready))
}

#[utoipa::path(
    get,
    path = "/health/live",
    tag = "health",
    responses((status = 200, description = "El proceso está vivo", body = HealthResponse))
)]
pub async fn live() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

#[utoipa::path(
    get,
    path = "/health/ready",
    tag = "health",
    responses(
        (status = 200, description = "Listo para recibir tráfico", body = HealthResponse),
        (status = 503, description = "La base de datos no responde", body = crate::error::ErrorBody)
    )
)]
pub async fn ready(State(state): State<AppState>) -> AppResult<Json<HealthResponse>> {
    sqlx::query("SELECT 1").execute(&state.db).await.map_err(|e| {
        tracing::warn!(error = %e, "readiness: la base de datos no responde");
        AppError::ServiceUnavailable
    })?;
    Ok(Json(HealthResponse { status: "ok" }))
}
