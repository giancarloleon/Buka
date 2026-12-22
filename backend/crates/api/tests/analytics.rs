//! Analítica avanzada (F8): ocupación por recurso y por hora, solo en Pro;
//! permisos y aislamiento entre empresas.

#![allow(clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use chrono::{Datelike, Duration, NaiveDate, Utc};
use common::{Client, TestApp, insert_member, login, register_owner};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn day(offset: i64) -> NaiveDate {
    Utc::now().with_timezone(&chrono_tz::America::Lima).date_naive() + Duration::days(offset)
}

struct Setup {
    tenant: Uuid,
    branch: String,
    service: String,
    luis: String,
    marta: String,
}

/// Abierto 09:00–13:00 todos los días; servicio de 60 min; dos empleados.
async fn setup(owner: &mut Client<'_>, slug: &str) -> Setup {
    register_owner(owner, &format!("{slug}@example.com"), slug).await;
    let me = owner.get("/api/v1/auth/me").await;
    let tenant = me.body["tenant"]["id"].as_str().expect("id").parse().expect("uuid");
    let branch =
        owner.get("/api/v1/branches").await.body[0]["id"].as_str().expect("id").to_string();
    let week: Vec<Value> =
        (1..=7).map(|d| json!({"weekday": d, "opens_at": "09:00", "closes_at": "13:00"})).collect();
    owner
        .send(
            Method::PUT,
            &format!("/api/v1/branches/{branch}/hours"),
            Some(json!({ "intervals": week })),
            true,
        )
        .await;
    let service = owner
        .post(
            "/api/v1/services",
            json!({"name": "Fútbol 7", "price_cents": 8000, "duration_minutes": 60}),
        )
        .await
        .body["id"]
        .as_str()
        .expect("id")
        .to_string();
    let luis = create_employee(owner, &branch, &service, "Luis").await;
    let marta = create_employee(owner, &branch, &service, "Marta").await;
    Setup { tenant, branch, service, luis, marta }
}

