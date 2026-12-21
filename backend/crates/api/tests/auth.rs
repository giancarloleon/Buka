//! Registro, login, sesión, CSRF, rate limiting y recuperación de contraseña.

#![allow(clippy::expect_used)]

mod common;

use axum::http::StatusCode;
use common::{TestApp, login, register_owner, registration};
use serde_json::json;
use sqlx::PgPool;

// --- Registro ---------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn register_creates_owner_tenant_and_session(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut client = app.client();

    let res = client
        .post("/api/v1/auth/register", registration("Ana@Example.com ", "barberia-centro"))
        .await;

    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    assert_eq!(res.body["user"]["email"], "ana@example.com", "email normalizado");
    assert_eq!(res.body["tenant"]["slug"], "barberia-centro");
    assert_eq!(res.body["tenant"]["role"], "owner");
    assert!(client.session_token().is_some());

    let me = client.get("/api/v1/auth/me").await;
    assert_eq!(me.status, StatusCode::OK);
    assert_eq!(me.body["user"]["full_name"], "Ana Pérez");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn session_cookie_is_http_only_and_lax(pool: PgPool) {
    let app = TestApp::new(pool);
    let res =
        app.client().post("/api/v1/auth/register", registration("a@example.com", "abc")).await;
    let cookie = res
        .headers
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok())
        .find(|c| c.starts_with("rp_session="))
        .expect("cookie de sesión")
        .to_ascii_lowercase();
    assert!(cookie.contains("httponly"));
    assert!(cookie.contains("samesite=lax"));
    assert!(cookie.contains("secure"));
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn password_is_stored_as_argon2id_hash(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    register_owner(&mut app.client(), "a@example.com", "abc").await;
    let hash: String =
        sqlx::query_scalar("SELECT password_hash FROM users").fetch_one(&pool).await.expect("hash");
    assert!(hash.starts_with("$argon2id$"));
    assert!(!hash.contains("una-clave-segura"));
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn register_rejects_duplicate_email_case_insensitively(pool: PgPool) {
    let app = TestApp::new(pool);
    register_owner(&mut app.client(), "ana@example.com", "uno").await;

    let res =
        app.client().post("/api/v1/auth/register", registration("ANA@example.com", "dos")).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.error_fields(), vec!["email"]);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn register_rejects_taken_slug_and_creates_nothing(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    register_owner(&mut app.client(), "a@example.com", "centro").await;

    let res =
        app.client().post("/api/v1/auth/register", registration("b@example.com", "centro")).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.error_fields(), vec!["business_slug"]);

    // La transacción se deshizo: el segundo usuario no quedó creado a medias.
    let users: i64 =
        sqlx::query_scalar("SELECT count(*) FROM users").fetch_one(&pool).await.expect("count");
    assert_eq!(users, 1);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn register_validates_every_field(pool: PgPool) {
    let app = TestApp::new(pool);
    let res = app
        .client()
        .post(
            "/api/v1/auth/register",
            json!({
                "full_name": "  ",
                "email": "no-es-email",
                "password": "corta",
                "business_name": "",
                "business_slug": "-Mal-",
                "business_type": "barbershop",
                "timezone": "Mars/Base",
                "currency": "soles"
            }),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.error_fields(),
        vec![
            "business_name",
            "business_slug",
            "currency",
            "email",
            "full_name",
            "password",
            "timezone"
        ]
    );
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn register_rejects_unknown_business_type_and_extra_fields(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut body = registration("a@example.com", "abc");
    body["business_type"] = json!("casino");
    let res = app.client().post("/api/v1/auth/register", body).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);

    // Un cliente no puede autoasignarse superadmin ni ningún otro campo extra.
    let mut body = registration("a@example.com", "abc");
    body["is_superadmin"] = json!(true);
    let res = app.client().post("/api/v1/auth/register", body).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
}

// --- Login / logout ---------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn login_with_valid_credentials(pool: PgPool) {
    let app = TestApp::new(pool);
    register_owner(&mut app.client(), "ana@example.com", "abc").await;

    let mut client = app.client();
    let res = login(&mut client, " ANA@example.com", "una-clave-segura").await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    assert_eq!(res.body["tenant"]["role"], "owner");
    assert_eq!(client.get("/api/v1/auth/me").await.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn login_failures_do_not_reveal_whether_email_exists(pool: PgPool) {
    let app = TestApp::new(pool);
    register_owner(&mut app.client(), "ana@example.com", "abc").await;

    let wrong_password = login(&mut app.client(), "ana@example.com", "incorrecta").await;
    let unknown_email = login(&mut app.client(), "nadie@example.com", "incorrecta").await;

    assert_eq!(wrong_password.status, StatusCode::UNAUTHORIZED);
    assert_eq!(wrong_password.error_code(), "invalid_credentials");
    assert_eq!(wrong_password.status, unknown_email.status);
    assert_eq!(wrong_password.body, unknown_email.body);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn each_login_creates_a_new_session(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut client = app.client();
    register_owner(&mut client, "ana@example.com", "abc").await;
    let first = client.session_token();
    login(&mut client, "ana@example.com", "una-clave-segura").await;
    assert_ne!(first, client.session_token(), "evita la fijación de sesión");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn me_requires_a_session(pool: PgPool) {
    let app = TestApp::new(pool);
    let res = app.client().get("/api/v1/auth/me").await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
    assert_eq!(res.error_code(), "unauthorized");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn forged_session_cookie_is_rejected(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut client = app.client();
    client.cookies.insert("rp_session".into(), "inventado".into());
    assert_eq!(client.get("/api/v1/auth/me").await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn logout_revokes_the_session_server_side(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut client = app.client();
    register_owner(&mut client, "ana@example.com", "abc").await;
    let stolen = client.session_token().expect("token");

    let res = client.post("/api/v1/auth/logout", json!({})).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);
    assert!(client.session_token().is_none(), "la cookie se borra");

    // Aunque alguien hubiera copiado la cookie, ya no sirve.
    let mut attacker = app.client();
    attacker.cookies.insert("rp_session".into(), stolen);
    assert_eq!(attacker.get("/api/v1/auth/me").await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn idle_and_absolute_expiry_are_enforced(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut client = app.client();
    register_owner(&mut client, "ana@example.com", "abc").await;

    sqlx::query("UPDATE sessions SET idle_expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .expect("update");
    assert_eq!(client.get("/api/v1/auth/me").await.status, StatusCode::UNAUTHORIZED);

    login(&mut client, "ana@example.com", "una-clave-segura").await;
    sqlx::query("UPDATE sessions SET absolute_expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .expect("update");
    assert_eq!(client.get("/api/v1/auth/me").await.status, StatusCode::UNAUTHORIZED);
}

// --- CSRF -------------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn mutations_without_csrf_token_are_rejected(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut client = app.client();
    let res = client
        .post_without_csrf("/api/v1/auth/register", registration("a@example.com", "abc"))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.error_code(), "csrf_invalid");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn csrf_header_must_match_cookie(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut client = app.client();
    client.get("/api/v1/auth/csrf").await;
    client.csrf_override = Some("valor-distinto".into());
    let res = login(&mut client, "a@example.com", "x").await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.error_code(), "csrf_invalid");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn csrf_endpoint_reuses_existing_token(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut client = app.client();
    let first = client.get("/api/v1/auth/csrf").await.body["csrf_token"].clone();
    let second = client.get("/api/v1/auth/csrf").await.body["csrf_token"].clone();
    assert!(first.is_string());
    assert_eq!(first, second);
}

// --- Rate limiting ----------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn login_is_rate_limited_per_ip(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut attacker = app.client_from("203.0.113.7:5000".parse().expect("ip"));
    let mut statuses = Vec::new();
    for _ in 0..11 {
        statuses.push(login(&mut attacker, "ana@example.com", "x").await.status);
    }
    assert!(statuses[..10].iter().all(|s| *s == StatusCode::UNAUTHORIZED), "{statuses:?}");
    let blocked = login(&mut attacker, "ana@example.com", "x").await;
    assert_eq!(blocked.status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(blocked.error_code(), "too_many_requests");
    assert!(blocked.headers.contains_key("retry-after"));

    // Otra IP no se ve afectada.
    let mut other = app.client_from("198.51.100.1:5000".parse().expect("ip"));
    assert_eq!(login(&mut other, "ana@example.com", "x").await.status, StatusCode::UNAUTHORIZED);
}

// --- Recuperación de contraseña ---------------------------------------------

fn token_from(email_text: &str) -> String {
    email_text
        .split("token=")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .expect("enlace con token")
        .to_string()
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn password_reset_full_flow(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "ana@example.com", "abc").await;

    let mut anon = app.client();
    let res = anon.post("/api/v1/auth/password/forgot", json!({"email": "ana@example.com"})).await;
    assert_eq!(res.status, StatusCode::ACCEPTED);

    let email = app.wait_for_email().await;
    assert_eq!(email.to, "ana@example.com");
    assert!(email.text.contains("http://app.test/reset-password?token="));
    let token = token_from(&email.text);

    let res = anon
        .post(
            "/api/v1/auth/password/reset",
            json!({"token": token, "new_password": "nueva-clave-123"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{:?}", res.body);

    // Las sesiones abiertas se revocan.
    assert_eq!(owner.get("/api/v1/auth/me").await.status, StatusCode::UNAUTHORIZED);
    // Solo vale la contraseña nueva.
    assert_eq!(
        login(&mut app.client(), "ana@example.com", "una-clave-segura").await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        login(&mut app.client(), "ana@example.com", "nueva-clave-123").await.status,
        StatusCode::OK
    );

    // El token es de un solo uso.
    let reuse = anon
        .post(
            "/api/v1/auth/password/reset",
            json!({"token": token, "new_password": "otra-clave-456"}),
        )
        .await;
    assert_eq!(reuse.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn forgot_password_for_unknown_email_looks_identical(pool: PgPool) {
    let app = TestApp::new(pool);
    register_owner(&mut app.client(), "ana@example.com", "abc").await;

    let known = app
        .client()
        .post("/api/v1/auth/password/forgot", json!({"email": "ana@example.com"}))
        .await;
    app.wait_for_email().await;
    let unknown = app
        .client()
        .post("/api/v1/auth/password/forgot", json!({"email": "nadie@example.com"}))
        .await;

    assert_eq!(known.status, unknown.status);
    assert_eq!(known.body, unknown.body);
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(app.sent_emails(), 1, "no se envía nada a emails desconocidos");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn expired_or_superseded_reset_tokens_are_rejected(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    register_owner(&mut app.client(), "ana@example.com", "abc").await;
    let mut anon = app.client();

    anon.post("/api/v1/auth/password/forgot", json!({"email": "ana@example.com"})).await;
    let first = token_from(&app.wait_for_email().await.text);
    app.outbox.lock().expect("outbox").clear();
    anon.post("/api/v1/auth/password/forgot", json!({"email": "ana@example.com"})).await;
    let second = token_from(&app.wait_for_email().await.text);

    let body = |t: &str| json!({"token": t, "new_password": "nueva-clave-123"});
    let res = anon.post("/api/v1/auth/password/reset", body(&first)).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "un enlace nuevo invalida el anterior");

    sqlx::query("UPDATE password_reset_tokens SET expires_at = now() - interval '1 second'")
        .execute(&pool)
        .await
        .expect("update");
    let res = anon.post("/api/v1/auth/password/reset", body(&second)).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "enlace caducado");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn reset_tokens_are_stored_hashed(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    register_owner(&mut app.client(), "ana@example.com", "abc").await;
    app.client().post("/api/v1/auth/password/forgot", json!({"email": "ana@example.com"})).await;
    let token = token_from(&app.wait_for_email().await.text);

    let stored: Vec<u8> = sqlx::query_scalar("SELECT token_hash FROM password_reset_tokens")
        .fetch_one(&pool)
        .await
        .expect("hash");
    assert_ne!(stored, token.as_bytes());
    assert_eq!(stored.len(), 32, "SHA-256");
}
