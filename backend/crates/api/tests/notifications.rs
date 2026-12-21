//! Notificaciones: cola de correos, avisos al cliente y al equipo, recordatorios,
//! reintentos, ajustes y aislamiento entre empresas.

#![allow(clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, NaiveDate, Utc};
use common::{Client, TestApp, TestResponse, insert_member, login, register_owner};
use serde_json::{Value, json};
use sqlx::PgPool;

use api::{
    db,
    mail::{Mailer, MemoryOutbox},
};

const LIMA: chrono_tz::Tz = chrono_tz::America::Lima;

fn day(offset: i64) -> NaiveDate {
    Utc::now().with_timezone(&LIMA).date_naive() + Duration::days(offset)
}

struct Setup {
    tenant_id: String,
    slug: String,
    service: String,
    employee: String,
}

/// Abierto todos los días 00:00–23:59, servicio de 30 min y un empleado.
async fn setup(owner: &mut Client<'_>, slug: &str) -> Setup {
    let tenant_id = register_owner(owner, &format!("{slug}@example.com"), slug).await;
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
    let service = id_of(
        owner
            .post(
                "/api/v1/services",
                json!({"name": "Corte", "price_cents": 2500, "duration_minutes": 30}),
            )
            .await,
    );
    let employee = id_of(
        owner
            .post(
                "/api/v1/employees",
                json!({"branch_id": branch, "display_name": "Luis", "service_ids": [service]}),
            )
            .await,
    );
    Setup { tenant_id, slug: slug.into(), service, employee }
}

fn id_of(res: TestResponse) -> String {
    assert!(res.status.is_success(), "{:?}", res.body);
    res.body["id"].as_str().expect("id").to_string()
}

/// Reserva del panel a la hora local indicada, con un cliente nuevo.
async fn staff_book(
    owner: &mut Client<'_>,
    s: &Setup,
    date: NaiveDate,
    time: &str,
    email: Option<&str>,
) -> String {
    let mut customer = json!({"full_name": "Carlos", "phone": "+51 999 111"});
    if let Some(e) = email {
        customer["email"] = json!(e);
    }
    id_of(
        owner
            .post(
                "/api/v1/bookings",
                json!({"service_id": s.service, "customer": customer, "starts_at": format!("{date}T{time}")}),
            )
            .await,
    )
}

