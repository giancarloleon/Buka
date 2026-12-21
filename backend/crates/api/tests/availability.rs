//! Horario de empleados, bloqueos y cálculo de disponibilidad de extremo a extremo.

#![allow(clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, Utc};
use common::{Client, TestApp, insert_member, login, register_owner};
use serde_json::{Value, json};
use sqlx::PgPool;

/// Un día de la semana que viene en Lima (dentro de la antelación máxima, lejos de la mínima).
fn next_week() -> NaiveDate {
    Utc::now().with_timezone(&chrono_tz::America::Lima).date_naive() + Duration::days(7)
}

struct Setup {
    branch: String,
    service: String,
    employee: String,
}

/// Negocio abierto todos los días de 9:00 a 12:00, un servicio de 30 min y un empleado que lo realiza.
async fn setup(client: &mut Client<'_>, slug: &str) -> Setup {
    register_owner(client, &format!("{slug}@example.com"), slug).await;
    let branch =
        client.get("/api/v1/branches").await.body[0]["id"].as_str().expect("id").to_string();
    let week: Vec<Value> =
        (1..=7).map(|d| json!({"weekday": d, "opens_at": "09:00", "closes_at": "12:00"})).collect();
    let res =
        put(client, &format!("/api/v1/branches/{branch}/hours"), json!({ "intervals": week }))
            .await;
    assert_eq!(res.status, StatusCode::OK);

    let service = client
        .post(
            "/api/v1/services",
            json!({"name": "Corte", "price_cents": 2500, "duration_minutes": 30}),
        )
        .await
        .body["id"]
        .as_str()
        .expect("id")
        .to_string();
    let employee = client
        .post(
            "/api/v1/employees",
            json!({"branch_id": branch, "display_name": "Luis", "service_ids": [service]}),
        )
        .await
        .body["id"]
        .as_str()
        .expect("id")
        .to_string();
    Setup { branch, service, employee }
}

async fn put(client: &mut Client<'_>, uri: &str, body: Value) -> common::TestResponse {
    client.send(Method::PUT, uri, Some(body), true).await
}

/// Horas locales (Lima) de los huecos devueltos.
async fn slots(client: &mut Client<'_>, query: &str) -> Vec<String> {
    let res = client.get(&format!("/api/v1/availability?{query}")).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    res.body["slots"]
        .as_array()
        .expect("slots")
        .iter()
        .map(|s| {
            let utc: chrono::DateTime<Utc> =
                s["starts_at"].as_str().expect("start").parse().expect("fecha");
            utc.with_timezone(&chrono_tz::America::Lima).format("%H:%M").to_string()
        })
        .collect()
}

