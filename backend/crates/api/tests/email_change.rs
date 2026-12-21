//! Cambio del email de la cuenta: contraseña, enlace al email nuevo, aviso al antiguo
//! y cierre de las demás sesiones.

#![allow(clippy::expect_used)]

mod common;

use axum::http::StatusCode;
use common::{Client, TestApp, TestResponse, login, register_owner, registration};
use serde_json::json;
use sqlx::PgPool;

const OLD: &str = "ana@example.com";
const NEW: &str = "ana.nueva@example.com";
const PASSWORD: &str = "una-clave-segura";

async fn request(client: &mut Client<'_>, new_email: &str, password: &str) -> TestResponse {
    client
        .post("/api/v1/auth/email/change", json!({ "new_email": new_email, "password": password }))
        .await
}

async fn confirm(client: &mut Client<'_>, token: &str) -> StatusCode {
    client.post("/api/v1/auth/email/change/confirm", json!({ "token": token })).await.status
}

/// Token del último enlace de confirmación enviado a `to`.
async fn link_token(app: &TestApp, to: &str) -> String {
    let email = app.wait_for_subject(to, "Confirma tu nuevo email").await;
    let token = email.text.split("confirmar-email?token=").nth(1).expect("enlace");
    token.split_whitespace().next().expect("token").to_string()
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn the_email_changes_once_the_new_address_confirms(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, OLD, "centro").await;
    let mut laptop = app.client();
    login(&mut laptop, OLD, PASSWORD).await;

    let res = request(&mut owner, NEW, PASSWORD).await;
    assert_eq!(res.status, StatusCode::ACCEPTED, "{:?}", res.body);
    let token = link_token(&app, NEW).await;
    assert_eq!(token.len(), 43);
    let notice = app.wait_for_subject(OLD, "Cambio de email solicitado").await;
    assert!(notice.text.contains(NEW), "el aviso dice a qué email se quiere cambiar");

    // Hasta confirmar, el email no cambia: solo queda pendiente.
    let me = owner.get("/api/v1/auth/me").await.body;
    assert_eq!(me["user"]["email"], OLD);
    assert_eq!(me["user"]["pending_email"], NEW);
    assert_eq!(login(&mut app.client(), OLD, PASSWORD).await.status, StatusCode::OK);

    // Confirmado desde el navegador del dueño: su sesión sigue, las demás se cierran.
    assert_eq!(confirm(&mut owner, &token).await, StatusCode::NO_CONTENT);
    let me = owner.get("/api/v1/auth/me").await.body;
    assert_eq!(me["user"]["email"], NEW);
    assert_eq!(me["user"]["email_verified"], true);
    assert_eq!(me["user"]["pending_email"], serde_json::Value::Null);
    assert_eq!(laptop.get("/api/v1/auth/me").await.status, StatusCode::UNAUTHORIZED);

    assert_eq!(login(&mut app.client(), OLD, PASSWORD).await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(login(&mut app.client(), NEW, PASSWORD).await.status, StatusCode::OK);
    // Un solo uso.
    assert_eq!(confirm(&mut app.client(), &token).await, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn the_link_works_without_a_session(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, OLD, "centro").await;
    request(&mut owner, NEW, PASSWORD).await;
    let token = link_token(&app, NEW).await;

    // Abierto en otro dispositivo (p. ej. el móvil): se cambia y se cierran todas las sesiones.
    assert_eq!(confirm(&mut app.client(), &token).await, StatusCode::NO_CONTENT);
    assert_eq!(owner.get("/api/v1/auth/me").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(login(&mut app.client(), NEW, PASSWORD).await.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn requests_are_validated(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, OLD, "centro").await;
    let mut other = app.client();
    register_owner(&mut other, "luis@example.com", "norte").await;

    let res = request(&mut app.client(), NEW, PASSWORD).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);

    let res = request(&mut owner, NEW, "otra").await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), ["password"]);

    let res = request(&mut owner, "no-es-un-email", PASSWORD).await;
    assert_eq!(res.error_fields(), ["new_email"]);

    let res = request(&mut owner, " ANA@example.com ", PASSWORD).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "es el mismo email");
    assert_eq!(res.error_fields(), ["new_email"]);

    let res = request(&mut owner, "Luis@Example.com", PASSWORD).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.error_fields(), ["new_email"]);

    let res = owner
        .post(
            "/api/v1/auth/email/change",
            json!({ "new_email": NEW, "password": PASSWORD, "user_id": "x" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "campos desconocidos");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn only_the_latest_link_works_and_links_expire(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, OLD, "centro").await;

    request(&mut owner, NEW, PASSWORD).await;
    let first = link_token(&app, NEW).await;
    request(&mut owner, "ana.otra@example.com", PASSWORD).await;
    let second = link_token(&app, "ana.otra@example.com").await;
    assert_eq!(
        owner.get("/api/v1/auth/me").await.body["user"]["pending_email"],
        "ana.otra@example.com"
    );
    assert_eq!(confirm(&mut app.client(), &first).await, StatusCode::BAD_REQUEST);

    sqlx::query("UPDATE email_change_requests SET expires_at = now() - interval '1 minute'")
        .execute(&app.pool)
        .await
        .expect("caducar");
    assert_eq!(confirm(&mut app.client(), &second).await, StatusCode::BAD_REQUEST);
    assert_eq!(owner.get("/api/v1/auth/me").await.body["user"]["email"], OLD);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn an_address_taken_meanwhile_is_rejected(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, OLD, "centro").await;
    request(&mut owner, NEW, PASSWORD).await;
    let token = link_token(&app, NEW).await;

    // Otra persona registra ese email antes de que se confirme el cambio.
    let res = app.client().post("/api/v1/auth/register", registration(NEW, "norte")).await;
    assert_eq!(res.status, StatusCode::CREATED);

    let res = owner.post("/api/v1/auth/email/change/confirm", json!({ "token": token })).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(owner.get("/api/v1/auth/me").await.body["user"]["email"], OLD);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn links_mailed_to_the_old_address_stop_working(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, OLD, "centro").await;

    app.client().post("/api/v1/auth/password/forgot", json!({ "email": OLD })).await;
    let reset = app.wait_for_subject(OLD, "Restablece").await;
    let reset_token =
        reset.text.split("token=").nth(1).expect("enlace").split_whitespace().next().expect("t");

    request(&mut owner, NEW, PASSWORD).await;
    let token = link_token(&app, NEW).await;
    assert_eq!(confirm(&mut owner, &token).await, StatusCode::NO_CONTENT);

    let res = app
        .client()
        .post(
            "/api/v1/auth/password/reset",
            json!({ "token": reset_token, "new_password": "otra-clave-segura" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "el buzón antiguo ya no controla la cuenta");
}
