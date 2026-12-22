//! Canchas deportivas (F7.1): el motor de reservas con canchas como recursos,
//! recepción (rol empleado) que gestiona todas las reservas, textos de los avisos,
//! límites del plan y aislamiento.

#![allow(clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, Utc};
use common::{
    Client, TestApp, TestResponse, insert_member, login, register_owner_with, registration,
};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn day(offset: i64) -> NaiveDate {
    Utc::now().with_timezone(&chrono_tz::America::Lima).date_naive() + Duration::days(offset)
}

struct Courts {
    tenant: Uuid,
    service: String,
    courts: [String; 2],
}

fn id_of(res: TestResponse) -> String {
    assert!(res.status.is_success(), "{:?}", res.body);
    res.body["id"].as_str().expect("id").to_string()
}

/// Negocio de canchas abierto de 08:00 a 23:00, con «Fútbol 5 · 60 min» en dos canchas.
async fn setup(owner: &mut Client<'_>, slug: &str) -> Courts {
    let email = format!("{slug}@example.com");
    let mut body = registration(&email, slug);
    body["business_type"] = json!("sports_court");
    body["business_name"] = json!("Canchas El Golazo");
    let tenant: Uuid = register_owner_with(owner, &email, body).await.parse().expect("uuid");

    let branch =
        owner.get("/api/v1/branches").await.body[0]["id"].as_str().expect("id").to_string();
    let week: Vec<Value> =
        (1..=7).map(|d| json!({"weekday": d, "opens_at": "08:00", "closes_at": "23:00"})).collect();
    owner
        .send(
            Method::PUT,
            &format!("/api/v1/branches/{branch}/hours"),
            Some(json!({ "intervals": week })),
            true,
        )
        .await;
    let service = id_of(
        owner
            .post(
                "/api/v1/services",
                json!({"name": "Fútbol 5", "price_cents": 8000, "duration_minutes": 60}),
            )
            .await,
    );
    let mut courts = Vec::new();
    for name in ["Cancha 1", "Cancha 2"] {
        courts.push(id_of(
            owner
                .post(
                    "/api/v1/employees",
                    json!({"branch_id": branch, "display_name": name, "service_ids": [service]}),
                )
                .await,
        ));
    }
    let [a, b] = <[String; 2]>::try_from(courts).expect("dos canchas");
    Courts { tenant, service, courts: [a, b] }
}

