//! Utilidades compartidas por los tests de integración.
//!
//! `TestApp` construye la aplicación completa sobre la base de datos temporal
//! de `#[sqlx::test]`, con un mailer en memoria. `Client` imita a un navegador:
//! guarda las cookies que recibe y envía el token CSRF en las mutaciones.

#![allow(clippy::expect_used, dead_code)]

use std::{collections::HashMap, net::SocketAddr, sync::Arc, time::Duration};

use api::{
    app,
    config::Config,
    mail::{Email, Mailer, MemoryOutbox},
    modules::notifications::worker::{self, TickReport},
    state::AppState,
};
use axum::{
    Router,
    body::Body,
    extract::ConnectInfo,
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;

pub fn test_config() -> Config {
    Config::from_lookup(|k| match k {
        "DATABASE_URL" => Some("postgres://unused".into()),
        "APP_ENV" => Some("test".into()),
        "CORS_ALLOWED_ORIGINS" => Some("http://localhost:5173".into()),
        "APP_PUBLIC_URL" => Some("http://app.test".into()),
        _ => None,
    })
    .expect("config de test válida")
}

pub struct TestApp {
    pub router: Router,
    pub pool: PgPool,
    pub outbox: MemoryOutbox,
    state: AppState,
}

/// `true` si el mailer guarda los correos en `outbox` (y se pueden leer en el test).
fn is_memory(mailer: &Mailer) -> bool {
    matches!(mailer, Mailer::Memory(_))
}

impl TestApp {
    pub fn new(pool: PgPool) -> Self {
        let (mailer, outbox) = Mailer::memory();
        Self::with_mailer(pool, mailer, outbox)
    }

    pub fn with_mailer(pool: PgPool, mailer: Mailer, outbox: MemoryOutbox) -> Self {
        let state = AppState { db: pool.clone(), config: Arc::new(test_config()), mailer };
        Self { router: app::build(state.clone()), pool, outbox, state }
    }

    /// Ejecuta un ciclo del proceso de notificaciones (en producción corre solo).
    pub async fn deliver(&self) -> TickReport {
        worker::tick(&self.state.db, &self.state.mailer, &self.state.config)
            .await
            .expect("ciclo de notificaciones")
    }

    /// Entrega la cola y devuelve los correos enviados en ese ciclo.
    pub async fn deliver_emails(&self) -> Vec<Email> {
        let before = self.sent_emails();
        self.deliver().await;
        self.outbox.lock().expect("outbox")[before..].to_vec()
    }

    pub fn client(&self) -> Client<'_> {
        self.client_from("127.0.0.1:40000".parse().expect("ip"))
    }

    pub fn client_from(&self, ip: SocketAddr) -> Client<'_> {
        Client { app: self, cookies: HashMap::new(), csrf_override: None, ip, user_agent: None }
    }

    /// Espera (como mucho 2 s) a que llegue un correo; se envían en segundo plano.
    pub async fn wait_for_email(&self) -> Email {
        for _ in 0..40 {
            if let Some(email) = self.outbox.lock().expect("outbox").last().cloned() {
                return email;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("no se envió ningún correo");
    }

    /// Espera (como mucho 2 s) el último correo enviado a `to`.
    pub async fn wait_for_email_to(&self, to: &str) -> Email {
        for _ in 0..40 {
            if let Some(email) =
                self.outbox.lock().expect("outbox").iter().rev().find(|e| e.to == to).cloned()
            {
                return email;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("no llegó ningún correo a {to}");
    }

    /// Espera (como mucho 2 s) un correo a `to` cuyo asunto contenga `subject`.
    pub async fn wait_for_subject(&self, to: &str, subject: &str) -> Email {
        for _ in 0..40 {
            if let Some(email) = self
                .outbox
                .lock()
                .expect("outbox")
                .iter()
                .rev()
                .find(|e| e.to == to && e.subject.contains(subject))
                .cloned()
            {
                return email;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("no llegó a {to} ningún correo «{subject}»");
    }

    /// Espera el correo de verificación de `to` y lo saca de la bandeja (devuelve su token).
    pub async fn take_verification_email(&self, to: &str) -> String {
        for _ in 0..40 {
            {
                let mut out = self.outbox.lock().expect("outbox");
                if let Some(i) =
                    out.iter().position(|e| e.to == to && e.subject.contains("Confirma tu email"))
                {
                    let email = out.remove(i);
                    let token = email.text.split("verificar-email?token=").nth(1).expect("enlace");
                    return token.split_whitespace().next().expect("token").to_string();
                }
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("no llegó el correo de verificación a {to}");
    }

    pub fn sent_emails(&self) -> usize {
        self.outbox.lock().expect("outbox").len()
    }
}

#[derive(Debug)]
pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
    /// Cuerpo tal cual (para respuestas que no son JSON, como un CSV).
    pub text: String,
}

impl TestResponse {
    pub fn error_code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap_or("")
    }

    pub fn error_fields(&self) -> Vec<String> {
        self.body["error"]["fields"]
            .as_array()
            .map(|f| f.iter().filter_map(|e| e["field"].as_str().map(String::from)).collect())
            .unwrap_or_default()
    }
}

pub struct Client<'a> {
    app: &'a TestApp,
    pub cookies: HashMap<String, String>,
    /// Si se fija, se envía como `X-CSRF-Token` en lugar del valor de la cookie.
    pub csrf_override: Option<String>,
    ip: SocketAddr,
    /// Cabecera `User-Agent` que envía (para probar el dispositivo de la sesión).
    pub user_agent: Option<String>,
}

impl Client<'_> {
    pub async fn get(&mut self, uri: &str) -> TestResponse {
        self.send(Method::GET, uri, None, true).await
    }

    pub async fn post(&mut self, uri: &str, body: Value) -> TestResponse {
        self.send(Method::POST, uri, Some(body), true).await
    }

    pub async fn patch(&mut self, uri: &str, body: Value) -> TestResponse {
        self.send(Method::PATCH, uri, Some(body), true).await
    }

    /// Como `post`, pero sin la cabecera CSRF (para probar la protección).
    pub async fn post_without_csrf(&mut self, uri: &str, body: Value) -> TestResponse {
        self.send(Method::POST, uri, Some(body), false).await
    }

    pub async fn send(
        &mut self,
        method: Method,
        uri: &str,
        body: Option<Value>,
        with_csrf: bool,
    ) -> TestResponse {
        let is_mutation = !matches!(method, Method::GET | Method::HEAD);
        if is_mutation && with_csrf && !self.cookies.contains_key("rp_csrf") {
            Box::pin(self.get("/api/v1/auth/csrf")).await;
        }

        let mut req = Request::builder().method(method).uri(uri);
        if let Some(ua) = &self.user_agent {
            req = req.header(header::USER_AGENT, ua);
        }
        if !self.cookies.is_empty() {
            let cookie =
                self.cookies.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; ");
            req = req.header(header::COOKIE, cookie);
        }
        if is_mutation
            && with_csrf
            && let Some(token) = self.csrf_override.as_ref().or(self.cookies.get("rp_csrf"))
        {
            req = req.header("x-csrf-token", token);
        }
        let body = match body {
            Some(json) => {
                req = req.header(header::CONTENT_TYPE, "application/json");
                Body::from(json.to_string())
            }
            None => Body::empty(),
        };
        let mut req = req.body(body).expect("request");
        req.extensions_mut().insert(ConnectInfo(self.ip));

        let res = self.app.router.clone().oneshot(req).await.expect("respuesta");
        let status = res.status();
        let headers = res.headers().clone();
        self.store_cookies(&headers);
        let bytes = res.into_body().collect().await.expect("body").to_bytes();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        let text = String::from_utf8_lossy(&bytes).into_owned();
        TestResponse { status, headers, body, text }
    }

    fn store_cookies(&mut self, headers: &HeaderMap) {
        for value in headers.get_all(header::SET_COOKIE) {
            let raw = value.to_str().expect("set-cookie ascii");
            let pair = raw.split(';').next().unwrap_or_default();
            let (name, val) = pair.split_once('=').expect("cookie name=value");
            let removed = val.is_empty() || raw.to_ascii_lowercase().contains("max-age=0");
            if removed {
                self.cookies.remove(name);
            } else {
                self.cookies.insert(name.to_string(), val.to_string());
            }
        }
    }

    pub fn session_token(&self) -> Option<String> {
        self.cookies.get("rp_session").cloned()
    }
}

pub fn registration(email: &str, slug: &str) -> Value {
    json!({
        "full_name": "Ana Pérez",
        "email": email,
        "password": "una-clave-segura",
        "business_name": "Barbería Centro",
        "business_slug": slug,
        "business_type": "barbershop",
        "timezone": "America/Lima",
        "currency": "PEN"
    })
}

/// Registra un negocio con el email ya verificado y devuelve el `tenant_id`.
/// El cliente queda con sesión. Su correo de verificación se retira de la bandeja.
pub async fn register_owner(client: &mut Client<'_>, email: &str, slug: &str) -> String {
    register_owner_with(client, email, registration(email, slug)).await
}

/// Como `register_owner`, con un cuerpo de registro propio (p. ej. otro tipo de negocio).
pub async fn register_owner_with(client: &mut Client<'_>, email: &str, body: Value) -> String {
    let res = client.post("/api/v1/auth/register", body).await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    if is_memory(&client.app.state.mailer) {
        let token = client.app.take_verification_email(email).await;
        let verified = client.post("/api/v1/auth/email/verify", json!({ "token": token })).await;
        assert_eq!(verified.status, StatusCode::NO_CONTENT, "{:?}", verified.body);
    } else {
        // Sin bandeja que leer (mailer que falla a propósito): directamente en BD.
        sqlx::query("UPDATE users SET email_verified_at = now() WHERE email = $1")
            .bind(email)
            .execute(&client.app.pool)
            .await
            .expect("verificar");
    }
    res.body["tenant"]["id"].as_str().expect("tenant id").to_string()
}

/// Registra un negocio sin verificar el email (el correo queda en la bandeja).
pub async fn register_unverified(client: &mut Client<'_>, email: &str, slug: &str) -> TestResponse {
    let res = client.post("/api/v1/auth/register", registration(email, slug)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    res
}

/// Crea directamente en BD un usuario con rol en una empresa (para probar roles).
pub async fn insert_member(pool: &PgPool, tenant_id: &str, email: &str, role: &str) {
    let hash = api::modules::auth::password::hash("una-clave-segura".into()).await.expect("hash");
    let tenant_id: uuid::Uuid = tenant_id.parse().expect("uuid");
    let user_id: uuid::Uuid = sqlx::query_scalar(
        "INSERT INTO users (email, password_hash, full_name, email_verified_at)
         VALUES ($1, $2, 'Miembro', now()) RETURNING id",
    )
    .bind(email)
    .bind(hash)
    .fetch_one(pool)
    .await
    .expect("insert user");
    sqlx::query("INSERT INTO memberships (tenant_id, user_id, role) VALUES ($1, $2, $3)")
        .bind(tenant_id)
        .bind(user_id)
        .bind(role)
        .execute(pool)
        .await
        .expect("insert membership");
}

pub async fn login(client: &mut Client<'_>, email: &str, password: &str) -> TestResponse {
    client.post("/api/v1/auth/login", json!({ "email": email, "password": password })).await
}
