//! Página pública de reservas: perfil, disponibilidad, reserva del cliente,
//! enlace de gestión, límites de uso y aislamiento.

#![allow(clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use common::{Client, TestApp, TestResponse, register_owner};
use serde_json::{Value, json};
use sqlx::PgPool;

const LIMA: chrono_tz::Tz = chrono_tz::America::Lima;

fn lima_today() -> NaiveDate {
    Utc::now().with_timezone(&LIMA).date_naive()
}

struct Setup {
    slug: String,
    branch: String,
    service: String,
    employee: String,
}

/// Abierto todos los días de 00:00 a 23:59 (para poder probar la antelación hoy).
/// Servicio de 30 min a 25,00 y un empleado.
async fn setup(owner: &mut Client<'_>, slug: &str) -> Setup {
    register_owner(owner, &format!("{slug}@example.com"), slug).await;
    let branch =
        owner.get("/api/v1/branches").await.body[0]["id"].as_str().expect("id").to_string();
    let week: Vec<Value> =
        (1..=7).map(|d| json!({"weekday": d, "opens_at": "00:00", "closes_at": "23:59"})).collect();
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
        .post("/api/v1/employees", json!({"branch_id": branch, "display_name": "Luis", "email": "luis@example.com", "service_ids": [service]}))
        .await
        .body["id"]
        .as_str()
        .expect("id")
        .to_string();
    Setup { slug: slug.into(), branch, service, employee }
}

fn customer(phone: &str, email: &str) -> Value {
    json!({"full_name": "Carlos Ruiz", "phone": phone, "email": email})
}

async fn public_book(
    client: &mut Client<'_>,
    s: &Setup,
    starts_at: &str,
    customer: Value,
) -> TestResponse {
    client
        .post(
            &format!("/api/v1/public/{}/bookings", s.slug),
            json!({"service_id": s.service, "starts_at": starts_at, "customer": customer}),
        )
        .await
}

/// Primera hora libre (hora local "AAAA-MM-DDTHH:MM") para un día dado.
async fn first_slot(client: &mut Client<'_>, s: &Setup, date: NaiveDate) -> String {
    let res = client
        .get(&format!(
            "/api/v1/public/{}/availability?service_id={}&date={date}",
            s.slug, s.service
        ))
        .await;
    let start: DateTime<Utc> =
        res.body["slots"][0]["starts_at"].as_str().expect("slot").parse().expect("fecha");
    start.with_timezone(&LIMA).format("%Y-%m-%dT%H:%M").to_string()
}

fn tomorrow() -> NaiveDate {
    lima_today() + Duration::days(1)
}

// --- Perfil -----------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn profile_exposes_only_public_data(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    owner
        .patch(
            &format!("/api/v1/branches/{}", s.branch),
            json!({"address": "Av. Larco 123", "phone": "+51 1 234"}),
        )
        .await;
    // Un servicio inactivo y uno sin empleados no deben aparecer.
    owner
        .post(
            "/api/v1/services",
            json!({"name": "Tinte", "price_cents": 1, "duration_minutes": 30, "is_active": false}),
        )
        .await;
    owner
        .post(
            "/api/v1/services",
            json!({"name": "Barba", "price_cents": 1, "duration_minutes": 15}),
        )
        .await;

    let mut visitor = app.client();
    let res = visitor.get("/api/v1/public/centro").await;
    assert_eq!(res.status, StatusCode::OK);
    let body = &res.body;
    assert_eq!(body["business"]["name"], "Barbería Centro");
    assert_eq!(body["business"]["address"], "Av. Larco 123");
    assert_eq!(body["business"]["max_advance_days"], 60);
    let names: Vec<&str> = body["services"]
        .as_array()
        .expect("list")
        .iter()
        .filter_map(|x| x["name"].as_str())
        .collect();
    assert_eq!(names, ["Corte"]);
    assert_eq!(body["employees"], json!([{"id": s.employee, "display_name": "Luis"}]));
    // Horario de la sucursal principal, para «Abierto hoy».
    assert_eq!(body["opening_hours"].as_array().map(Vec::len), Some(7));
    assert_eq!(
        body["opening_hours"][0],
        json!({"weekday": 1, "opens_at": "00:00", "closes_at": "23:59"})
    );
    assert!(!body.to_string().contains("luis@example.com"), "no se expone el email del empleado");

    assert_eq!(visitor.get("/api/v1/public/no-existe").await.status, StatusCode::NOT_FOUND);
}

