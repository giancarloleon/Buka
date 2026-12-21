//! Verificación en dos pasos (TOTP): activación, login en dos pasos, códigos de
//! recuperación, límites de intentos y desactivación.

#![allow(clippy::expect_used)]

mod common;

use api::modules::auth::totp;
use axum::http::StatusCode;
use common::{Client, TestApp, TestResponse, login, register_owner};
use serde_json::{Value, json};
use sqlx::PgPool;

const EMAIL: &str = "ana@example.com";
const PASSWORD: &str = "una-clave-segura";

fn base32_decode(s: &str) -> Vec<u8> {
    const ALPHABET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let (mut buffer, mut bits, mut out) = (0u32, 0u32, Vec::new());
    for c in s.chars() {
        buffer = (buffer << 5) | ALPHABET.find(c).expect("base32") as u32;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
        }
    }
    out
}

/// Código actual de la app. Antes olvida el último periodo usado: en un test todo
/// ocurre en el mismo periodo de 30 s y el servidor rechaza los códigos repetidos.
async fn fresh_code(app: &TestApp, secret: &[u8]) -> String {
    sqlx::query("UPDATE users SET totp_last_step = NULL")
        .execute(&app.pool)
        .await
        .expect("olvidar periodo");
    current_code(secret)
}

fn current_code(secret: &[u8]) -> String {
    let step = totp::step_of(chrono::Utc::now().timestamp());
    format!("{:06}", totp::code_at(secret, step).expect("código"))
}

/// Activa la 2FA del cliente y devuelve el secreto y los códigos de recuperación.
async fn enable(app: &TestApp, client: &mut Client<'_>) -> (Vec<u8>, Vec<String>) {
    let setup = client.post("/api/v1/auth/2fa/setup", json!({ "password": PASSWORD })).await;
    assert_eq!(setup.status, StatusCode::OK, "{:?}", setup.body);
    let secret = base32_decode(setup.body["secret"].as_str().expect("secret"));
    let code = fresh_code(app, &secret).await;
    let res = client.post("/api/v1/auth/2fa/enable", json!({ "code": code })).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    let codes = res.body["recovery_codes"]
        .as_array()
        .expect("códigos")
        .iter()
        .map(|c| c.as_str().expect("código").to_string())
        .collect();
    (secret, codes)
}