async fn book(client: &mut Client<'_>, s: &Courts, court: &str, time: &str) -> TestResponse {
    client
        .post(
            "/api/v1/bookings",
            json!({"service_id": s.service, "employee_id": court,
                   "starts_at": format!("{}T{time}", day(3)),
                   "customer": {"full_name": "Los Tigres", "phone": "+51 999 111 222",
                                "email": "tigres@example.com"}}),
        )
        .await
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn front_desk_manages_every_court_but_not_the_catalog(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "golazo").await;
    let me = owner.get("/api/v1/auth/me").await.body;
    assert_eq!(me["tenant"]["business_type"], "sports_court");

    insert_member(&pool, &s.tenant.to_string(), "recepcion@example.com", "employee").await;
    let mut desk = app.client();
    login(&mut desk, "recepcion@example.com", "una-clave-segura").await;
    assert_eq!(desk.get("/api/v1/auth/me").await.body["tenant"]["employee_id"], Value::Null);

    // Reserva en las dos canchas y ve todas las reservas (no solo «su agenda»).
    assert_eq!(book(&mut desk, &s, &s.courts[0], "18:00").await.status, StatusCode::CREATED);
    assert_eq!(book(&mut desk, &s, &s.courts[1], "18:00").await.status, StatusCode::CREATED);
    let from = format!("{}T00:00:00Z", day(0));
    let to = format!("{}T00:00:00Z", day(10));
    let list = desk.get(&format!("/api/v1/bookings?from={from}&to={to}")).await;
    assert_eq!(list.status, StatusCode::OK, "{:?}", list.body);
    assert_eq!(list.body.as_array().map(Vec::len), Some(2));

    // Bloquea una cancha por mantenimiento…
    let block = desk
        .post(
            "/api/v1/time-blocks",
            json!({"employee_id": s.courts[0], "starts_at": format!("{}T08:00", day(4)),
                   "ends_at": format!("{}T12:00", day(4)), "reason": "Mantenimiento"}),
        )
        .await;
    assert_eq!(block.status, StatusCode::CREATED, "{:?}", block.body);
    // …pero el catálogo y el equipo siguen siendo cosa de propietario y administradores.
    let res = desk
        .post(
            "/api/v1/services",
            json!({"name": "Vóley", "price_cents": 1, "duration_minutes": 60}),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(desk.get("/api/v1/team/members").await.status, StatusCode::FORBIDDEN);
    assert_eq!(
        desk.get("/api/v1/dashboard/summary?from_date=2026-01-01&to_date=2026-01-31").await.status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn courts_cannot_be_linked_to_accounts(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "golazo").await;
    let res = owner
        .post(
            "/api/v1/team/invitations",
            json!({"email": "ana@example.com", "role": "employee", "employee_id": s.courts[0]}),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{:?}", res.body);
    assert_eq!(res.error_fields(), ["employee_id"]);
    let res = owner
        .post("/api/v1/team/invitations", json!({"email": "ana@example.com", "role": "employee"}))
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn emails_and_limits_speak_about_courts(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "golazo").await;
    assert_eq!(book(&mut owner, &s, &s.courts[0], "20:00").await.status, StatusCode::CREATED);
    let emails = app.deliver_emails().await;
    let email = emails.iter().find(|e| e.to == "tigres@example.com").expect("confirmación");
    assert!(email.text.contains("Fútbol 5 en Cancha 1"), "{}", email.text);
    assert!(email.text.contains("El pago se hace en el local."), "{}", email.text);

    // En Free, el límite habla de canchas.
    sqlx::query(
        "UPDATE subscriptions SET pro_until = now() - interval '1 second' WHERE tenant_id = $1",
    )
    .bind(s.tenant)
    .execute(&pool)
    .await
    .expect("expirar");
    let branch =
        owner.get("/api/v1/branches").await.body[0]["id"].as_str().expect("id").to_string();
    let res = owner
        .post("/api/v1/employees", json!({"branch_id": branch, "display_name": "Cancha 3"}))
        .await;
    assert_eq!(res.status, StatusCode::PAYMENT_REQUIRED);
    assert!(res.body["error"]["message"].as_str().expect("msg").contains("1 cancha activa"));

    // La página pública dice qué tipo de negocio es.
    let profile = app.client().get("/api/v1/public/golazo").await.body;
    assert_eq!(profile["business"]["business_type"], "sports_court");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn front_desk_is_isolated_per_business(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut a = app.client();
    let sa = setup(&mut a, "golazo").await;
    let mut b = app.client();
    let sb = setup(&mut b, "chanchita").await;
    assert_eq!(book(&mut b, &sb, &sb.courts[0], "19:00").await.status, StatusCode::CREATED);

    insert_member(&pool, &sa.tenant.to_string(), "recepcion@example.com", "employee").await;
    let mut desk = app.client();
    login(&mut desk, "recepcion@example.com", "una-clave-segura").await;
    let from = format!("{}T00:00:00Z", day(0));
    let to = format!("{}T00:00:00Z", day(10));
    let list = desk.get(&format!("/api/v1/bookings?from={from}&to={to}")).await;
    assert_eq!(list.body, json!([]), "no ve las reservas de otro negocio");
    // Ni reserva en una cancha ajena.
    let res = book(&mut desk, &sa, &sb.courts[0], "19:00").await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{:?}", res.body);
}

// --- Tarifas por franja (F7.2) --------------------------------------------------------

/// Noches (18:00–23:00) a S/ 90 todos los días; el resto, el precio base (S/ 80).
fn night_rates() -> Value {
    let rates: Vec<Value> = (1..=7)
        .map(|d| json!({"weekday": d, "starts_at": "18:00", "ends_at": "23:00", "price_cents": 9000}))
        .collect();
    json!({ "rates": rates })
}

async fn put_rates(client: &mut Client<'_>, service: &str, body: Value) -> TestResponse {
    client.send(Method::PUT, &format!("/api/v1/services/{service}/rates"), Some(body), true).await
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn time_band_rates_price_slots_and_freeze_in_bookings(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "golazo").await;
    let res = put_rates(&mut owner, &s.service, night_rates()).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    assert_eq!(res.body["rates"].as_array().map(Vec::len), Some(7));
    let read = owner.get(&format!("/api/v1/services/{}/rates", s.service)).await;
    assert_eq!(
        read.body["rates"][0],
        json!({"weekday": 1, "starts_at": "18:00", "ends_at": "23:00", "price_cents": 9000})
    );

    // Cada hora libre lleva su precio.
    let slots = owner
        .get(&format!("/api/v1/availability?service_id={}&date={}", s.service, day(3)))
        .await
        .body["slots"]
        .as_array()
        .expect("slots")
        .clone();
    let price_at = |hour: &str| {
        slots
            .iter()
            .find(|x| {
                let t: chrono::DateTime<Utc> =
                    x["starts_at"].as_str().expect("t").parse().expect("fecha");
                t.with_timezone(&chrono_tz::America::Lima).format("%H:%M").to_string() == hour
            })
            .map(|x| x["price_cents"].clone())
    };
    assert_eq!(price_at("17:00"), Some(json!(8000)));
    assert_eq!(price_at("18:00"), Some(json!(9000)));

    // La reserva congela el precio de su franja, también desde la página pública.
    let day_booking = book(&mut owner, &s, &s.courts[0], "10:00").await;
    assert_eq!(day_booking.body["price_cents"], 8000);
    let night = book(&mut owner, &s, &s.courts[0], "19:00").await;
    assert_eq!(night.body["price_cents"], 9000);
    let public = app
        .client()
        .post(
            "/api/v1/public/golazo/bookings",
            json!({"service_id": s.service, "starts_at": format!("{}T20:00", day(3)),
                   "customer": {"full_name": "Ana", "phone": "+51 999 222 333"}}),
        )
        .await;
    assert_eq!(public.status, StatusCode::CREATED, "{:?}", public.body);
    assert_eq!(public.body["price_cents"], 9000);

    // Cambiar las tarifas no toca las reservas ya hechas.
    assert_eq!(
        put_rates(&mut owner, &s.service, json!({"rates": []})).await.status,
        StatusCode::OK
    );
    let id = night.body["id"].as_str().expect("id");
    assert_eq!(owner.get(&format!("/api/v1/bookings/{id}")).await.body["price_cents"], 9000);

    // La página pública anuncia el rango de precios.
    put_rates(&mut owner, &s.service, night_rates()).await;
    let profile = app.client().get("/api/v1/public/golazo").await.body;
    assert_eq!(profile["services"][0]["min_price_cents"], 8000);
    assert_eq!(profile["services"][0]["max_price_cents"], 9000);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn rates_are_validated_permissioned_and_isolated(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "golazo").await;

    let overlap = json!({"rates": [
        {"weekday": 1, "starts_at": "08:00", "ends_at": "19:00", "price_cents": 6000},
        {"weekday": 1, "starts_at": "18:00", "ends_at": "23:00", "price_cents": 9000}]});
    let res = put_rates(&mut owner, &s.service, overlap).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), ["rates[1]"]);
    let bad = json!({"rates": [{"weekday": 9, "starts_at": "08:00", "ends_at": "07:00", "price_cents": -1}]});
    assert_eq!(
        put_rates(&mut owner, &s.service, bad).await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // Recepción reserva, pero no cambia precios.
    insert_member(&pool, &s.tenant.to_string(), "recepcion@example.com", "employee").await;
    let mut desk = app.client();
    login(&mut desk, "recepcion@example.com", "una-clave-segura").await;
    assert_eq!(put_rates(&mut desk, &s.service, night_rates()).await.status, StatusCode::FORBIDDEN);
    assert_eq!(
        desk.get(&format!("/api/v1/services/{}/rates", s.service)).await.status,
        StatusCode::OK
    );

    // Otro negocio no ve ni toca las tarifas de este.
    let mut other = app.client();
    setup(&mut other, "chanchita").await;
    assert_eq!(
        other.get(&format!("/api/v1/services/{}/rates", s.service)).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        put_rates(&mut other, &s.service, night_rates()).await.status,
        StatusCode::NOT_FOUND
    );
}

// --- Varias horas en una reserva online (F7.3) ------------------------------------------

async fn public_multi(app: &TestApp, slug: &str, s: &Courts, times: &[&str]) -> TestResponse {
    let date = day(3);
    let mut body = json!({
        "service_id": s.service,
        "starts_at": format!("{date}T{}", times[0]),
        "customer": {"full_name": "Los Tigres", "phone": "+51 999 111 222"},
    });
    if times.len() > 1 {
        body["extra_starts_at"] =
            json!(times[1..].iter().map(|t| format!("{date}T{t}")).collect::<Vec<_>>());
    }
    app.client().post(&format!("/api/v1/public/{slug}/bookings"), body).await
}

async fn count(pool: &PgPool, table: &str, tenant: Uuid) -> i64 {
    sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) FROM {table} WHERE tenant_id = $1"
    )))
    .bind(tenant)
    .fetch_one(pool)
    .await
    .expect("contar")
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn customers_book_consecutive_hours_on_the_same_court(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "golazo").await;
    put_rates(&mut owner, &s.service, night_rates()).await;
    let profile = app.client().get("/api/v1/public/golazo").await.body;
    assert_eq!(profile["business"]["max_public_slots"], 2, "canchas: 2 horas por defecto");

    let res = public_multi(&app, "golazo", &s, &["17:00", "18:00"]).await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    let also = res.body["also"].as_array().expect("also");
    assert_eq!(also.len(), 1);
    assert_eq!(res.body["employee_name"], also[0]["employee_name"], "la misma cancha");
    // Cada hora con su tarifa y su propio enlace; un solo cliente.
    assert_eq!(
        (res.body["price_cents"].clone(), also[0]["price_cents"].clone()),
        (json!(8000), json!(9000))
    );
    assert_ne!(res.body["manage_token"], also[0]["manage_token"]);
    assert_eq!(count(&pool, "customers", s.tenant).await, 1);
    assert_eq!(count(&pool, "bookings", s.tenant).await, 2);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn multi_hour_bookings_are_limited_and_all_or_nothing(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "golazo").await;

    let res = public_multi(&app, "golazo", &s, &["17:00", "18:00", "19:00"]).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), ["extra_starts_at"]);
    let res = public_multi(&app, "golazo", &s, &["17:00", "17:00"]).await;
    assert_eq!(res.error_fields(), ["extra_starts_at"]);

    // La segunda hora está ocupada en las dos canchas: no se crea ninguna.
    assert_eq!(book(&mut owner, &s, &s.courts[0], "19:00").await.status, StatusCode::CREATED);
    assert_eq!(book(&mut owner, &s, &s.courts[1], "19:00").await.status, StatusCode::CREATED);
    let before = count(&pool, "bookings", s.tenant).await;
    let res = public_multi(&app, "golazo", &s, &["18:00", "19:00"]).await;
    assert!(res.status.is_client_error(), "{:?}", res.body);
    assert_eq!(count(&pool, "bookings", s.tenant).await, before, "ni la primera hora");

    // Una barbería admite una hora por defecto, y el negocio puede ampliarlo.
    let mut salon = app.client();
    common::register_owner(&mut salon, "centro@example.com", "centro").await;
    assert_eq!(
        app.client().get("/api/v1/public/centro").await.body["business"]["max_public_slots"],
        1
    );
    let res = salon.patch("/api/v1/tenant", json!({"max_public_slots": 5})).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    let res = salon.patch("/api/v1/tenant", json!({"max_public_slots": 2})).await;
    assert_eq!(res.body["max_public_slots"], 2);
}
