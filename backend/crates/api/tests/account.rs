//! Cuenta y seguridad: verificación de email, sesiones abiertas y cambio de contraseña.

#![allow(clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::{Client, TestApp, login, register_owner, register_unverified};
use serde_json::json;
use sqlx::PgPool;

const CHROME_WINDOWS: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
const FIREFOX_LINUX: &str =
    "Mozilla/5.0 (X11; Linux x86_64; rv:133.0) Gecko/20100101 Firefox/133.0";
const PASSWORD: &str = "una-clave-segura";

fn token_after(text: &str, marker: &str) -> String {
    text.split(marker).nth(1).expect("enlace").split_whitespace().next().expect("token").into()
}

async fn verify(client: &mut Client<'_>, token: &str) -> StatusCode {
    client.post("/api/v1/auth/email/verify", json!({ "token": token })).await.status
}

// --- Verificación de email ------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn new_businesses_are_published_once_the_email_is_verified(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let res = register_unverified(&mut owner, "ana@example.com", "centro").await;
    assert_eq!(res.body["user"]["email_verified"], false);

    let token = app.take_verification_email("ana@example.com").await;
    assert_eq!(token.len(), 43);
    // Hasta verificar, la página pública responde como si no existiera.
    let mut visitor = app.client();
    assert_eq!(visitor.get("/api/v1/public/centro").await.status, StatusCode::NOT_FOUND);

    // El enlace funciona sin sesión (p. ej. abierto en el móvil) y una sola vez.
    assert_eq!(verify(&mut app.client(), &token).await, StatusCode::NO_CONTENT);
    assert_eq!(verify(&mut app.client(), &token).await, StatusCode::BAD_REQUEST);
    assert_eq!(owner.get("/api/v1/auth/me").await.body["user"]["email_verified"], true);
    assert_eq!(visitor.get("/api/v1/public/centro").await.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn verification_links_expire_and_resending_replaces_them(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_unverified(&mut owner, "ana@example.com", "centro").await;
    let first = app.take_verification_email("ana@example.com").await;

    // Sin sesión no se puede pedir otro.
    let res = app.client().post("/api/v1/auth/email/resend", json!({})).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);

    let res = owner.post("/api/v1/auth/email/resend", json!({})).await;
    assert_eq!(res.status, StatusCode::ACCEPTED);
    let second = app.take_verification_email("ana@example.com").await;
    assert_ne!(first, second);
    assert_eq!(
        verify(&mut app.client(), &first).await,
        StatusCode::BAD_REQUEST,
        "el anterior ya no vale"
    );

    sqlx::query("UPDATE email_verification_tokens SET expires_at = now() - interval '1 minute'")
        .execute(&app.pool)
        .await
        .expect("caducar");
    assert_eq!(verify(&mut app.client(), &second).await, StatusCode::BAD_REQUEST, "caducado");

    // Verificado por otra vía: reenviar no manda nada.
    sqlx::query("UPDATE users SET email_verified_at = now()")
        .execute(&app.pool)
        .await
        .expect("verificar");
    owner.post("/api/v1/auth/email/resend", json!({})).await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(app.sent_emails(), 0);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn unverified_owners_cannot_invite_their_team(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_unverified(&mut owner, "ana@example.com", "centro").await;
    let token = app.take_verification_email("ana@example.com").await;

    let invite = json!({"email": "luis@example.com", "role": "employee"});
    let res = owner.post("/api/v1/team/invitations", invite.clone()).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert!(res.body["error"]["message"].as_str().expect("msg").contains("Confirma tu email"));
    assert_eq!(app.sent_emails(), 0);

    verify(&mut owner, &token).await;
    assert_eq!(owner.post("/api/v1/team/invitations", invite).await.status, StatusCode::CREATED);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn accepting_an_invitation_or_resetting_the_password_verifies_the_email(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "ana@example.com", "centro").await;
    owner
        .post("/api/v1/team/invitations", json!({"email": "luis@example.com", "role": "employee"}))
        .await;
    let token =
        token_after(&app.wait_for_email_to("luis@example.com").await.text, "invitacion?token=");
    let mut luis = app.client();
    let res = luis
        .post(
            "/api/v1/invitations/accept",
            json!({"token": token, "full_name": "Luis", "password": "clave-de-luis"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    assert_eq!(res.body["user"]["email_verified"], true);

    // Restablecer la contraseña con el enlace del correo también lo verifica.
    let mut other = app.client();
    register_unverified(&mut other, "bea@example.com", "norte").await;
    app.take_verification_email("bea@example.com").await;
    app.client().post("/api/v1/auth/password/forgot", json!({"email": "bea@example.com"})).await;
    let reset =
        token_after(&app.wait_for_email_to("bea@example.com").await.text, "reset-password?token=");
    let res = app
        .client()
        .post(
            "/api/v1/auth/password/reset",
            json!({"token": reset, "new_password": "otra-clave-segura"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    let mut bea = app.client();
    let res = login(&mut bea, "bea@example.com", "otra-clave-segura").await;
    assert_eq!(res.body["user"]["email_verified"], true);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn verifying_is_rate_limited(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut attacker = app.client_from("10.0.0.9:5000".parse().expect("ip"));
    let mut last = StatusCode::OK;
    for _ in 0..11 {
        last = verify(&mut attacker, "token-inventado").await;
    }
    assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
}

// --- Sesiones -----------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn users_see_and_close_their_own_sessions(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut laptop = app.client();
    laptop.user_agent = Some(CHROME_WINDOWS.into());
    register_owner(&mut laptop, "ana@example.com", "centro").await;
    let mut phone = app.client();
    phone.user_agent = Some(FIREFOX_LINUX.into());
    login(&mut phone, "ana@example.com", PASSWORD).await;
    let mut third = app.client();
    login(&mut third, "ana@example.com", PASSWORD).await;

    let sessions = laptop.get("/api/v1/auth/sessions").await.body;
    let sessions = sessions.as_array().expect("lista");
    assert_eq!(sessions.len(), 3);
    assert_eq!(sessions[0]["current"], true, "la actual va primero");
    assert_eq!(sessions[0]["device"], "Chrome en Windows");
    let devices: Vec<&str> = sessions.iter().filter_map(|s| s["device"].as_str()).collect();
    assert!(devices.contains(&"Firefox en Linux") && devices.contains(&"Dispositivo desconocido"));
    assert!(sessions[0].get("token_hash").is_none() && sessions[0].get("ip").is_none());

    // Cerrar la del "móvil": deja de funcionar allí al instante.
    let phone_id = sessions
        .iter()
        .find(|s| s["device"] == "Firefox en Linux")
        .and_then(|s| s["id"].as_str())
        .expect("id")
        .to_string();
    let res =
        laptop.send(Method::DELETE, &format!("/api/v1/auth/sessions/{phone_id}"), None, true).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(phone.get("/api/v1/auth/me").await.status, StatusCode::UNAUTHORIZED);

    // La actual no se cierra por aquí (para eso está cerrar sesión).
    let current = sessions[0]["id"].as_str().expect("id");
    let res =
        laptop.send(Method::DELETE, &format!("/api/v1/auth/sessions/{current}"), None, true).await;
    assert_eq!(res.status, StatusCode::CONFLICT);

    // "Cerrar las demás".
    let res = laptop.post("/api/v1/auth/sessions/revoke-others", json!({})).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(third.get("/api/v1/auth/me").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(laptop.get("/api/v1/auth/me").await.status, StatusCode::OK);
    assert_eq!(laptop.get("/api/v1/auth/sessions").await.body.as_array().expect("lista").len(), 1);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn sessions_of_other_users_are_invisible(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut ana = app.client();
    register_owner(&mut ana, "ana@example.com", "centro").await;
    let mut bea = app.client();
    register_owner(&mut bea, "bea@example.com", "norte").await;
    let bea_session =
        bea.get("/api/v1/auth/sessions").await.body[0]["id"].as_str().expect("id").to_string();

    assert_eq!(ana.get("/api/v1/auth/sessions").await.body.as_array().expect("lista").len(), 1);
    let res =
        ana.send(Method::DELETE, &format!("/api/v1/auth/sessions/{bea_session}"), None, true).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND, "como si no existiera");
    assert_eq!(bea.get("/api/v1/auth/me").await.status, StatusCode::OK);

    // Sin sesión, y sin CSRF, nada.
    assert_eq!(app.client().get("/api/v1/auth/sessions").await.status, StatusCode::UNAUTHORIZED);
    let res = ana.post_without_csrf("/api/v1/auth/sessions/revoke-others", json!({})).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
}

// --- Cambiar la contraseña ------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn changing_the_password_keeps_this_session_and_closes_the_others(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut me = app.client();
    register_owner(&mut me, "ana@example.com", "centro").await;
    let mut elsewhere = app.client();
    login(&mut elsewhere, "ana@example.com", PASSWORD).await;
    let uri = "/api/v1/auth/password/change";

    let res = me
        .post(uri, json!({"current_password": "no-es-esta", "new_password": "nueva-clave-segura"}))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), ["current_password"]);
    let res = me.post(uri, json!({"current_password": PASSWORD, "new_password": "corta"})).await;
    assert_eq!(res.error_fields(), ["new_password"]);
    assert_eq!(elsewhere.get("/api/v1/auth/me").await.status, StatusCode::OK, "nada cambió");

    let res = me
        .post(uri, json!({"current_password": PASSWORD, "new_password": "nueva-clave-segura"}))
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert_eq!(me.get("/api/v1/auth/me").await.status, StatusCode::OK);
    assert_eq!(elsewhere.get("/api/v1/auth/me").await.status, StatusCode::UNAUTHORIZED);
    let mut again = app.client();
    assert_eq!(
        login(&mut again, "ana@example.com", PASSWORD).await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        login(&mut again, "ana@example.com", "nueva-clave-segura").await.status,
        StatusCode::OK
    );

    // Sin sesión no hay cambio posible.
    let res = app
        .client()
        .post(uri, json!({"current_password": "x", "new_password": "nueva-clave-segura"}))
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
}
