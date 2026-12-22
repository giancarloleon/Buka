//! Planes (F6.2): prueba al registrarse, vuelta a Free sin perder datos, límites
//! de Free en el panel y en la página pública, subcomando del operador, permisos
//! y aislamiento entre empresas.

#![allow(clippy::expect_used)]

mod common;

use api::{
    db::begin_tenant_tx,
    modules::billing::cli::{self, Command},
};
use axum::http::{Method, StatusCode};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use common::{Client, TestApp, TestResponse, insert_member, login, register_owner};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const LIMA: chrono_tz::Tz = chrono_tz::America::Lima;

fn day(offset: i64) -> NaiveDate {
    Utc::now().with_timezone(&LIMA).date_naive() + Duration::days(offset)
}

struct Setup {
    tenant: Uuid,
    slug: String,
    branch: String,
    service: String,
}

/// Abierto todos los días de 00:00 a 23:59, un servicio de 30 min y un empleado.
async fn setup(owner: &mut Client<'_>, slug: &str) -> Setup {
    let tenant = register_owner(owner, &format!("{slug}@example.com"), slug).await;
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
    let s = Setup { tenant: tenant.parse().expect("uuid"), slug: slug.into(), branch, service };
    add_employee(owner, &s, "Luis", true).await;
    s
}

fn id_of(res: TestResponse) -> String {
    assert!(res.status.is_success(), "{:?}", res.body);
    res.body["id"].as_str().expect("id").to_string()
}

async fn add_employee(owner: &mut Client<'_>, s: &Setup, name: &str, active: bool) -> TestResponse {
    owner
        .post(
            "/api/v1/employees",
            json!({"branch_id": s.branch, "display_name": name, "is_active": active,
                   "service_ids": [s.service]}),
        )
        .await
}

async fn staff_book(
    owner: &mut Client<'_>,
    s: &Setup,
    date: NaiveDate,
    time: &str,
) -> TestResponse {
    owner
        .post(
            "/api/v1/bookings",
            json!({"service_id": s.service, "starts_at": format!("{date}T{time}"),
                   "customer": {"full_name": "Carlos", "phone": "+51 999 111 222",
                                "email": "carlos@example.com"}}),
        )
        .await
}

async fn public_book(
    client: &mut Client<'_>,
    s: &Setup,
    date: NaiveDate,
    time: &str,
) -> TestResponse {
    client
        .post(
            &format!("/api/v1/public/{}/bookings", s.slug),
            json!({"service_id": s.service, "starts_at": format!("{date}T{time}"),
                   "customer": {"full_name": "Carlos", "phone": "+51 999 111 222"}}),
        )
        .await
}

/// Da por terminada la prueba (o el periodo pagado) de la empresa.
async fn expire(pool: &PgPool, tenant: Uuid) {
    sqlx::query(
        "UPDATE subscriptions SET pro_until = now() - interval '1 second' WHERE tenant_id = $1",
    )
    .bind(tenant)
    .execute(pool)
    .await
    .expect("expirar");
}

async fn billing(client: &mut Client<'_>) -> Value {
    let res = client.get("/api/v1/billing").await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    res.body
}

async fn run_cli(pool: &PgPool, line: &str) -> Result<String, String> {
    let args: Vec<String> = line.split_whitespace().map(String::from).collect();
    let command: Command = cli::parse(&args)?;
    cli::run(pool, command, Utc::now()).await
}