async fn create_employee(
    owner: &mut Client<'_>,
    branch: &str,
    service: &str,
    name: &str,
) -> String {
    let res = owner
        .post(
            "/api/v1/employees",
            json!({"branch_id": branch, "display_name": name, "service_ids": [service]}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    res.body["id"].as_str().expect("id").to_string()
}

async fn book(
    owner: &mut Client<'_>,
    s: &Setup,
    employee: &str,
    date: NaiveDate,
    time: &str,
) -> String {
    let res = owner
        .post(
            "/api/v1/bookings",
            json!({"service_id": s.service, "employee_id": employee,
                   "customer": {"full_name": format!("Cliente {time}")},
                   "starts_at": format!("{date}T{time}")}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    res.body["id"].as_str().expect("id").to_string()
}

fn uri(from: NaiveDate, to: NaiveDate) -> String {
    format!("/api/v1/analytics/occupancy?from_date={from}&to_date={to}")
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn occupancy_by_resource_and_hour(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "canchas").await;
    let date = day(3);

    // Luis: 09:00 y 10:00 reservadas; una tercera cancelada no cuenta.
    book(&mut owner, &s, &s.luis, date, "09:00").await;
    book(&mut owner, &s, &s.luis, date, "10:00").await;
    let cancelled = book(&mut owner, &s, &s.luis, date, "11:00").await;
    let res = owner
        .post(&format!("/api/v1/bookings/{cancelled}/status"), json!({"status": "cancelled"}))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);

    // Marta: bloqueada de 11:00 a 13:00 (su horario abierto baja a 2 h) y una reserva a las 09:00.
    let res = owner
        .post(
            "/api/v1/time-blocks",
            json!({"employee_id": s.marta, "starts_at": format!("{date}T11:00"),
                   "ends_at": format!("{date}T13:00"), "reason": "Mantenimiento"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    book(&mut owner, &s, &s.marta, date, "09:00").await;

    let res = owner.get(&uri(date, date)).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    let b = &res.body;
    assert_eq!(b["timezone"], "America/Lima");
    assert_eq!(b["totals"], json!({"open_minutes": 360, "booked_minutes": 180}));
    assert_eq!(
        b["by_resource"],
        json!([
            {"id": s.luis, "name": "Luis", "open_minutes": 240, "booked_minutes": 120},
            {"id": s.marta, "name": "Marta", "open_minutes": 120, "booked_minutes": 60},
        ])
    );
    let weekday = date.weekday().number_from_monday();
    assert_eq!(
        b["heatmap"],
        json!([
            {"weekday": weekday, "hour": 9, "open_minutes": 120, "booked_minutes": 120},
            {"weekday": weekday, "hour": 10, "open_minutes": 120, "booked_minutes": 60},
            {"weekday": weekday, "hour": 11, "open_minutes": 60, "booked_minutes": 0},
            {"weekday": weekday, "hour": 12, "open_minutes": 60, "booked_minutes": 0},
        ])
    );

    // Una semana entera: 7 días × 4 h × 2 recursos, menos el bloqueo; el mapa cubre los 7 días.
    let res = owner.get(&uri(date, date + Duration::days(6))).await;
    assert_eq!(res.body["totals"], json!({"open_minutes": 7 * 480 - 120, "booked_minutes": 180}));
    assert_eq!(res.body["heatmap"].as_array().expect("celdas").len(), 7 * 4);
}

/// Un festivo de toda la sucursal cierra a todos los recursos.
#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn branch_blocks_close_every_resource(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "canchas").await;
    let date = day(4);
    let res = owner
        .post(
            "/api/v1/time-blocks",
            json!({"branch_id": s.branch, "starts_at": format!("{date}T00:00"),
                   "ends_at": format!("{}T00:00", date + Duration::days(1)), "reason": "Festivo"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    let res = owner.get(&uri(date, date)).await;
    assert_eq!(res.body["totals"], json!({"open_minutes": 0, "booked_minutes": 0}));
    assert_eq!(res.body["heatmap"], json!([]));
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn occupancy_is_pro_only(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "canchas").await;
    sqlx::query(
        "UPDATE subscriptions SET pro_until = now() - interval '1 second' WHERE tenant_id = $1",
    )
    .bind(s.tenant)
    .execute(&app.pool)
    .await
    .expect("expirar");

    let res = owner.get(&uri(day(0), day(6))).await;
    assert_eq!(res.status, StatusCode::PAYMENT_REQUIRED, "{:?}", res.body);
    assert_eq!(res.error_code(), "plan_limit");

    let billing = owner.get("/api/v1/billing").await.body;
    assert_eq!(billing["limits"]["analytics"], false);
    assert_eq!(billing["pro_limits"]["analytics"], true);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn occupancy_permissions_validation_and_isolation(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut a = app.client();
    let sa = setup(&mut a, "empresa-a").await;
    book(&mut a, &sa, &sa.luis, day(1), "09:00").await;
    let mut b = app.client();
    let sb = setup(&mut b, "empresa-b").await;
    let q = uri(day(1), day(1));

    // B solo ve sus recursos, sin las reservas de A.
    let res = b.get(&q).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    let ids: Vec<&str> = res.body["by_resource"]
        .as_array()
        .expect("recursos")
        .iter()
        .map(|r| r["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, [sb.luis.as_str(), sb.marta.as_str()]);
    assert_eq!(res.body["totals"]["booked_minutes"], 0);
    assert_eq!(a.get(&q).await.body["totals"]["booked_minutes"], 60);

    // Los empleados (y recepción) no ven la analítica.
    insert_member(&pool, &sa.tenant.to_string(), "emp@example.com", "employee").await;
    let mut emp = app.client();
    login(&mut emp, "emp@example.com", "una-clave-segura").await;
    assert_eq!(emp.get(&q).await.status, StatusCode::FORBIDDEN);

    // Rangos no válidos.
    assert_eq!(a.get(&uri(day(2), day(0))).await.status, StatusCode::BAD_REQUEST);
    assert_eq!(a.get(&uri(day(0), day(400))).await.status, StatusCode::BAD_REQUEST);
}
