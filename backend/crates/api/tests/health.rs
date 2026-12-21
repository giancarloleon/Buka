//! Tests de integración de la aplicación HTTP completa.
//!
//! `#[sqlx::test]` crea una base de datos temporal por test (a partir de
//! `DATABASE_URL`), aplica las migraciones y la elimina al terminar.
//! Requiere PostgreSQL en marcha: `docker compose up -d db`.

// En los helpers de test, un panic con mensaje claro es el comportamiento deseado.
#![allow(clippy::expect_used)]

use std::sync::Arc;

use api::{app, config::Config, state::AppState};
use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use http_body_util::BodyExt;
use sqlx::PgPool;
use tower::ServiceExt;

fn test_config() -> Config {
    Config::from_lookup(|k| match k {
        "DATABASE_URL" => Some("postgres://unused".into()),
        "APP_ENV" => Some("test".into()),
        "CORS_ALLOWED_ORIGINS" => Some("http://localhost:5173".into()),
        _ => None,
    })
    .expect("config de test válida")
}

fn state(pool: PgPool) -> AppState {
    AppState { db: pool, config: Arc::new(test_config()) }
}

async fn get(pool: PgPool, uri: &str) -> (StatusCode, axum::http::HeaderMap, serde_json::Value) {
    let res = app::build(state(pool))
        .oneshot(Request::get(uri).body(Body::empty()).expect("request"))
        .await
        .expect("respuesta");
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = res.into_body().collect().await.expect("body").to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, headers, json)
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn live_returns_ok(pool: PgPool) {
    let (status, _, body) = get(pool, "/health/live").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn ready_checks_database(pool: PgPool) {
    let (status, _, body) = get(pool, "/health/ready").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn ready_returns_503_when_database_is_down(pool: PgPool) {
    pool.close().await;
    let (status, _, body) = get(pool, "/health/ready").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"]["code"], "service_unavailable");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn unknown_route_returns_json_404(pool: PgPool) {
    let (status, _, body) = get(pool, "/no-existe").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "not_found");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn responses_carry_request_id(pool: PgPool) {
    let (_, headers, _) = get(pool, "/health/live").await;
    assert!(headers.contains_key("x-request-id"));
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn foundation_extensions_are_installed(pool: PgPool) {
    let names: Vec<String> = sqlx::query_scalar(
        "SELECT extname::text FROM pg_extension WHERE extname IN ('citext','btree_gist') ORDER BY 1",
    )
    .fetch_all(&pool)
    .await
    .expect("consulta");
    assert_eq!(names, vec!["btree_gist", "citext"]);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn openapi_document_is_served(pool: PgPool) {
    let (status, _, body) = get(pool, "/api/openapi.json").await;
    assert_eq!(status, StatusCode::OK);
    assert!(body["paths"]["/health/ready"].is_object());
}