async fn public_book(app: &TestApp, s: &Setup, date: NaiveDate, time: &str) -> Value {
    let res = app
        .client()
        .post(
            &format!("/api/v1/public/{}/bookings", s.slug),
            json!({
                "service_id": s.service,
                "starts_at": format!("{date}T{time}"),
                "customer": {"full_name": "Carlos", "phone": "+51 999 111", "email": "c@example.com"}
            }),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    res.body
}

fn recipients(emails: &[api::mail::Email]) -> Vec<String> {
    let mut to: Vec<String> = emails.iter().map(|e| e.to.clone()).collect();
    to.sort();
    to
}

/// Da de alta a un empleado con cuenta y lo vincula a la ficha del setup.
async fn link_employee_account(app: &TestApp, s: &Setup, email: &str) {
    insert_member(&app.pool, &s.tenant_id, email, "employee").await;
    sqlx::query(
        "UPDATE employees SET user_id = (SELECT id FROM users WHERE email = $1) WHERE id = $2::uuid",
    )
    .bind(email)
    .bind(&s.employee)
    .execute(&app.pool)
    .await
    .expect("vincular");
}

async fn statuses(pool: &PgPool) -> Vec<(String, String)> {
    sqlx::query_as("SELECT kind, status FROM notifications ORDER BY created_at, id")
        .fetch_all(pool)
        .await
        .expect("notifications")
}

// --- Cliente y equipo ------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn public_booking_notifies_customer_and_team(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    insert_member(&app.pool, &s.tenant_id, "admin@example.com", "admin").await;
    link_employee_account(&app, &s, "luis@example.com").await;
    // Otro empleado sin relación con la cita: no recibe nada.
    insert_member(&app.pool, &s.tenant_id, "otro@example.com", "employee").await;

    public_book(&app, &s, day(5), "10:00").await;
    assert_eq!(app.sent_emails(), 0, "nada se envía hasta que corre el proceso");
    let emails = app.deliver_emails().await;
    assert_eq!(
        recipients(&emails),
        ["admin@example.com", "c@example.com", "centro@example.com", "luis@example.com"]
    );
    let alert = emails.iter().find(|e| e.to == "centro@example.com").expect("aviso");
    assert!(alert.subject.starts_with("Nueva reserva: Carlos"), "{}", alert.subject);
    assert!(alert.text.contains("http://app.test/app/agenda"));

    // Lo enviado no se repite.
    assert!(app.deliver_emails().await.is_empty());
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn team_alerts_can_be_disabled(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let res = owner.patch("/api/v1/tenant", json!({"notify_team": false})).await;
    assert_eq!(res.body["notify_team"], false);

    public_book(&app, &s, day(5), "10:00").await;
    assert_eq!(recipients(&app.deliver_emails().await), ["c@example.com"]);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn staff_changes_notify_the_customer_only(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    owner.patch("/api/v1/tenant", json!({"require_booking_approval": true})).await;

    // Sin email: no hay a quién avisar.
    staff_book(&mut owner, &s, day(5), "09:00", None).await;
    assert!(app.deliver_emails().await.is_empty());

    let id = staff_book(&mut owner, &s, day(5), "10:00", Some("c@example.com")).await;
    let created = app.deliver_emails().await;
    assert_eq!(recipients(&created), ["c@example.com"], "el equipo no recibe sus propias reservas");
    assert!(created[0].text.contains("pendiente"));
    assert!(created[0].text.contains("http://app.test/b/centro/reserva/"));

    owner.post(&format!("/api/v1/bookings/{id}/status"), json!({"status": "confirmed"})).await;
    let confirmed = app.deliver_emails().await;
    assert!(confirmed[0].subject.starts_with("Reserva confirmada"), "{}", confirmed[0].subject);

    let res = owner
        .post(
            &format!("/api/v1/bookings/{id}/reschedule"),
            json!({"starts_at": format!("{}T11:00", day(6))}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    let moved = app.deliver_emails().await;
    assert!(moved[0].subject.contains("ha cambiado") && moved[0].text.contains("11:00"));

    owner
        .post(
            &format!("/api/v1/bookings/{id}/status"),
            json!({"status": "cancelled", "reason": "Cerramos por obras"}),
        )
        .await;
    let cancelled = app.deliver_emails().await;
    assert!(cancelled[0].subject.starts_with("Reserva cancelada"));
    assert!(!cancelled[0].text.contains("http"), "una reserva cancelada no lleva enlace");
    assert!(!cancelled[0].text.contains("obras"), "el motivo interno no se envía al cliente");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn customer_cancellation_alerts_the_team(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let booking = public_book(&app, &s, day(5), "10:00").await;
    app.deliver().await;

    let res = app
        .client()
        .post(
            &format!(
                "/api/v1/public/centro/bookings/{}/cancel",
                booking["id"].as_str().expect("id")
            ),
            json!({"token": booking["manage_token"]}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    let emails = app.deliver_emails().await;
    assert_eq!(recipients(&emails), ["centro@example.com"]);
    assert!(emails[0].subject.starts_with("Cancelación: Carlos"));
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn former_members_are_not_notified(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    insert_member(&app.pool, &s.tenant_id, "admin@example.com", "admin").await;
    public_book(&app, &s, day(5), "10:00").await;

    // Retirado después de encolar el aviso, antes de enviarlo.
    sqlx::query("DELETE FROM memberships WHERE user_id = (SELECT id FROM users WHERE email = 'admin@example.com')")
        .execute(&app.pool)
        .await
        .expect("retirar");
    assert_eq!(recipients(&app.deliver_emails().await), ["c@example.com", "centro@example.com"]);
    let skipped: i64 =
        sqlx::query_scalar("SELECT count(*) FROM notifications WHERE status = 'skipped'")
            .fetch_one(&app.pool)
            .await
            .expect("conteo");
    assert_eq!(skipped, 1);
}

// --- Recordatorios ---------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn reminders_are_sent_once_and_follow_reschedules(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    // Dentro de 2 días: fuera de las 24 h por defecto.
    let id = staff_book(&mut owner, &s, day(2), "10:00", Some("c@example.com")).await;
    app.deliver().await;
    assert_eq!(app.deliver().await.reminders, 0);

    // Con 72 h, ya toca.
    owner.patch("/api/v1/tenant", json!({"reminder_hours_before": 72})).await;
    let emails = app.deliver_emails().await;
    assert_eq!(emails.len(), 1);
    assert!(emails[0].subject.starts_with("Recordatorio"), "{}", emails[0].subject);
    assert!(emails[0].text.contains("http://app.test/b/centro/reserva/"));
    assert_eq!(app.deliver().await.reminders, 0, "no se repite");

    // Reprogramada fuera de la ventana y después dentro: vuelve a tocar recordatorio.
    owner.patch("/api/v1/tenant", json!({"reminder_hours_before": 24})).await;
    owner
        .post(
            &format!("/api/v1/bookings/{id}/reschedule"),
            json!({"starts_at": format!("{}T11:00", day(2))}),
        )
        .await;
    app.deliver().await; // aviso de cambio de hora
    owner.patch("/api/v1/tenant", json!({"reminder_hours_before": 72})).await;
    let again = app.deliver_emails().await;
    assert_eq!(again.len(), 1);
    assert!(again[0].text.contains("11:00"));
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn no_reminder_for_last_minute_cancelled_or_disabled(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    owner.patch("/api/v1/tenant", json!({"reminder_hours_before": 72})).await;

    // Reservada ya dentro de la ventana: basta con la confirmación.
    staff_book(&mut owner, &s, day(1), "10:00", Some("a@example.com")).await;
    let emails = app.deliver_emails().await;
    assert_eq!(emails.len(), 1);
    assert!(!emails[0].subject.starts_with("Recordatorio"));

    // Cancelada antes de que toque.
    owner.patch("/api/v1/tenant", json!({"reminder_hours_before": 1})).await;
    let cancelled = staff_book(&mut owner, &s, day(2), "10:00", Some("b@example.com")).await;
    owner
        .post(&format!("/api/v1/bookings/{cancelled}/status"), json!({"status": "cancelled"}))
        .await;
    // Desactivados.
    staff_book(&mut owner, &s, day(2), "12:00", Some("d@example.com")).await;
    owner
        .patch("/api/v1/tenant", json!({"reminders_enabled": false, "reminder_hours_before": 72}))
        .await;
    let report = app.deliver().await;
    assert_eq!((report.reminders, report.sent), (0, 3), "dos confirmaciones y una cancelación");
    assert_eq!(app.deliver().await.reminders, 0);
}

// --- Reintentos --------------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn failed_sends_are_retried_then_given_up(pool: PgPool) {
    let app = TestApp::with_mailer(pool, Mailer::Unavailable, MemoryOutbox::default());
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    owner.patch("/api/v1/tenant", json!({"notify_team": false})).await;
    staff_book(&mut owner, &s, day(5), "10:00", Some("c@example.com")).await;

    assert_eq!(app.deliver().await.failed, 1);
    let (status, attempts, waits): (String, i32, bool) =
        sqlx::query_as("SELECT status, attempts, next_attempt_at > now() FROM notifications")
            .fetch_one(&app.pool)
            .await
            .expect("fila");
    assert_eq!(
        (status.as_str(), attempts, waits),
        ("pending", 1, true),
        "se reintentará más tarde"
    );
    assert_eq!(app.deliver().await.failed, 0, "no antes de tiempo");

    // Último intento: queda como fallida y no se vuelve a intentar.
    sqlx::query("UPDATE notifications SET attempts = 4, next_attempt_at = now()")
        .execute(&app.pool)
        .await
        .expect("forzar");
    assert_eq!(app.deliver().await.failed, 1);
    assert_eq!(statuses(&app.pool).await, [("booking_created".into(), "failed".into())]);
    let error: Option<String> = sqlx::query_scalar("SELECT last_error FROM notifications")
        .fetch_one(&app.pool)
        .await
        .expect("fila");
    assert_eq!(error.as_deref(), Some("servidor de correo no disponible"));
}

// --- Ajustes, permisos y aislamiento ----------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn notification_settings_are_validated_and_owner_or_admin_only(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;

    let tenant = owner.get("/api/v1/tenant").await.body;
    assert_eq!(tenant["reminders_enabled"], true);
    assert_eq!(tenant["reminder_hours_before"], 24);
    assert_eq!(tenant["notify_team"], true);

    for hours in [0, 73] {
        let res = owner.patch("/api/v1/tenant", json!({"reminder_hours_before": hours})).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(res.error_fields(), ["reminder_hours_before"]);
    }

    insert_member(&app.pool, &s.tenant_id, "emp@example.com", "employee").await;
    let mut employee = app.client();
    login(&mut employee, "emp@example.com", "una-clave-segura").await;
    let res = employee.patch("/api/v1/tenant", json!({"reminders_enabled": false})).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    insert_member(&app.pool, &s.tenant_id, "admin@example.com", "admin").await;
    let mut admin = app.client();
    login(&mut admin, "admin@example.com", "una-clave-segura").await;
    let res = admin.patch("/api/v1/tenant", json!({"reminder_hours_before": 48})).await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["reminder_hours_before"], 48);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn notifications_and_links_are_isolated_per_business(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut a = app.client();
    let sa = setup(&mut a, "centro").await;
    let mut b = app.client();
    let sb = setup(&mut b, "otro").await;
    b.patch("/api/v1/tenant", json!({"notify_team": false})).await;

    public_book(&app, &sa, day(5), "10:00").await;
    let other = public_book(&app, &sb, day(5), "10:00").await;

    // Ajustes de una empresa no afectan a la otra.
    assert_eq!(a.get("/api/v1/tenant").await.body["notify_team"], true);

    // Con RLS, cada empresa solo ve sus filas de la cola y de enlaces.
    let tenant_a: uuid::Uuid = sa.tenant_id.parse().expect("uuid");
    let mut tx = db::begin_tenant_tx(&app.pool, tenant_a).await.expect("tx");
    let (notifications, links): (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM notifications), (SELECT count(*) FROM booking_links)",
    )
    .fetch_one(&mut *tx)
    .await
    .expect("conteo");
    tx.rollback().await.expect("rollback");
    assert_eq!((notifications, links), (2, 1), "cliente + propietario de A; su enlace");

    // El token de una reserva de B no abre nada en A.
    let token = other["manage_token"].as_str().expect("token");
    let res = a
        .get(&format!(
            "/api/v1/public/centro/bookings/{}?token={token}",
            other["id"].as_str().expect("id")
        ))
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    // Los correos de B solo hablan de B.
    let emails = app.deliver_emails().await;
    let to_b: Vec<_> = emails.iter().filter(|e| e.text.contains("/b/otro/")).collect();
    assert_eq!(to_b.len(), 1);
    assert!(!to_b[0].text.contains("/b/centro/"));
}