fn hours(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_string()).collect()
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn availability_follows_business_hours_and_grid(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let date = next_week();

    let res =
        owner.get(&format!("/api/v1/availability?service_id={}&date={date}", s.service)).await;
    assert_eq!(res.body["timezone"], "America/Lima");
    assert_eq!(res.body["slots"][0]["employee_ids"], json!([s.employee]));

    // Rejilla de 15 min por defecto; el servicio de 30 min debe acabar antes de las 12:00.
    let got = slots(&mut owner, &format!("service_id={}&date={date}", s.service)).await;
    assert_eq!(got.first().map(String::as_str), Some("09:00"));
    assert_eq!(got.last().map(String::as_str), Some("11:30"));
    assert_eq!(got.len(), 11);

    // Con intervalo de 30 min.
    let res = owner.patch("/api/v1/tenant", json!({"slot_interval_minutes": 30})).await;
    assert_eq!(res.status, StatusCode::OK);
    let got = slots(&mut owner, &format!("service_id={}&date={date}", s.service)).await;
    assert_eq!(got, hours(&["09:00", "09:30", "10:00", "10:30", "11:00", "11:30"]));
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn booking_window_limits(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let today = Utc::now().with_timezone(&chrono_tz::America::Lima).date_naive();

    let past = today - Duration::days(1);
    assert!(slots(&mut owner, &format!("service_id={}&date={past}", s.service)).await.is_empty());

    let too_far = today + Duration::days(61);
    assert!(
        slots(&mut owner, &format!("service_id={}&date={too_far}", s.service)).await.is_empty()
    );

    owner.patch("/api/v1/tenant", json!({"max_advance_days": 90})).await;
    assert!(
        !slots(&mut owner, &format!("service_id={}&date={too_far}", s.service)).await.is_empty()
    );
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn employee_schedule_with_break_is_intersected(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let date = next_week();
    let weekday = chrono::Datelike::weekday(&date).number_from_monday();

    let uri = format!("/api/v1/employees/{}/schedule", s.employee);
    let res = owner.get(&uri).await;
    assert_eq!(res.body["uses_business_hours"], true);

    // Trabaja 8:00–10:00 y 11:00–13:00 ese día (descanso 10–11); el local abre 9–12.
    let res = put(
        &mut owner,
        &uri,
        json!({"intervals": [
            {"weekday": weekday, "opens_at": "08:00", "closes_at": "10:00"},
            {"weekday": weekday, "opens_at": "11:00", "closes_at": "13:00"}
        ]}),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    assert_eq!(res.body["uses_business_hours"], false);

    owner.patch("/api/v1/tenant", json!({"slot_interval_minutes": 30})).await;
    let got = slots(&mut owner, &format!("service_id={}&date={date}", s.service)).await;
    assert_eq!(got, hours(&["09:00", "09:30", "11:00", "11:30"]));

    // Al día siguiente no tiene tramos: libra.
    let next = date + Duration::days(1);
    assert!(slots(&mut owner, &format!("service_id={}&date={next}", s.service)).await.is_empty());

    // Lista vacía: vuelve al horario del local.
    let res = put(&mut owner, &uri, json!({"intervals": []})).await;
    assert_eq!(res.body["uses_business_hours"], true);
    assert_eq!(slots(&mut owner, &format!("service_id={}&date={next}", s.service)).await.len(), 6);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn time_blocks_remove_slots(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let date = next_week();
    owner.patch("/api/v1/tenant", json!({"slot_interval_minutes": 30})).await;

    // Bloqueo del empleado de 9:00 a 10:00, en hora local de la sucursal.
    let res = owner
        .post(
            "/api/v1/time-blocks",
            json!({"employee_id": s.employee, "starts_at": format!("{date}T09:00"), "ends_at": format!("{date}T10:00"), "reason": "Médico"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    assert_eq!(res.body["branch_id"], s.branch.as_str(), "la sucursal sale del empleado");
    // 09:00 Lima = 14:00 UTC.
    assert!(
        res.body["starts_at"].as_str().expect("start").starts_with(&format!("{date}T14:00:00"))
    );
    let block_id = res.body["id"].as_str().expect("id").to_string();

    let got = slots(&mut owner, &format!("service_id={}&date={date}", s.service)).await;
    assert_eq!(got, hours(&["10:00", "10:30", "11:00", "11:30"]));

    // Festivo de toda la sucursal ese día.
    let res = owner
        .post(
            "/api/v1/time-blocks",
            json!({"branch_id": s.branch, "starts_at": format!("{date}T00:00"), "ends_at": format!("{}T00:00", date + Duration::days(1)), "reason": "Festivo"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED);
    assert!(slots(&mut owner, &format!("service_id={}&date={date}", s.service)).await.is_empty());

    // Listado de bloqueos del empleado: incluye el suyo y el de la sucursal.
    let res = owner.get(&format!("/api/v1/time-blocks?employee_id={}", s.employee)).await;
    assert_eq!(res.body.as_array().map(Vec::len), Some(2));

    // Al borrar el festivo, vuelve la disponibilidad (menos el bloqueo del médico).
    let festivo = res
        .body
        .as_array()
        .expect("list")
        .iter()
        .find(|b| b["employee_id"].is_null())
        .expect("festivo")["id"]
        .as_str()
        .expect("id")
        .to_string();
    assert_eq!(
        owner
            .send(Method::DELETE, &format!("/api/v1/time-blocks/{festivo}"), None, true)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(slots(&mut owner, &format!("service_id={}&date={date}", s.service)).await.len(), 4);
    let _ = block_id;
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn time_block_validation(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let date = next_week();

    let res = owner
        .post("/api/v1/time-blocks", json!({"employee_id": s.employee, "starts_at": format!("{date}T10:00"), "ends_at": format!("{date}T09:00")}))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), vec!["ends_at"]);

    let res = owner
        .post(
            "/api/v1/time-blocks",
            json!({"starts_at": format!("{date}T09:00"), "ends_at": format!("{date}T10:00")}),
        )
        .await;
    assert_eq!(res.error_fields(), vec!["employee_id"]);

    let far = date + Duration::days(91);
    let res = owner
        .post("/api/v1/time-blocks", json!({"branch_id": s.branch, "starts_at": format!("{date}T00:00"), "ends_at": format!("{far}T00:00")}))
        .await;
    assert_eq!(res.error_fields(), vec!["ends_at"]);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn availability_combines_employees_and_respects_status(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let date = next_week();

    let marta = owner
        .post(
            "/api/v1/employees",
            json!({"branch_id": s.branch, "display_name": "Marta", "service_ids": [s.service]}),
        )
        .await
        .body["id"]
        .as_str()
        .expect("id")
        .to_string();
    let res =
        owner.get(&format!("/api/v1/availability?service_id={}&date={date}", s.service)).await;
    assert_eq!(res.body["slots"][0]["employee_ids"].as_array().map(Vec::len), Some(2));

    // Filtrar por empleado.
    let res = owner
        .get(&format!(
            "/api/v1/availability?service_id={}&date={date}&employee_id={marta}",
            s.service
        ))
        .await;
    assert_eq!(res.body["slots"][0]["employee_ids"], json!([marta]));

    // Empleado inactivo: desaparece.
    owner.patch(&format!("/api/v1/employees/{marta}"), json!({"is_active": false})).await;
    let res =
        owner.get(&format!("/api/v1/availability?service_id={}&date={date}", s.service)).await;
    assert_eq!(res.body["slots"][0]["employee_ids"], json!([s.employee]));

    // Servicio inactivo: sin huecos.
    owner.patch(&format!("/api/v1/services/{}", s.service), json!({"is_active": false})).await;
    assert!(slots(&mut owner, &format!("service_id={}&date={date}", s.service)).await.is_empty());
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn availability_input_validation(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    setup(&mut owner, "centro").await;

    let res = owner
        .get(&format!("/api/v1/availability?service_id={}&date=2027-01-04", uuid::Uuid::now_v7()))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), vec!["service_id"]);

    let res = owner.get("/api/v1/availability?service_id=x&date=mañana").await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert_eq!(res.error_code(), "bad_request");

    let res = owner
        .patch("/api/v1/tenant", json!({"slot_interval_minutes": 7, "max_advance_days": 0}))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), vec!["max_advance_days", "slot_interval_minutes"]);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn employee_role_reads_but_cannot_change_schedules_or_blocks(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let tenant =
        owner.get("/api/v1/auth/me").await.body["tenant"]["id"].as_str().expect("id").to_string();
    insert_member(&pool, &tenant, "emp@example.com", "employee").await;
    let mut emp = app.client();
    login(&mut emp, "emp@example.com", "una-clave-segura").await;
    let date = next_week();

    assert_eq!(
        emp.get(&format!("/api/v1/availability?service_id={}&date={date}", s.service)).await.status,
        StatusCode::OK
    );
    assert_eq!(
        emp.get(&format!("/api/v1/employees/{}/schedule", s.employee)).await.status,
        StatusCode::OK
    );
    assert_eq!(emp.get("/api/v1/time-blocks").await.status, StatusCode::OK);

    let res = put(
        &mut emp,
        &format!("/api/v1/employees/{}/schedule", s.employee),
        json!({"intervals": []}),
    )
    .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = emp
        .post("/api/v1/time-blocks", json!({"employee_id": s.employee, "starts_at": format!("{date}T09:00"), "ends_at": format!("{date}T10:00")}))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    let res = emp.patch("/api/v1/tenant", json!({"slot_interval_minutes": 30})).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn schedules_blocks_and_availability_are_isolated_per_tenant(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut a = app.client();
    let mut b = app.client();
    let sa = setup(&mut a, "empresa-a").await;
    let sb = setup(&mut b, "empresa-b").await;
    let date = next_week();

    a.post(
        "/api/v1/time-blocks",
        json!({"employee_id": sa.employee, "starts_at": format!("{date}T09:00"), "ends_at": format!("{date}T10:00")}),
    )
    .await;

    // B no ve los bloqueos de A.
    assert_eq!(b.get("/api/v1/time-blocks").await.body, json!([]));
    // Ni el horario de un empleado de A.
    assert_eq!(
        b.get(&format!("/api/v1/employees/{}/schedule", sa.employee)).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        put(
            &mut b,
            &format!("/api/v1/employees/{}/schedule", sa.employee),
            json!({"intervals": []})
        )
        .await
        .status,
        StatusCode::NOT_FOUND
    );
    // No puede bloquear a un empleado o una sucursal de A.
    let res = b
        .post("/api/v1/time-blocks", json!({"employee_id": sa.employee, "starts_at": format!("{date}T09:00"), "ends_at": format!("{date}T10:00")}))
        .await;
    assert_eq!(res.error_fields(), vec!["employee_id"]);
    let res = b
        .post("/api/v1/time-blocks", json!({"branch_id": sa.branch, "starts_at": format!("{date}T09:00"), "ends_at": format!("{date}T10:00")}))
        .await;
    assert_eq!(res.error_fields(), vec!["branch_id"]);
    // Ni consultar la disponibilidad de un servicio de A.
    let res = b.get(&format!("/api/v1/availability?service_id={}&date={date}", sa.service)).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    // Y el bloqueo de A no afecta a la disponibilidad de B.
    assert_eq!(slots(&mut b, &format!("service_id={}&date={date}", sb.service)).await.len(), 11);
}