async fn second_step(client: &mut Client<'_>, code: &str) -> TestResponse {
    client.post("/api/v1/auth/login/2fa", json!({ "code": code })).await
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn enabling_requires_the_password_and_a_first_code(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, EMAIL, "centro").await;
    let mut laptop = app.client();
    login(&mut laptop, EMAIL, PASSWORD).await;

    let res = owner.post("/api/v1/auth/2fa/setup", json!({ "password": "otra" })).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), ["password"]);
    let res = app.client().post("/api/v1/auth/2fa/setup", json!({ "password": PASSWORD })).await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);

    let setup = owner.post("/api/v1/auth/2fa/setup", json!({ "password": PASSWORD })).await;
    assert_eq!(setup.status, StatusCode::OK);
    let secret_b32 = setup.body["secret"].as_str().expect("secret");
    assert_eq!(secret_b32.len(), 32, "20 bytes en base32");
    let uri = setup.body["otpauth_uri"].as_str().expect("uri");
    assert!(uri.starts_with("otpauth://totp/ReservaPro:ana%40example.com?secret="), "{uri}");
    let secret = base32_decode(secret_b32);

    // En BD el secreto está cifrado: no aparece en claro.
    let stored: Vec<u8> = sqlx::query_scalar("SELECT totp_secret FROM users WHERE email = $1")
        .bind(EMAIL)
        .fetch_one(&app.pool)
        .await
        .expect("secreto");
    assert!(!stored.windows(secret.len()).any(|w| w == secret.as_slice()));

    // Hasta confirmar el primer código no está activa.
    assert_eq!(owner.get("/api/v1/auth/2fa").await.body["enabled"], false);
    let res = owner.post("/api/v1/auth/2fa/enable", json!({ "code": "000000" })).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), ["code"]);

    let code = fresh_code(&app, &secret).await;
    let res = owner.post("/api/v1/auth/2fa/enable", json!({ "code": code })).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    let codes = res.body["recovery_codes"].as_array().expect("códigos");
    assert_eq!(codes.len(), 10);

    let status = owner.get("/api/v1/auth/2fa").await.body;
    assert_eq!(status, json!({ "enabled": true, "recovery_codes_remaining": 10 }));
    assert_eq!(owner.get("/api/v1/auth/me").await.body["user"]["two_factor_enabled"], true);
    // Las demás sesiones se cierran; la actual sigue.
    assert_eq!(laptop.get("/api/v1/auth/me").await.status, StatusCode::UNAUTHORIZED);
    app.wait_for_subject(EMAIL, "dos pasos activada").await;

    // Ya activa: no se puede volver a empezar ni a confirmar.
    let res = owner.post("/api/v1/auth/2fa/setup", json!({ "password": PASSWORD })).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    let code = fresh_code(&app, &secret).await;
    let res = owner.post("/api/v1/auth/2fa/enable", json!({ "code": code })).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn enabling_without_a_setup_is_a_conflict(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, EMAIL, "centro").await;
    let res = owner.post("/api/v1/auth/2fa/enable", json!({ "code": "123456" })).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn login_needs_the_code_after_the_password(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, EMAIL, "centro").await;
    let (secret, _) = enable(&app, &mut owner).await;

    let mut phone = app.client();
    let res = login(&mut phone, EMAIL, PASSWORD).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body, json!({ "two_factor_required": true }));
    assert!(phone.session_token().is_none(), "la contraseña sola no abre sesión");
    assert!(phone.cookies.contains_key("rp_2fa"));
    assert_eq!(phone.get("/api/v1/auth/me").await.status, StatusCode::UNAUTHORIZED);

    let res = second_step(&mut phone, "000000").await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), ["code"]);

    let code = fresh_code(&app, &secret).await;
    let res = second_step(&mut phone, &code).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    assert_eq!(res.body["user"]["email"], EMAIL);
    assert_eq!(res.body["tenant"]["slug"], "centro");
    assert!(phone.session_token().is_some());
    assert!(!phone.cookies.contains_key("rp_2fa"), "el login a medias se borra");
    assert_eq!(phone.get("/api/v1/auth/me").await.status, StatusCode::OK);
    // El mismo login a medias no sirve dos veces.
    assert_eq!(second_step(&mut phone, &code).await.status, StatusCode::BAD_REQUEST);

    // El mismo código no se acepta dos veces (alguien que lo haya visto no puede reusarlo).
    let mut thief = app.client();
    login(&mut thief, EMAIL, PASSWORD).await;
    let res = second_step(&mut thief, &code).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn recovery_codes_work_once(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, EMAIL, "centro").await;
    let (_, codes) = enable(&app, &mut owner).await;

    let mut phone = app.client();
    login(&mut phone, EMAIL, PASSWORD).await;
    // Se aceptan en mayúsculas y sin guion.
    let typed = codes[0].replace('-', "").to_uppercase();
    let res = second_step(&mut phone, &typed).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    assert_eq!(owner.get("/api/v1/auth/2fa").await.body["recovery_codes_remaining"], 9);

    let mut other = app.client();
    login(&mut other, EMAIL, PASSWORD).await;
    assert_eq!(second_step(&mut other, &codes[0]).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(second_step(&mut other, &codes[1]).await.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn half_logins_expire_and_allow_five_attempts(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, EMAIL, "centro").await;
    let (secret, _) = enable(&app, &mut owner).await;

    // Sin haber pasado por la contraseña.
    let res = second_step(&mut app.client(), "123456").await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);

    // Otra IP: el límite por IP de las rutas de auth (10 seguidas) también frena estos intentos.
    let mut phone = app.client_from("127.0.0.2:40000".parse().expect("ip"));
    login(&mut phone, EMAIL, PASSWORD).await;
    for _ in 0..4 {
        let res = second_step(&mut phone, "000000").await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    }
    let res = second_step(&mut phone, "000000").await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST, "el quinto fallo obliga a empezar de nuevo");
    let code = fresh_code(&app, &secret).await;
    assert_eq!(second_step(&mut phone, &code).await.status, StatusCode::BAD_REQUEST);

    // Un login a medias caduca a los 5 minutos.
    let mut phone = app.client_from("127.0.0.3:40000".parse().expect("ip"));
    login(&mut phone, EMAIL, PASSWORD).await;
    sqlx::query("UPDATE login_challenges SET expires_at = now() - interval '1 second'")
        .execute(&app.pool)
        .await
        .expect("caducar");
    let code = fresh_code(&app, &secret).await;
    assert_eq!(second_step(&mut phone, &code).await.status, StatusCode::BAD_REQUEST);

    // Con un login nuevo, entra.
    login(&mut phone, EMAIL, PASSWORD).await;
    assert_eq!(second_step(&mut phone, &code).await.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn a_half_login_only_opens_its_own_account(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut ana = app.client();
    register_owner(&mut ana, EMAIL, "centro").await;
    let (_, ana_codes) = enable(&app, &mut ana).await;
    let mut luis = app.client();
    register_owner(&mut luis, "luis@example.com", "norte").await;
    enable(&app, &mut luis).await;

    // El login a medias de Luis no acepta los códigos de Ana.
    let mut intruder = app.client();
    login(&mut intruder, "luis@example.com", PASSWORD).await;
    let res = second_step(&mut intruder, &ana_codes[0]).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(ana.get("/api/v1/auth/2fa").await.body["recovery_codes_remaining"], 10);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn disabling_needs_password_and_code(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, EMAIL, "centro").await;

    let body = |password: &str, code: &str| json!({ "password": password, "code": code });
    let res = owner.post("/api/v1/auth/2fa/disable", body(PASSWORD, "123456")).await;
    assert_eq!(res.status, StatusCode::CONFLICT, "no estaba activada");

    let (secret, _) = enable(&app, &mut owner).await;
    let code = fresh_code(&app, &secret).await;
    let res = owner.post("/api/v1/auth/2fa/disable", body("otra", &code)).await;
    assert_eq!(res.error_fields(), ["password"]);
    let res = owner.post("/api/v1/auth/2fa/disable", body(PASSWORD, "000000")).await;
    assert_eq!(res.error_fields(), ["code"]);
    assert_eq!(owner.get("/api/v1/auth/2fa").await.body["enabled"], true);

    let res = owner.post("/api/v1/auth/2fa/disable", body(PASSWORD, &code)).await;
    assert_eq!(res.status, StatusCode::NO_CONTENT, "{:?}", res.body);
    assert_eq!(
        owner.get("/api/v1/auth/2fa").await.body,
        json!({ "enabled": false, "recovery_codes_remaining": 0 })
    );
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM recovery_codes")
        .fetch_one(&app.pool)
        .await
        .expect("códigos");
    assert_eq!(left, 0);
    app.wait_for_subject(EMAIL, "dos pasos desactivada").await;

    // Vuelve a bastar la contraseña.
    let res = login(&mut app.client(), EMAIL, PASSWORD).await;
    assert_eq!(res.body["user"]["email"], EMAIL);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn new_recovery_codes_replace_the_old_ones(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, EMAIL, "centro").await;
    let (_, old) = enable(&app, &mut owner).await;

    // Un código de recuperación también vale como segundo factor aquí.
    let res = owner
        .post("/api/v1/auth/2fa/recovery-codes", json!({ "password": PASSWORD, "code": old[0] }))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    let new: Vec<Value> = res.body["recovery_codes"].as_array().expect("códigos").clone();
    assert_eq!(new.len(), 10);
    assert_eq!(owner.get("/api/v1/auth/2fa").await.body["recovery_codes_remaining"], 10);

    let mut phone = app.client();
    login(&mut phone, EMAIL, PASSWORD).await;
    assert_eq!(second_step(&mut phone, &old[1]).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = second_step(&mut phone, new[0].as_str().expect("código")).await;
    assert_eq!(res.status, StatusCode::OK);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn resetting_the_password_keeps_two_factor(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, EMAIL, "centro").await;
    enable(&app, &mut owner).await;

    app.client().post("/api/v1/auth/password/forgot", json!({ "email": EMAIL })).await;
    let email = app.wait_for_subject(EMAIL, "Restablece").await;
    let token = email.text.split("token=").nth(1).expect("enlace").split_whitespace().next();
    let res = app
        .client()
        .post(
            "/api/v1/auth/password/reset",
            json!({ "token": token, "new_password": "otra-clave-segura" }),
        )
        .await;
    assert_eq!(res.status, StatusCode::NO_CONTENT);

    let res = login(&mut app.client(), EMAIL, "otra-clave-segura").await;
    assert_eq!(res.body, json!({ "two_factor_required": true }));
}