// --- Disponibilidad -----------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn public_availability_respects_minimum_advance(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let mut visitor = app.client();

    let res = visitor
        .get(&format!(
            "/api/v1/public/{}/availability?service_id={}&date={}",
            s.slug,
            s.service,
            lima_today()
        ))
        .await;
    let earliest = Utc::now() + Duration::minutes(59);
    for slot in res.body["slots"].as_array().expect("slots") {
        let start: DateTime<Utc> = slot["starts_at"].as_str().expect("t").parse().expect("fecha");
        assert!(start >= earliest, "{start} es antes de la antelación mínima");
    }

    let far = lima_today() + Duration::days(61);
    let res = visitor
        .get(&format!("/api/v1/public/{}/availability?service_id={}&date={far}", s.slug, s.service))
        .await;
    assert_eq!(res.body["slots"], json!([]));
}

// --- Reservar -----------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn customer_books_an_offered_slot(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let mut visitor = app.client();
    let slot = first_slot(&mut visitor, &s, tomorrow()).await;

    let res =
        public_book(&mut visitor, &s, &slot, customer("+51 999 111", "Carlos@Example.com")).await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    assert_eq!(res.body["status"], "confirmed");
    assert_eq!(res.body["business_name"], "Barbería Centro");
    assert_eq!(res.body["employee_name"], "Luis");
    let token = res.body["manage_token"].as_str().expect("token").to_string();
    assert_eq!(token.len(), 43);
    let id = res.body["id"].as_str().expect("id").to_string();

    // El negocio la ve en su agenda; no la creó ningún usuario del panel.
    assert_eq!(
        owner.get(&format!("/api/v1/bookings/{id}")).await.body["customer_name"],
        "Carlos Ruiz"
    );
    let created_by: Option<uuid::Uuid> =
        sqlx::query_scalar("SELECT created_by FROM bookings WHERE id = $1::uuid")
            .bind(&id)
            .fetch_one(&pool)
            .await
            .expect("row");
    assert!(created_by.is_none());

    // Email de confirmación (vía la cola) con su propio enlace de gestión.
    let emails = app.deliver_emails().await;
    let email = emails.iter().find(|e| e.to == "carlos@example.com").expect("correo al cliente");
    assert!(email.text.contains("confirmada"));
    let prefix = format!("http://app.test/b/centro/reserva/{id}?token=");
    let link_token = email.text.split(&prefix).nth(1).expect("enlace").split_whitespace().next();
    let link_token = link_token.expect("token del enlace");
    assert_ne!(link_token, token, "cada correo lleva su propio enlace");
    for t in [token.as_str(), link_token] {
        let view = visitor.get(&format!("/api/v1/public/centro/bookings/{id}?token={t}")).await;
        assert_eq!(view.status, StatusCode::OK, "ambos enlaces valen");
    }

    // La misma hora ya no está libre.
    let res = public_book(&mut app.client(), &s, &slot, customer("+51 900", "")).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn customers_can_only_book_offered_times_within_the_window(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let mut visitor = app.client();

    // Fuera de la rejilla (el personal sí podría).
    let res = public_book(
        &mut visitor,
        &s,
        &format!("{}T10:10", tomorrow()),
        customer("+51 999 111", ""),
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), vec!["starts_at"]);

    // Dentro de la antelación mínima (en los próximos minutos).
    let soon = (Utc::now() + Duration::minutes(15)).with_timezone(&LIMA);
    let soon = format!("{}T{}", soon.date_naive(), soon.format("%H:%M"));
    let res = public_book(&mut visitor, &s, &soon, customer("+51 999 111", "")).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Más allá de la antelación máxima.
    let far = format!("{}T10:00", lima_today() + Duration::days(61));
    assert_eq!(
        public_book(&mut visitor, &s, &far, customer("+51 999 111", "")).await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn customer_matching_requires_email_and_phone(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let day = tomorrow();
    let mut visitor = app.client();

    let a = public_book(
        &mut visitor,
        &s,
        &format!("{day}T10:00"),
        customer("+51 999", "ana@example.com"),
    )
    .await;
    let b = public_book(
        &mut visitor,
        &s,
        &format!("{day}T11:00"),
        customer("+51 999", "ana@example.com"),
    )
    .await;
    let c = public_book(
        &mut visitor,
        &s,
        &format!("{day}T12:00"),
        customer("+51 888", "ana@example.com"),
    )
    .await;
    for r in [&a, &b, &c] {
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    }
    let customer_of = |r: &TestResponse| r.body["id"].as_str().map(String::from);
    let ca = owner.get(&format!("/api/v1/bookings/{}", customer_of(&a).expect("id"))).await.body["customer_id"].clone();
    let cb = owner.get(&format!("/api/v1/bookings/{}", customer_of(&b).expect("id"))).await.body["customer_id"].clone();
    let cc = owner.get(&format!("/api/v1/bookings/{}", customer_of(&c).expect("id"))).await.body["customer_id"].clone();
    assert_eq!(ca, cb, "mismo email y teléfono → misma ficha");
    assert_ne!(ca, cc, "solo el email coincide → ficha nueva");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn approval_mode_creates_pending_requests(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    owner.patch("/api/v1/tenant", json!({"require_booking_approval": true})).await;

    let res = public_book(
        &mut app.client(),
        &s,
        &format!("{}T10:00", tomorrow()),
        customer("+51 999", "c@example.com"),
    )
    .await;
    assert_eq!(res.body["status"], "pending");
    let emails = app.deliver_emails().await;
    let to_customer = emails.iter().find(|e| e.to == "c@example.com").expect("correo al cliente");
    assert!(to_customer.text.contains("pendiente"));
}

// --- Gestionar la reserva -------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn manage_link_shows_and_cancels_the_booking(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let other = setup(&mut app.client(), "otro").await;
    let mut visitor = app.client();
    let slot = format!("{}T10:00", tomorrow());
    let created = public_book(&mut visitor, &s, &slot, customer("+51 999", "")).await.body;
    let id = created["id"].as_str().expect("id");
    let token = created["manage_token"].as_str().expect("token");

    let mut stranger = app.client();
    let view = stranger.get(&format!("/api/v1/public/centro/bookings/{id}?token={token}")).await;
    assert_eq!(view.status, StatusCode::OK);
    assert_eq!(view.body["service_name"], "Corte");
    assert!(view.body.get("manage_token").is_none());

    // Token incorrecto u otra empresa: como si no existiera.
    assert_eq!(
        stranger.get(&format!("/api/v1/public/centro/bookings/{id}?token=falso")).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        stranger
            .get(&format!("/api/v1/public/{}/bookings/{id}?token={token}", other.slug))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let res = stranger
        .post(&format!("/api/v1/public/centro/bookings/{id}/cancel"), json!({"token": "falso"}))
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    // Cancelar libera la hora (y repetir es inocuo).
    let res = stranger
        .post(&format!("/api/v1/public/centro/bookings/{id}/cancel"), json!({"token": token}))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["status"], "cancelled");
    let res = stranger
        .post(&format!("/api/v1/public/centro/bookings/{id}/cancel"), json!({"token": token}))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(
        owner.get(&format!("/api/v1/bookings/{id}")).await.body["cancellation_reason"],
        "Cancelada por el cliente"
    );
    assert_eq!(
        public_book(&mut visitor, &s, &slot, customer("+51 777", "")).await.status,
        StatusCode::CREATED
    );
}

// --- Protección -----------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn public_input_is_validated_and_csrf_protected(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let mut visitor = app.client();
    let slot = format!("{}T10:00", tomorrow());

    let res =
        public_book(&mut visitor, &s, &slot, json!({"full_name": " ", "phone": "1", "email": "x"}))
            .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), vec!["customer.email", "customer.full_name", "customer.phone"]);

    // Un cliente no puede fijar el estado ni otros campos internos.
    let res = visitor
        .post(
            &format!("/api/v1/public/{}/bookings", s.slug),
            json!({"service_id": s.service, "starts_at": slot, "customer": customer("+51 999", ""), "status": "completed"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);

    let res = visitor
        .post_without_csrf(
            &format!("/api/v1/public/{}/bookings", s.slug),
            json!({"service_id": s.service, "starts_at": slot, "customer": customer("+51 999", "")}),
        )
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn public_booking_is_rate_limited(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let mut bot = app.client_from("203.0.113.9:4000".parse().expect("ip"));
    let mut statuses = Vec::new();
    for hour in 6..12 {
        statuses.push(
            public_book(
                &mut bot,
                &s,
                &format!("{}T{hour:02}:00", tomorrow()),
                customer("+51 999", ""),
            )
            .await
            .status,
        );
    }
    assert!(statuses[..5].iter().all(|st| *st == StatusCode::CREATED), "{statuses:?}");
    assert_eq!(statuses[5], StatusCode::TOO_MANY_REQUESTS);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn public_endpoints_are_isolated_per_business(pool: PgPool) {
    let app = TestApp::new(pool);
    let a = setup(&mut app.client(), "empresa-a").await;
    let b = setup(&mut app.client(), "empresa-b").await;
    let mut visitor = app.client();

    // Servicio de B reservado en la página de A → no existe en A.
    let res = visitor
        .post(
            "/api/v1/public/empresa-a/bookings",
            json!({"service_id": b.service, "starts_at": format!("{}T10:00", tomorrow()), "customer": customer("+51 999", "")}),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    // Ni el empleado de B.
    let res = visitor
        .post(
            "/api/v1/public/empresa-a/bookings",
            json!({"service_id": a.service, "employee_id": b.employee, "starts_at": format!("{}T10:00", tomorrow()), "customer": customer("+51 999", "")}),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    // Ni su disponibilidad.
    let res = visitor
        .get(&format!(
            "/api/v1/public/empresa-a/availability?service_id={}&date={}",
            b.service,
            tomorrow()
        ))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
}

// --- Reprogramar desde el enlace --------------------------------------------------

/// Cada llamada sale de una IP distinta para no agotar la cuota pública de escritura.
async fn reschedule(
    app: &TestApp,
    slug: &str,
    id: &str,
    token: &str,
    starts_at: &str,
) -> TestResponse {
    static NEXT_IP: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);
    let n = NEXT_IP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    app.client_from(format!("198.51.100.{n}:4000").parse().expect("ip"))
        .post(
            &format!("/api/v1/public/{slug}/bookings/{id}/reschedule"),
            json!({"token": token, "starts_at": starts_at}),
        )
        .await
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn customer_reschedules_from_the_manage_link(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let other = setup(&mut app.client(), "otro").await;
    let mut visitor = app.client();
    let day = tomorrow();
    let created = public_book(
        &mut visitor,
        &s,
        &format!("{day}T10:00"),
        customer("+51 999", "c@example.com"),
    )
    .await
    .body;
    let id = created["id"].as_str().expect("id");
    let token = created["manage_token"].as_str().expect("token");
    assert_eq!(created["can_cancel"], true);
    assert_eq!(created["can_reschedule"], true);
    assert_eq!(created["reschedules_left"], 2);
    assert_eq!(created["service_id"], s.service.as_str());
    assert!(created.get("customer_reschedules").is_none());
    app.deliver_emails().await;

    // Token incorrecto u otra empresa: como si no existiera.
    let mut stranger = app.client();
    for (slug, tok) in [("centro", "falso"), (other.slug.as_str(), token)] {
        let res = reschedule(&app, slug, id, tok, &format!("{day}T11:00")).await;
        assert_eq!(res.status, StatusCode::NOT_FOUND, "{slug}");
    }
    // Solo horas ofrecidas.
    let res = reschedule(&app, "centro", id, token, &format!("{day}T11:07")).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), vec!["starts_at"]);

    let res = reschedule(&app, "centro", id, token, &format!("{day}T11:00")).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["reschedules_left"], 1);
    let starts: DateTime<Utc> = res.body["starts_at"].as_str().expect("fecha").parse().expect("f");
    assert_eq!(starts.with_timezone(&LIMA).format("%H:%M").to_string(), "11:00");

    // Avisos: confirmación al cliente (con su enlace) y al equipo.
    let emails = app.deliver_emails().await;
    let to_customer = emails.iter().find(|e| e.to == "c@example.com").expect("al cliente");
    assert!(to_customer.subject.starts_with("Has cambiado tu reserva"));
    assert!(to_customer.text.contains("/b/centro/reserva/"));
    let to_owner = emails.iter().find(|e| e.to == "centro@example.com").expect("al equipo");
    assert!(to_owner.subject.starts_with("Cambio de hora: Carlos"));

    // La hora anterior queda libre; la ocupada no se puede tomar.
    assert_eq!(
        public_book(&mut visitor, &s, &format!("{day}T10:00"), customer("+51 777", ""))
            .await
            .status,
        StatusCode::CREATED
    );
    let res = reschedule(&app, "centro", id, token, &format!("{day}T10:00")).await;
    assert_eq!(res.status, StatusCode::CONFLICT);

    // Moverla unos minutos dentro de su propio hueco sí se puede (no choca consigo misma).
    let res = reschedule(&app, "centro", id, token, &format!("{day}T11:15")).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["reschedules_left"], 0);
    assert_eq!(res.body["can_reschedule"], false);
    // Agotados los cambios: 409, aunque sigue pudiendo cancelar.
    let res = reschedule(&app, "centro", id, token, &format!("{day}T14:00")).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert!(
        res.body["error"]["message"].as_str().unwrap_or_default().contains("2 veces"),
        "{:?}",
        res.body
    );
    let res = stranger
        .post(&format!("/api/v1/public/centro/bookings/{id}/cancel"), json!({"token": token}))
        .await;
    assert_eq!(res.status, StatusCode::OK);
    // Cancelada, ya no se reprograma.
    let res = reschedule(&app, "centro", id, token, &format!("{day}T14:00")).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn customer_changes_follow_the_business_rules(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let mut visitor = app.client();
    let day = tomorrow();
    let created =
        public_book(&mut visitor, &s, &format!("{day}T10:00"), customer("+51 999", "")).await.body;
    let id = created["id"].as_str().expect("id");
    let token = created["manage_token"].as_str().expect("token");
    let view_url = format!("/api/v1/public/centro/bookings/{id}?token={token}");

    // Plazo de 48 h: la cita de mañana ya no se cambia ni se cancela online.
    let res = owner.patch("/api/v1/tenant", json!({"customer_change_min_hours": 48})).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["customer_change_min_hours"], 48);
    let view = visitor.get(&view_url).await.body;
    assert_eq!(
        (view["can_cancel"].clone(), view["can_reschedule"].clone()),
        (json!(false), json!(false))
    );
    let res = reschedule(&app, "centro", id, token, &format!("{day}T11:00")).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert!(res.body["error"]["message"].as_str().unwrap_or_default().contains("48 h"));
    let res = visitor
        .post(&format!("/api/v1/public/centro/bookings/{id}/cancel"), json!({"token": token}))
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);

    // Sin cambios de hora permitidos: puede cancelar, no reprogramar.
    owner
        .patch(
            "/api/v1/tenant",
            json!({"customer_change_min_hours": 0, "customer_max_reschedules": 0}),
        )
        .await;
    let view = visitor.get(&view_url).await.body;
    assert_eq!(
        (view["can_cancel"].clone(), view["can_reschedule"].clone()),
        (json!(true), json!(false))
    );
    let res = reschedule(&app, "centro", id, token, &format!("{day}T11:00")).await;
    assert_eq!(res.status, StatusCode::CONFLICT);

    // Con aprobación, la nueva hora vuelve a quedar pendiente.
    owner
        .patch(
            "/api/v1/tenant",
            json!({"customer_max_reschedules": 1, "require_booking_approval": true}),
        )
        .await;
    let res = reschedule(&app, "centro", id, token, &format!("{day}T11:00")).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["status"], "pending");

    // Los ajustes se validan.
    let res = owner
        .patch(
            "/api/v1/tenant",
            json!({"customer_change_min_hours": 169, "customer_max_reschedules": 11}),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), vec!["customer_change_min_hours", "customer_max_reschedules"]);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn customer_reschedule_is_validated_and_isolated(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let other = setup(&mut app.client(), "otro").await;
    let mut visitor = app.client();
    let day = tomorrow();
    let created =
        public_book(&mut visitor, &s, &format!("{day}T10:00"), customer("+51 999", "")).await.body;
    let id = created["id"].as_str().expect("id");
    let token = created["manage_token"].as_str().expect("token");
    let url = format!("/api/v1/public/centro/bookings/{id}/reschedule");

    // Campos internos o sin CSRF: rechazado.
    let res = visitor
        .post(
            &url,
            json!({"token": token, "starts_at": format!("{day}T11:00"), "status": "confirmed"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    let res = visitor
        .post_without_csrf(&url, json!({"token": token, "starts_at": format!("{day}T11:00")}))
        .await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    // Un empleado de otra empresa no existe aquí.
    let res = visitor
        .post(
            &url,
            json!({"token": token, "starts_at": format!("{day}T11:00"), "employee_id": other.employee}),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), vec!["employee_id"]);
    // Fuera de la ventana de reserva.
    let far = lima_today() + Duration::days(90);
    let res = reschedule(&app, "centro", id, token, &format!("{far}T10:00")).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    // Con el empleado indicado, sí.
    let res = visitor
        .post(
            &url,
            json!({"token": token, "starts_at": format!("{day}T12:00"), "employee_id": s.employee}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["employee_id"], s.employee.as_str());
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn available_days_mark_only_bookable_days(pool: PgPool) {
    use chrono::Datelike;
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    // Cerrado el día de pasado mañana, y reservas hasta 3 días vista.
    let closed = tomorrow() + Duration::days(1);
    let week: Vec<Value> = (1..=7)
        .filter(|d| *d != closed.weekday().number_from_monday())
        .map(|d| json!({"weekday": d, "opens_at": "00:00", "closes_at": "23:59"}))
        .collect();
    owner
        .send(
            Method::PUT,
            &format!("/api/v1/branches/{}/hours", s.branch),
            Some(json!({ "intervals": week })),
            true,
        )
        .await;
    owner.patch("/api/v1/tenant", json!({"max_advance_days": 3})).await;

    let mut visitor = app.client();
    let url = |extra: &str| {
        format!(
            "/api/v1/public/centro/availability/days?service_id={}&from={}{extra}",
            s.service,
            tomorrow()
        )
    };
    let res = visitor.get(&url("&days=7")).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    let expected: Vec<String> =
        [tomorrow(), tomorrow() + Duration::days(2)].iter().map(ToString::to_string).collect();
    assert_eq!(
        res.body["available"],
        json!(expected),
        "sin el día cerrado ni los de fuera de plazo"
    );

    // Con un profesional concreto también; por defecto se miran 14 días.
    let res = visitor.get(&url(&format!("&employee_id={}", s.employee))).await;
    assert_eq!(res.body["available"], json!(expected));

    // Validación y aislamiento: rango fuera de límites o servicio de otro negocio.
    assert_eq!(visitor.get(&url("&days=15")).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(visitor.get(&url("&days=0")).await.status, StatusCode::UNPROCESSABLE_ENTITY);
    let mut other = app.client();
    let o = setup(&mut other, "norte").await;
    let res = visitor
        .get(&format!(
            "/api/v1/public/centro/availability/days?service_id={}&from={}",
            o.service,
            tomorrow()
        ))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        visitor
            .get(&format!(
                "/api/v1/public/no-existe/availability/days?service_id={}&from={}",
                s.service,
                tomorrow()
            ))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}
