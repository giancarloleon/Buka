//! Analítica avanzada (F8): ocupación por recurso y por hora, clientes y canal,
//! comparación de periodos y exportación a CSV; solo en Pro; permisos y aislamiento.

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

    for path in [
        uri(day(0), day(6)),
        customers_uri(day(0), day(6)),
        comparison_uri(day(7), day(13), day(0), day(6)),
        csv_uri(day(0), day(6)),
    ] {
        let res = owner.get(&path).await;
        assert_eq!(res.status, StatusCode::PAYMENT_REQUIRED, "{path}: {:?}", res.body);
        assert_eq!(res.error_code(), "plan_limit");
    }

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
    let cq = customers_uri(day(1), day(1));
    assert_eq!(emp.get(&cq).await.status, StatusCode::FORBIDDEN);
    let compare = comparison_uri(day(1), day(1), day(0), day(0));
    assert_eq!(emp.get(&compare).await.status, StatusCode::FORBIDDEN);
    assert_eq!(emp.get(&csv_uri(day(1), day(1))).await.status, StatusCode::FORBIDDEN);

    // Comparación y CSV: B no ve las reservas de A.
    assert_eq!(b.get(&compare).await.body["current"]["totals"]["bookings"], 0);
    assert_eq!(a.get(&compare).await.body["current"]["totals"]["bookings"], 1);
    assert_eq!(b.get(&csv_uri(day(1), day(1))).await.text.lines().count(), 1);
    assert_eq!(a.get(&csv_uri(day(1), day(1))).await.text.lines().count(), 2);

    // Clientes: B no ve los de A.
    assert_eq!(b.get(&cq).await.body["customers"]["active"], 0);
    assert_eq!(b.get(&cq).await.body["top_customers"], json!([]));
    assert_eq!(a.get(&cq).await.body["customers"]["active"], 1);

    // Rangos no válidos.
    assert_eq!(a.get(&uri(day(2), day(0))).await.status, StatusCode::BAD_REQUEST);
    assert_eq!(a.get(&uri(day(0), day(400))).await.status, StatusCode::BAD_REQUEST);
    assert_eq!(a.get(&customers_uri(day(2), day(0))).await.status, StatusCode::BAD_REQUEST);
    assert_eq!(a.get(&csv_uri(day(2), day(0))).await.status, StatusCode::BAD_REQUEST);
    let res = a.get(&comparison_uri(day(0), day(1), day(1), day(0))).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    assert!(res.body["error"]["message"].as_str().expect("mensaje").contains("previous_to"));
}

// --- F8.2 Clientes y canal ------------------------------------------------------

fn customers_uri(from: NaiveDate, to: NaiveDate) -> String {
    format!("/api/v1/analytics/customers?from_date={from}&to_date={to}")
}

