//! Tests de integración de la aplicación HTTP completa.
//!
//! `#[sqlx::test]` crea una base de datos temporal por test (a partir de
//! `DATABASE_URL`), aplica las migraciones y la elimina al terminar.
//! Requiere PostgreSQL en marcha: `docker compose up -d db`.

#![allow(clippy::expect_used)]

mod common;

use axum::http::StatusCode;
use common::TestApp;
use sqlx::PgPool;

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn live_returns_ok(pool: PgPool) {
    let app = TestApp::new(pool);
    let res = app.client().get("/health/live").await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["status"], "ok");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn ready_checks_database(pool: PgPool) {
    let app = TestApp::new(pool);
    let res = app.client().get("/health/ready").await;
    assert_eq!(res.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn ready_returns_503_when_database_is_down(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    pool.close().await;
    let res = app.client().get("/health/ready").await;
    assert_eq!(res.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(res.error_code(), "service_unavailable");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn unknown_route_returns_json_404(pool: PgPool) {
    let app = TestApp::new(pool);
    let res = app.client().get("/no-existe").await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.error_code(), "not_found");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn responses_carry_request_id(pool: PgPool) {
    let app = TestApp::new(pool);
    let res = app.client().get("/health/live").await;
    assert!(res.headers.contains_key("x-request-id"));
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
    let app = TestApp::new(pool);
    let res = app.client().get("/api/openapi.json").await;
    assert_eq!(res.status, StatusCode::OK);
    assert!(res.body["paths"]["/health/ready"].is_object());
    assert!(res.body["paths"]["/api/v1/auth/login"].is_object());
}
