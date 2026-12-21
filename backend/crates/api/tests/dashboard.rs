//! Indicadores del panel: totales por estado, ingresos, series por día y
//! desgloses; permisos y aislamiento.

#![allow(clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, Utc};
use common::{Client, TestApp, insert_member, login, register_owner};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn day(offset: i64) -> NaiveDate {
    Utc::now().with_timezone(&chrono_tz::America::Lima).date_naive() + Duration::days(offset)
}

struct Setup {
    service: String,
    employee: String,
}

/// Abierto 08:00–23:59 todos los días; servicio de 30 min a 25,00.
async fn setup(owner: &mut Client<'_>, slug: &str) -> Setup {
    register_owner(owner, &format!("{slug}@example.com"), slug).await;
    let branch =
        owner.get("/api/v1/branches").await.body[0]["id"].as_str().expect("id").to_string();
    let week: Vec<Value> =
        (1..=7).map(|d| json!({"weekday": d, "opens_at": "08:00", "closes_at": "23:59"})).collect();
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
            json!({"name": "Corte", "price_cents": 2500, "duration_minutes": 30}),
        )
        .await
        .body["id"]
        .as_str()
        .expect("id")
        .to_string();
    let employee = owner
        .post(
            "/api/v1/employees",
            json!({"branch_id": branch, "display_name": "Luis", "service_ids": [service]}),
        )
        .await
        .body["id"]
        .as_str()
        .expect("id")
        .to_string();
    Setup { service, employee }
}

async fn book(
    owner: &mut Client<'_>,
    s: &Setup,
    date: NaiveDate,
    time: &str,
    name: &str,
) -> String {
    let res = owner
        .post(
            "/api/v1/bookings",
            json!({"service_id": s.service, "customer": {"full_name": name}, "starts_at": format!("{date}T{time}")}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    res.body["id"].as_str().expect("id").to_string()
}

async fn set_status(owner: &mut Client<'_>, id: &str, status: &str) {
    let res = owner.post(&format!("/api/v1/bookings/{id}/status"), json!({"status": status})).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
}

/// Mueve una reserva al pasado (para poder completarla o marcarla como no presentada).
async fn move_to_past(pool: &PgPool, id: &str, days: i32) {
    sqlx::query(
        "UPDATE bookings SET starts_at = starts_at - make_interval(days => $2),
                             ends_at = ends_at - make_interval(days => $2),
                             occupied_until = occupied_until - make_interval(days => $2)
         WHERE id = $1",
    )
    .bind(id.parse::<Uuid>().expect("uuid"))
    .bind(days)
    .execute(pool)
    .await
    .expect("update");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn summary_counts_statuses_revenue_and_breakdowns(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let tomorrow = day(1);

    // Mañana: 2 confirmadas, 1 pendiente y 1 cancelada.
    book(&mut owner, &s, tomorrow, "09:00", "A").await;
    book(&mut owner, &s, tomorrow, "10:00", "B").await;
    owner.patch("/api/v1/tenant", json!({"require_booking_approval": true})).await;
    book(&mut owner, &s, tomorrow, "11:00", "C").await;
    owner.patch("/api/v1/tenant", json!({"require_booking_approval": false})).await;
    let cancelled = book(&mut owner, &s, tomorrow, "12:00", "D").await;
    set_status(&mut owner, &cancelled, "cancelled").await;

    // Hace 2 días: 1 completada y 1 no presentada (se crean en el futuro y se mueven al pasado).
    let done = book(&mut owner, &s, day(5), "09:00", "E").await;
    let missed = book(&mut owner, &s, day(5), "10:00", "F").await;
    move_to_past(&pool, &done, 7).await;
    move_to_past(&pool, &missed, 7).await;
    set_status(&mut owner, &done, "completed").await;
    set_status(&mut owner, &missed, "no_show").await;

    let (from, to) = (day(-2), day(1));
    let res = owner.get(&format!("/api/v1/dashboard/summary?from_date={from}&to_date={to}")).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    let b = &res.body;
    assert_eq!(b["currency"], "PEN");
    assert_eq!(b["timezone"], "America/Lima");
    assert_eq!(
        b["totals"],
        json!({
            "bookings": 6, "pending": 1, "confirmed": 2, "completed": 1, "cancelled": 1, "no_show": 1,
            "revenue_completed_cents": 2500, "revenue_expected_cents": 7500, "new_customers": 6
        })
    );

    // Serie diaria completa: 4 días, los vacíos a cero. Cuentan pendientes, confirmadas y completadas.
    let days = b["by_day"].as_array().expect("days");
    assert_eq!(days.len(), 4);
    assert_eq!(days[0], json!({"date": from.to_string(), "bookings": 1, "revenue_cents": 2500}));
    assert_eq!(days[1]["bookings"], 0);
    assert_eq!(
        days[3],
        json!({"date": tomorrow.to_string(), "bookings": 3, "revenue_cents": 7500})
    );

    assert_eq!(
        b["by_service"],
        json!([{"id": s.service, "name": "Corte", "bookings": 4, "revenue_cents": 10000}])
    );
    assert_eq!(b["by_employee"][0]["name"], "Luis");
    assert_eq!(b["by_employee"][0]["bookings"], 4);
}

/// Una cita a las 23:30 de Lima ya es el día siguiente en UTC: debe contar en su día local.
#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn days_follow_the_business_timezone(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let date = day(3);
    book(&mut owner, &s, date, "23:15", "Noche").await;

    let res =
        owner.get(&format!("/api/v1/dashboard/summary?from_date={date}&to_date={date}")).await;
    assert_eq!(res.body["totals"]["bookings"], 1);
    assert_eq!(res.body["by_day"][0]["bookings"], 1);

    let next = date + Duration::days(1);
    let res =
        owner.get(&format!("/api/v1/dashboard/summary?from_date={next}&to_date={next}")).await;
    assert_eq!(res.body["totals"]["bookings"], 0);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn summary_permissions_validation_and_isolation(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut a = app.client();
    let sa = setup(&mut a, "empresa-a").await;
    book(&mut a, &sa, day(1), "09:00", "Cliente A").await;
    let mut b = app.client();
    setup(&mut b, "empresa-b").await;
    let q = format!("from_date={}&to_date={}", day(0), day(2));

    // Otra empresa no ve los datos de A.
    let res = b.get(&format!("/api/v1/dashboard/summary?{q}")).await;
    assert_eq!(res.body["totals"]["bookings"], 0);

    // Los empleados no ven los ingresos.
    let tenant =
        a.get("/api/v1/auth/me").await.body["tenant"]["id"].as_str().expect("id").to_string();
    insert_member(&pool, &tenant, "emp@example.com", "employee").await;
    let mut emp = app.client();
    login(&mut emp, "emp@example.com", "una-clave-segura").await;
    assert_eq!(
        emp.get(&format!("/api/v1/dashboard/summary?{q}")).await.status,
        StatusCode::FORBIDDEN
    );

    // Rangos no válidos.
    let res =
        a.get(&format!("/api/v1/dashboard/summary?from_date={}&to_date={}", day(2), day(0))).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    let res = a
        .get(&format!("/api/v1/dashboard/summary?from_date={}&to_date={}", day(0), day(400)))
        .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    let _ = sa.employee;
}