/// Reserva del panel para un cliente ya existente.
async fn book_for(
    owner: &mut Client<'_>,
    s: &Setup,
    customer: &str,
    date: NaiveDate,
    time: &str,
) -> String {
    let res = owner
        .post(
            "/api/v1/bookings",
            json!({"service_id": s.service, "employee_id": s.luis, "customer_id": customer,
                   "starts_at": format!("{date}T{time}")}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    res.body["id"].as_str().expect("id").to_string()
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn customers_new_returning_top_and_channels(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "canchas").await;

    // Carlos ya reservó antes del periodo (se crea en el futuro y se mueve al pasado).
    let res = owner
        .post(
            "/api/v1/bookings",
            json!({"service_id": s.service, "employee_id": s.luis,
                   "customer": {"full_name": "Carlos"}, "starts_at": format!("{}T09:00", day(5))}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    let carlos = res.body["customer_id"].as_str().expect("cliente").to_string();
    let past = res.body["id"].as_str().expect("id").parse::<Uuid>().expect("uuid");
    sqlx::query(
        "UPDATE bookings SET starts_at = starts_at - interval '10 days',
                             ends_at = ends_at - interval '10 days',
                             occupied_until = occupied_until - interval '10 days'
         WHERE id = $1",
    )
    .bind(past)
    .execute(&pool)
    .await
    .expect("al pasado");

    // En el periodo: Carlos desde el panel (una cancelada que no cuenta como cliente activo).
    book_for(&mut owner, &s, &carlos, day(2), "09:00").await;
    let cancelled = book_for(&mut owner, &s, &carlos, day(2), "10:00").await;
    let res = owner
        .post(&format!("/api/v1/bookings/{cancelled}/status"), json!({"status": "cancelled"}))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);

    // Ana, online desde la página pública.
    let mut public = app.client();
    let res = public
        .post(
            "/api/v1/public/canchas/bookings",
            json!({"service_id": s.service, "starts_at": format!("{}T10:00", day(3)),
                   "customer": {"full_name": "Ana", "phone": "+51 999 111 222"}}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);

    // Los Tigres, reserva fija de 2 semanas.
    let res = owner
        .post(
            "/api/v1/booking-series",
            json!({"service_id": s.service, "employee_id": s.marta, "first_date": day(4).to_string(),
                   "start_time": "12:00", "weeks": 2, "customer": {"full_name": "Los Tigres"}}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);

    let res = owner.get(&customers_uri(day(1), day(14))).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    let b = &res.body;
    assert_eq!(b["currency"], "PEN");
    assert_eq!(b["customers"], json!({"active": 3, "returning": 1, "new": 2}));

    let top: Vec<(&str, i64, i64)> = b["top_customers"]
        .as_array()
        .expect("top")
        .iter()
        .map(|c| {
            (
                c["name"].as_str().expect("nombre"),
                c["bookings"].as_i64().expect("n"),
                c["revenue_cents"].as_i64().expect("ingresos"),
            )
        })
        .collect();
    assert_eq!(top, [("Los Tigres", 2, 16000), ("Carlos", 1, 8000), ("Ana", 1, 8000)]);
    assert_eq!(b["top_customers"][1]["id"], carlos.as_str());

    let row = |bookings: i64, cancelled: i64, revenue: i64| {
        json!({"bookings": bookings, "cancelled": cancelled, "completed": 0, "no_show": 0,
               "revenue_cents": revenue})
    };
    let mut expected = vec![row(1, 0, 8000), row(2, 1, 8000), row(2, 0, 16000)];
    for (e, name) in expected.iter_mut().zip(["online", "panel", "recurring"]) {
        e["channel"] = json!(name);
    }
    assert_eq!(b["channels"], json!(expected));

    // Un periodo vacío: los tres canales a cero.
    let res = owner.get(&customers_uri(day(40), day(41))).await;
    assert_eq!(res.body["customers"], json!({"active": 0, "returning": 0, "new": 0}));
    assert_eq!(res.body["channels"].as_array().expect("canales").len(), 3);
    assert_eq!(res.body["channels"][2]["channel"], "recurring");
}

// --- F8.3 Comparar y exportar -----------------------------------------------------

fn comparison_uri(
    from: NaiveDate,
    to: NaiveDate,
    prev_from: NaiveDate,
    prev_to: NaiveDate,
) -> String {
    format!(
        "/api/v1/analytics/comparison?from_date={from}&to_date={to}&previous_from={prev_from}&previous_to={prev_to}"
    )
}

fn csv_uri(from: NaiveDate, to: NaiveDate) -> String {
    format!("/api/v1/analytics/bookings.csv?from_date={from}&to_date={to}")
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn comparison_returns_both_periods(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "canchas").await;
    // Una reserva en el periodo de referencia y dos en el elegido.
    book(&mut owner, &s, &s.luis, day(2), "09:00").await;
    book(&mut owner, &s, &s.luis, day(9), "09:00").await;
    book(&mut owner, &s, &s.marta, day(10), "10:00").await;

    let res = owner.get(&comparison_uri(day(8), day(14), day(1), day(7))).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    let b = &res.body;
    assert_eq!(b["currency"], "PEN");
    assert_eq!(b["current"]["from_date"], day(8).to_string());
    assert_eq!(b["previous"]["to_date"], day(7).to_string());
    assert_eq!(b["current"]["totals"]["bookings"], 2);
    assert_eq!(b["current"]["totals"]["revenue_expected_cents"], 16000);
    assert_eq!(b["previous"]["totals"]["bookings"], 1);
    // 7 días × 4 h × 2 recursos abiertos en cada periodo.
    assert_eq!(b["current"]["occupancy"], json!({"open_minutes": 3360, "booked_minutes": 120}));
    assert_eq!(b["previous"]["occupancy"], json!({"open_minutes": 3360, "booked_minutes": 60}));
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn bookings_csv_is_a_safe_spreadsheet(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "canchas").await;
    let date = day(3);
    let res = owner
        .post(
            "/api/v1/bookings",
            json!({"service_id": s.service, "employee_id": s.luis, "starts_at": format!("{date}T09:00"),
                   "customer": {"full_name": "=Ruiz, \"El Tigre\"", "phone": "+51 999 111 222",
                                "email": "tigre@example.com"}}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    let cancelled = book(&mut owner, &s, &s.marta, date, "10:00").await;
    owner
        .post(&format!("/api/v1/bookings/{cancelled}/status"), json!({"status": "cancelled"}))
        .await;

    let res = owner.get(&csv_uri(date, date)).await;
    assert_eq!(res.status, StatusCode::OK, "{}", res.text);
    assert_eq!(res.headers["content-type"], "text/csv; charset=utf-8");
    assert_eq!(
        res.headers["content-disposition"],
        format!("attachment; filename=\"reservas-{date}-{date}.csv\"").as_str()
    );
    assert_eq!(res.headers["cache-control"], "no-store");
    assert!(res.text.starts_with('\u{feff}'), "empieza con BOM");
    let lines: Vec<&str> = res.text.trim_start_matches('\u{feff}').split("\r\n").collect();
    assert_eq!(
        lines,
        [
            "Fecha,Inicio,Fin,Estado,Canal,Servicio,Empleado,Cliente,Teléfono,Email,Precio,Moneda",
            &format!(
                "{date},09:00,10:00,Confirmada,Panel,Fútbol 7,Luis,\"'=Ruiz, \"\"El Tigre\"\"\",'+51 999 111 222,tigre@example.com,80.00,PEN"
            ),
            &format!("{date},10:00,11:00,Cancelada,Panel,Fútbol 7,Marta,Cliente 10:00,,,80.00,PEN"),
            "",
        ]
    );
}