// --- Prueba y vuelta a Free -------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn new_business_starts_a_pro_trial(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    staff_book(&mut owner, &s, day(3), "10:00").await;

    let b = billing(&mut owner).await;
    assert_eq!(b["plan"], "pro");
    assert_eq!(b["status"], "trialing");
    assert_eq!(b["trial_days_left"], 14);
    let until: DateTime<Utc> = b["pro_until"].as_str().expect("fecha").parse().expect("fecha");
    assert!((until - Utc::now() - Duration::days(14)).num_seconds().abs() < 60);
    assert_eq!(b["limits"]["max_active_employees"], Value::Null);
    assert_eq!(b["free_limits"]["max_active_employees"], 1);
    assert_eq!(b["free_limits"]["max_monthly_bookings"], 50);
    assert_eq!(b["pro_limits"]["team_accounts"], true);
    assert_eq!(b["usage"], json!({"active_employees": 1, "bookings_this_month": 1}));
    assert_eq!(b["pro_price"], json!({"amount_cents": 4900, "currency": "PEN"}));
    assert_eq!(b["payment_instructions"], Value::Null);

    // Durante la prueba no hay límites de Free.
    assert_eq!(add_employee(&mut owner, &s, "Marta", true).await.status, StatusCode::CREATED);

    let kinds: Vec<String> =
        sqlx::query_scalar("SELECT kind FROM subscription_events WHERE tenant_id = $1")
            .bind(s.tenant)
            .fetch_all(&app.pool)
            .await
            .expect("eventos");
    assert_eq!(kinds, ["trial_started"]);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn expired_trial_falls_back_to_free_without_losing_data(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let marta = id_of(add_employee(&mut owner, &s, "Marta", true).await);
    expire(&app.pool, s.tenant).await;

    let b = billing(&mut owner).await;
    assert_eq!((b["plan"].as_str(), b["status"].as_str()), (Some("free"), Some("expired")));
    assert_eq!(b["trial_days_left"], Value::Null);
    assert_eq!(b["usage"]["active_employees"], 2, "nada se desactiva solo");
    assert_eq!(owner.get("/api/v1/employees").await.body.as_array().map(Vec::len), Some(2));

    // Más empleados activos: no. Inactivos: sí.
    let res = add_employee(&mut owner, &s, "Pedro", true).await;
    assert_eq!(res.status, StatusCode::PAYMENT_REQUIRED, "{:?}", res.body);
    assert_eq!(res.error_code(), "plan_limit");
    assert!(res.body["error"]["message"].as_str().expect("msg").contains("Plan y facturación"));
    let pedro = id_of(add_employee(&mut owner, &s, "Pedro", false).await);

    // Con un solo activo ya no se puede reactivar a otro…
    let off = owner.patch(&format!("/api/v1/employees/{marta}"), json!({"is_active": false})).await;
    assert_eq!(off.status, StatusCode::OK);
    let on = owner.patch(&format!("/api/v1/employees/{pedro}"), json!({"is_active": true})).await;
    assert_eq!(on.status, StatusCode::PAYMENT_REQUIRED);
    // …pero sí editar al que ya está activo o a un inactivo sin activarlo.
    let edit = owner
        .patch(&format!("/api/v1/employees/{pedro}"), json!({"display_name": "Pedro R."}))
        .await;
    assert_eq!(edit.status, StatusCode::OK);
    let luis = owner
        .get("/api/v1/employees")
        .await
        .body
        .as_array()
        .expect("lista")
        .iter()
        .find(|e| e["display_name"] == "Luis")
        .expect("Luis")["id"]
        .as_str()
        .expect("id")
        .to_string();
    let same = owner.patch(&format!("/api/v1/employees/{luis}"), json!({"is_active": true})).await;
    assert_eq!(same.status, StatusCode::OK, "ya estaba activo");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn free_plan_caps_monthly_bookings_in_panel_and_public_page(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    expire(&app.pool, s.tenant).await;

    // 1 por la API + 49 canceladas copiadas en BD = 50 este mes.
    let first = id_of(staff_book(&mut owner, &s, day(7), "10:00").await);
    sqlx::query(
        "INSERT INTO bookings (tenant_id, branch_id, employee_id, service_id, customer_id,
                               starts_at, ends_at, occupied_until, status, price_cents, currency)
         SELECT tenant_id, branch_id, employee_id, service_id, customer_id,
                starts_at, ends_at, occupied_until, 'cancelled', price_cents, currency
         FROM bookings, generate_series(1, 49) WHERE id = $1",
    )
    .bind(first.parse::<Uuid>().expect("uuid"))
    .execute(&app.pool)
    .await
    .expect("copiar reservas");
    assert_eq!(billing(&mut owner).await["usage"]["bookings_this_month"], 50);

    let res = staff_book(&mut owner, &s, day(7), "11:00").await;
    assert_eq!(res.status, StatusCode::PAYMENT_REQUIRED, "{:?}", res.body);
    assert!(res.body["error"]["message"].as_str().expect("msg").contains("50 reservas"));

    // La página pública no cuenta nada del plan del negocio.
    let mut guest = app.client();
    let res = public_book(&mut guest, &s, day(7), "12:00").await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{:?}", res.body);
    let message = res.body["error"]["message"].as_str().expect("msg");
    assert!(message.contains("no admite más reservas online"), "{message}");
    assert!(!message.to_lowercase().contains("plan"), "{message}");

    // Las del mes anterior (hora de Lima) no cuentan: el límite es por mes natural.
    sqlx::query(
        "UPDATE bookings SET created_at =
             date_trunc('month', now() AT TIME ZONE 'America/Lima') AT TIME ZONE 'America/Lima'
             - interval '1 minute'
         WHERE id IN (SELECT id FROM bookings WHERE status = 'cancelled' LIMIT 2)",
    )
    .execute(&app.pool)
    .await
    .expect("mes anterior");
    assert_eq!(staff_book(&mut owner, &s, day(7), "11:00").await.status, StatusCode::CREATED);
    assert_eq!(public_book(&mut guest, &s, day(7), "12:00").await.status, StatusCode::CREATED);
    assert_eq!(
        staff_book(&mut owner, &s, day(7), "13:00").await.status,
        StatusCode::PAYMENT_REQUIRED
    );

    // Lo que ya existe se sigue gestionando con normalidad.
    let res = owner
        .post(&format!("/api/v1/bookings/{first}/status"), json!({"status": "cancelled"}))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn free_plan_has_no_team_accounts(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;

    // Invitación enviada durante la prueba…
    let res = owner
        .post("/api/v1/team/invitations", json!({"email": "marta@example.com", "role": "admin"}))
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    let email = app.wait_for_email_to("marta@example.com").await;
    let token = email
        .text
        .split("token=")
        .nth(1)
        .and_then(|r| r.split_whitespace().next())
        .expect("token")
        .to_string();

    expire(&app.pool, s.tenant).await;
    let res = owner
        .post("/api/v1/team/invitations", json!({"email": "pedro@example.com", "role": "employee"}))
        .await;
    assert_eq!(res.status, StatusCode::PAYMENT_REQUIRED, "{:?}", res.body);
    assert_eq!(res.error_code(), "plan_limit");

    // …y aceptada cuando ya es Free: no entra.
    let mut marta = app.client();
    let res = marta
        .post(
            "/api/v1/invitations/accept",
            json!({"token": token, "full_name": "Marta", "password": "una-clave-segura"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT, "{:?}", res.body);
    let members: i64 = sqlx::query_scalar("SELECT count(*) FROM memberships WHERE tenant_id = $1")
        .bind(s.tenant)
        .fetch_one(&app.pool)
        .await
        .expect("miembros");
    assert_eq!(members, 1);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn reminders_are_a_pro_feature(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    // Fuera de las 24 h por defecto; al ampliar a 72 h, el recordatorio tocaría ya.
    staff_book(&mut owner, &s, day(2), "10:00").await;
    expire(&app.pool, s.tenant).await;
    owner.patch("/api/v1/tenant", json!({"reminder_hours_before": 72})).await;

    let report = app.deliver().await;
    // La confirmación de la reserva y el aviso de que la prueba terminó; ningún recordatorio.
    assert_eq!((report.reminders, report.sent, report.plan_notices), (0, 2, 1));
    assert_eq!(app.deliver().await.reminders, 0);

    // Al volver a Pro, el recordatorio pendiente sale.
    run_cli(&app.pool, "activate --tenant centro --months 1").await.expect("activar");
    assert_eq!(app.deliver().await.reminders, 1);
}

// --- Operador ---------------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn operator_activates_and_downgrades_from_the_cli(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let trial_end: DateTime<Utc> =
        billing(&mut owner).await["pro_until"].as_str().expect("fecha").parse().expect("fecha");

    let out = run_cli(&app.pool, "status --tenant CENTRO").await.expect("status");
    assert!(out.contains("Empresa: Barbería Centro (centro)"), "{out}");
    assert!(out.contains("Pro (prueba, quedan 14 días)"), "{out}");
    assert!(out.contains("Empleados activos: 1 · Reservas este mes: 0"), "{out}");

    // Pagar durante la prueba no hace perder los días que quedan.
    let out = run_cli(&app.pool, "activate --tenant centro --months 2 --note Yape")
        .await
        .expect("activar");
    assert!(out.starts_with("Cambio aplicado."), "{out}");
    assert!(out.contains("Pro pagado hasta"), "{out}");
    assert!(out.contains("activated"), "{out}");
    let b = billing(&mut owner).await;
    assert_eq!((b["plan"].as_str(), b["status"].as_str()), (Some("pro"), Some("active")));
    let until: DateTime<Utc> = b["pro_until"].as_str().expect("fecha").parse().expect("fecha");
    assert_eq!(until, trial_end.checked_add_months(chrono::Months::new(2)).expect("fecha"));

    let out = run_cli(&app.pool, "downgrade --tenant centro").await.expect("bajar");
    assert!(out.contains("Plan: Free"), "{out}");
    let b = billing(&mut owner).await;
    assert_eq!((b["plan"].as_str(), b["status"].as_str()), (Some("free"), Some("free")));
    assert_eq!(b["pro_until"], Value::Null);

    let events: Vec<(String, String, Option<String>)> = sqlx::query_as(
        "SELECT kind, source, note FROM subscription_events WHERE tenant_id = $1 ORDER BY created_at, id",
    )
    .bind(s.tenant)
    .fetch_all(&app.pool)
    .await
    .expect("eventos");
    assert_eq!(
        events,
        [
            ("trial_started".into(), "signup".into(), None),
            ("activated".into(), "cli".into(), Some("Yape".into())),
            ("downgraded".into(), "cli".into(), None),
        ]
    );

    let err = run_cli(&app.pool, "status --tenant otro").await.expect_err("no existe");
    assert!(err.contains("«otro»"), "{err}");
}

// --- Permisos y aislamiento ----------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn billing_is_for_owners_and_admins(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let tenant = register_owner(&mut owner, "owner@example.com", "centro").await;
    insert_member(&pool, &tenant, "admin@example.com", "admin").await;
    insert_member(&pool, &tenant, "staff@example.com", "employee").await;

    let mut admin = app.client();
    login(&mut admin, "admin@example.com", "una-clave-segura").await;
    assert_eq!(admin.get("/api/v1/billing").await.status, StatusCode::OK);

    let mut staff = app.client();
    login(&mut staff, "staff@example.com", "una-clave-segura").await;
    let res = staff.get("/api/v1/billing").await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);

    assert_eq!(app.client().get("/api/v1/billing").await.status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn plans_are_isolated_per_business(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut a = app.client();
    let sa = setup(&mut a, "centro").await;
    let mut b = app.client();
    let sb = setup(&mut b, "norte").await;
    expire(&pool, sb.tenant).await;

    // Cada empresa ve y sufre solo su plan.
    assert_eq!(billing(&mut a).await["plan"], "pro");
    assert_eq!(billing(&mut b).await["plan"], "free");
    assert_eq!(add_employee(&mut a, &sa, "Marta", true).await.status, StatusCode::CREATED);
    assert_eq!(add_employee(&mut b, &sb, "Marta", true).await.status, StatusCode::PAYMENT_REQUIRED);
    assert_eq!(billing(&mut b).await["usage"]["active_employees"], 1);

    // RLS: el rol de las peticiones no ve el plan de otra empresa ni puede cambiar el suyo.
    let mut tx = begin_tenant_tx(&pool, sa.tenant).await.expect("tx");
    let visible: Vec<Uuid> = sqlx::query_scalar("SELECT tenant_id FROM subscriptions")
        .fetch_all(&mut *tx)
        .await
        .expect("leer");
    assert_eq!(visible, [sa.tenant]);
    let update = sqlx::query("UPDATE subscriptions SET pro_until = NULL WHERE tenant_id = $1")
        .bind(sa.tenant)
        .execute(&mut *tx)
        .await;
    assert!(update.is_err(), "sin permiso de UPDATE");
}

// --- Avisos del fin del plan ----------------------------------------------------------

/// Mueve el fin del periodo Pro a `now() + <offset>` (p. ej. '2 days', '-1 hour').
async fn set_until(pool: &PgPool, tenant: Uuid, offset: &str) {
    sqlx::query("UPDATE subscriptions SET pro_until = now() + $2::interval WHERE tenant_id = $1")
        .bind(tenant)
        .bind(offset)
        .execute(pool)
        .await
        .expect("fin del periodo");
}

fn recipients(emails: &[api::mail::Email]) -> Vec<String> {
    let mut to: Vec<String> = emails.iter().map(|e| e.to.clone()).collect();
    to.sort();
    to
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn managers_are_told_once_before_the_trial_ends(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let tenant = s.tenant.to_string();
    insert_member(&pool, &tenant, "admin@example.com", "admin").await;
    insert_member(&pool, &tenant, "staff@example.com", "employee").await;

    // Con 14 días por delante, nada.
    assert_eq!(app.deliver().await.plan_notices, 0);

    set_until(&pool, s.tenant, "2 days 1 hour").await;
    let emails = app.deliver_emails().await;
    assert_eq!(recipients(&emails), ["admin@example.com", "centro@example.com"], "no a empleados");
    assert_eq!(emails[0].subject, "Barbería Centro: tu prueba de Pro termina en 3 días");
    assert!(emails[0].text.contains("http://app.test/app/billing"));
    assert!(emails[0].text.contains("S/ 49,00 al mes"));
    assert_eq!(app.deliver().await.plan_notices, 0, "una vez por periodo");

    // Pagado y renovado: el aviso vuelve a tocar al final del periodo nuevo.
    run_cli(&pool, "activate --tenant centro --months 1").await.expect("activar");
    assert_eq!(app.deliver().await.plan_notices, 0);
    set_until(&pool, s.tenant, "1 day").await;
    let emails = app.deliver_emails().await;
    assert_eq!(emails.len(), 2);
    assert!(emails[0].subject.ends_with("tu plan Pro vence mañana"), "{}", emails[0].subject);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn managers_are_told_when_the_period_ends(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;

    set_until(&pool, s.tenant, "-1 hour").await;
    let emails = app.deliver_emails().await;
    assert_eq!(recipients(&emails), ["centro@example.com"]);
    assert_eq!(emails[0].subject, "Barbería Centro ha pasado al plan Free");
    assert!(emails[0].text.contains("Tus datos siguen intactos"));
    assert_eq!(app.deliver().await.plan_notices, 0);

    // De un periodo que terminó hace mucho no se avisa (p. ej. al desplegar).
    let mut other = app.client();
    let o = setup(&mut other, "norte").await;
    set_until(&pool, o.tenant, "-10 days").await;
    assert_eq!(app.deliver().await.plan_notices, 0);
    // Pro sin fin (empresas anteriores a los planes) o Free: nunca.
    sqlx::query("UPDATE subscriptions SET pro_until = NULL, trial = false WHERE tenant_id = $1")
        .bind(o.tenant)
        .execute(&pool)
        .await
        .expect("sin fin");
    assert_eq!(app.deliver().await.plan_notices, 0);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn a_queued_notice_is_dropped_if_the_plan_was_renewed(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    set_until(&pool, s.tenant, "1 day").await;

    // Se encola, pero antes de enviarlo el operador renueva Pro.
    assert_eq!(api::modules::billing::notices::enqueue_due(&pool).await.expect("encolar"), 1);
    run_cli(&pool, "activate --tenant centro --months 1").await.expect("activar");
    let report = app.deliver().await;
    assert_eq!((report.sent, report.skipped), (0, 1), "{report:?}");
    assert_eq!(app.sent_emails(), 0);
}
