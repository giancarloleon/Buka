//! Reservas: creación, conflictos, concurrencia, reprogramación, estados,
//! clientes, permisos y aislamiento entre empresas.

#![allow(clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use common::{Client, TestApp, TestResponse, insert_member, login, register_owner};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

fn next_week() -> NaiveDate {
    Utc::now().with_timezone(&chrono_tz::America::Lima).date_naive() + Duration::days(7)
}

struct Setup {
    branch: String,
    service: String,
    employee: String,
    date: NaiveDate,
}

/// Abierto todos los días 9:00–12:00. Servicio de 30 min + 10 de limpieza, a 25,00.
async fn setup(client: &mut Client<'_>, slug: &str) -> Setup {
    register_owner(client, &format!("{slug}@example.com"), slug).await;
    let branch =
        client.get("/api/v1/branches").await.body[0]["id"].as_str().expect("id").to_string();
    let week: Vec<Value> =
        (1..=7).map(|d| json!({"weekday": d, "opens_at": "09:00", "closes_at": "12:00"})).collect();
    put(client, &format!("/api/v1/branches/{branch}/hours"), json!({ "intervals": week })).await;
    let service = id_of(
        client
            .post(
                "/api/v1/services",
                json!({"name": "Corte", "price_cents": 2500, "duration_minutes": 30, "buffer_minutes": 10}),
            )
            .await,
    );
    let employee = add_employee(client, &branch, "Luis", &service).await;
    Setup { branch, service, employee, date: next_week() }
}

async fn add_employee(client: &mut Client<'_>, branch: &str, name: &str, service: &str) -> String {
    id_of(
        client
            .post(
                "/api/v1/employees",
                json!({"branch_id": branch, "display_name": name, "service_ids": [service]}),
            )
            .await,
    )
}

fn id_of(res: TestResponse) -> String {
    assert!(res.status.is_success(), "{:?}", res.body);
    res.body["id"].as_str().expect("id").to_string()
}

async fn put(client: &mut Client<'_>, uri: &str, body: Value) -> TestResponse {
    client.send(Method::PUT, uri, Some(body), true).await
}

fn new_customer(name: &str) -> Value {
    json!({"full_name": name, "phone": "+51 999 111 222"})
}

async fn book(
    client: &mut Client<'_>,
    s: &Setup,
    time: &str,
    employee: Option<&str>,
) -> TestResponse {
    let mut body = json!({
        "service_id": s.service,
        "customer": new_customer("Carlos"),
        "starts_at": format!("{}T{time}", s.date),
    });
    if let Some(e) = employee {
        body["employee_id"] = json!(e);
    }
    client.post("/api/v1/bookings", body).await
}

async fn status(client: &mut Client<'_>, id: &str, to: &str) -> TestResponse {
    client.post(&format!("/api/v1/bookings/{id}/status"), json!({"status": to})).await
}

async fn slot_times(client: &mut Client<'_>, s: &Setup) -> Vec<String> {
    let res =
        client.get(&format!("/api/v1/availability?service_id={}&date={}", s.service, s.date)).await;
    res.body["slots"]
        .as_array()
        .expect("slots")
        .iter()
        .map(|x| {
            let t: DateTime<Utc> = x["starts_at"].as_str().expect("t").parse().expect("fecha");
            t.with_timezone(&chrono_tz::America::Lima).format("%H:%M").to_string()
        })
        .collect()
}

// --- Crear ------------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn create_booking_with_new_customer(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;

    let res = book(&mut owner, &s, "09:30", None).await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    let b = &res.body;
    assert_eq!(b["status"], "confirmed");
    assert_eq!(b["employee_id"], s.employee.as_str(), "asignado al único empleado libre");
    assert_eq!(b["customer_name"], "Carlos");
    assert_eq!(b["service_name"], "Corte");
    assert_eq!(b["price_cents"], 2500);
    assert_eq!(b["currency"], "PEN");
    assert_eq!(b["timezone"], "America/Lima");
    // 09:30 Lima = 14:30 UTC; fin del servicio 15:00 UTC.
    assert!(b["starts_at"].as_str().expect("start").starts_with(&format!("{}T14:30:00", s.date)));
    assert!(b["ends_at"].as_str().expect("end").starts_with(&format!("{}T15:00:00", s.date)));

    // Cambiar el precio del servicio no altera la reserva hecha.
    owner.patch(&format!("/api/v1/services/{}", s.service), json!({"price_cents": 9999})).await;
    let id = b["id"].as_str().expect("id");
    assert_eq!(owner.get(&format!("/api/v1/bookings/{id}")).await.body["price_cents"], 2500);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn availability_discounts_bookings_and_their_buffer(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    owner.patch("/api/v1/tenant", json!({"slot_interval_minutes": 30})).await;
    assert_eq!(
        slot_times(&mut owner, &s).await,
        ["09:00", "09:30", "10:00", "10:30", "11:00", "11:30"]
    );

    book(&mut owner, &s, "10:00", None).await; // ocupa 10:00–10:40 (con limpieza)
    // 09:30 + 30 + 10 = 10:10 → pisa; 10:30 empieza antes de que acabe la limpieza.
    assert_eq!(slot_times(&mut owner, &s).await, ["09:00", "11:00", "11:30"]);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn overlapping_and_invalid_times_are_rejected(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;

    assert_eq!(book(&mut owner, &s, "10:00", Some(&s.employee)).await.status, StatusCode::CREATED);

    let res = book(&mut owner, &s, "10:15", Some(&s.employee)).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.error_fields(), vec!["starts_at"]);
    // Dentro de la limpieza (10:30–10:40) tampoco.
    assert_eq!(book(&mut owner, &s, "10:35", Some(&s.employee)).await.status, StatusCode::CONFLICT);
    // Justo al acabar la limpieza, sí; y fuera de la rejilla también (el personal puede).
    assert_eq!(book(&mut owner, &s, "10:40", Some(&s.employee)).await.status, StatusCode::CREATED);

    // Fuera de horario o sin tiempo antes del cierre.
    let res = book(&mut owner, &s, "08:00", Some(&s.employee)).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), vec!["starts_at"]);
    assert_eq!(
        book(&mut owner, &s, "11:45", Some(&s.employee)).await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // Dentro de un bloqueo.
    owner
        .post(
            "/api/v1/time-blocks",
            json!({"employee_id": s.employee, "starts_at": format!("{}T11:00", s.date), "ends_at": format!("{}T11:30", s.date)}),
        )
        .await;
    assert_eq!(book(&mut owner, &s, "11:00", Some(&s.employee)).await.status, StatusCode::CONFLICT);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn any_employee_assigns_the_first_free_one(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let marta = add_employee(&mut owner, &s.branch, "Marta", &s.service).await;

    let first = book(&mut owner, &s, "09:00", None).await;
    let second = book(&mut owner, &s, "09:00", None).await;
    assert_eq!(first.status, StatusCode::CREATED);
    assert_eq!(second.status, StatusCode::CREATED);
    let assigned = [first.body["employee_id"].clone(), second.body["employee_id"].clone()];
    assert!(assigned.contains(&json!(s.employee)) && assigned.contains(&json!(marta)));

    assert_eq!(
        book(&mut owner, &s, "09:00", None).await.status,
        StatusCode::CONFLICT,
        "ya no queda nadie"
    );
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn approval_setting_creates_pending_bookings(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    owner.patch("/api/v1/tenant", json!({"require_booking_approval": true})).await;

    let res = book(&mut owner, &s, "09:00", None).await;
    assert_eq!(res.body["status"], "pending");
    // Una pendiente también ocupa el hueco.
    assert_eq!(book(&mut owner, &s, "09:00", None).await.status, StatusCode::CONFLICT);

    let id = res.body["id"].as_str().expect("id");
    assert_eq!(status(&mut owner, id, "confirmed").await.body["status"], "confirmed");
}

// --- Concurrencia -----------------------------------------------------------

/// Diez peticiones simultáneas por el mismo hueco: solo una puede ganar. La
/// validación de la aplicación no basta (todas ven el hueco libre a la vez);
/// lo garantiza la restricción EXCLUDE de PostgreSQL.
#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn concurrent_requests_for_the_same_slot_produce_one_booking(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    owner.get("/api/v1/auth/csrf").await;

    let mut clients: Vec<Client<'_>> = (0..10)
        .map(|_| {
            let mut c = app.client();
            c.cookies = owner.cookies.clone();
            c
        })
        .collect();
    let body = json!({
        "service_id": s.service,
        "employee_id": s.employee,
        "customer": new_customer("Carrera"),
        "starts_at": format!("{}T10:00", s.date),
    });
    let results = futures::future::join_all(
        clients
            .iter_mut()
            .map(|c| c.send(Method::POST, "/api/v1/bookings", Some(body.clone()), true)),
    )
    .await;

    let created = results.iter().filter(|r| r.status == StatusCode::CREATED).count();
    let conflicts = results.iter().filter(|r| r.status == StatusCode::CONFLICT).count();
    assert_eq!(created, 1, "{:?}", results.iter().map(|r| r.status).collect::<Vec<_>>());
    let unexpected: Vec<_> = results
        .iter()
        .filter(|r| r.status != StatusCode::CREATED && r.status != StatusCode::CONFLICT)
        .map(|r| (r.status, r.body.clone()))
        .collect();
    assert_eq!(conflicts, 9, "respuestas inesperadas: {unexpected:?}");

    let active: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM bookings WHERE status IN ('pending', 'confirmed')",
    )
    .fetch_one(&pool)
    .await
    .expect("count");
    assert_eq!(active, 1);
}

/// La misma garantía sin pasar por la API: inserciones directas desde
/// conexiones distintas a la vez.
#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn database_constraint_rejects_concurrent_overlaps(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let first = book(&mut owner, &s, "09:00", Some(&s.employee)).await.body;
    let (tenant, branch, employee, service, customer): (Uuid, Uuid, Uuid, Uuid, Uuid) = sqlx::query_as(
        "SELECT tenant_id, branch_id, employee_id, service_id, customer_id FROM bookings WHERE id = $1",
    )
    .bind(first["id"].as_str().expect("id").parse::<Uuid>().expect("uuid"))
    .fetch_one(&pool)
    .await
    .expect("booking");
    let start: DateTime<Utc> = format!("{}T16:00:00Z", s.date).parse().expect("fecha");

    let tasks: Vec<_> = (0..8)
        .map(|i| {
            let pool = pool.clone();
            tokio::spawn(async move {
                sqlx::query(
                    "INSERT INTO bookings (tenant_id, branch_id, employee_id, service_id, customer_id, starts_at,
                                           ends_at, occupied_until, status, price_cents, currency)
                     VALUES ($1, $2, $3, $4, $5, $6, $6 + interval '30 minutes', $6 + interval '40 minutes',
                             'confirmed', 2500, 'PEN')",
                )
                .bind(tenant)
                .bind(branch)
                .bind(employee)
                .bind(service)
                .bind(customer)
                .bind(start + Duration::minutes(i)) // inicios distintos pero solapados
                .execute(&pool)
                .await
            })
        })
        .collect();
    let mut ok = 0;
    for t in tasks {
        if t.await.expect("task").is_ok() {
            ok += 1;
        }
    }
    assert_eq!(ok, 1);
}

// --- Reprogramar ------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn reschedule_booking(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let id = id_of(book(&mut owner, &s, "09:00", Some(&s.employee)).await);
    let other = id_of(book(&mut owner, &s, "10:00", Some(&s.employee)).await);
    let uri = format!("/api/v1/bookings/{id}/reschedule");

    // Moverla 15 min dentro de su propio hueco: no choca consigo misma.
    let res = owner.post(&uri, json!({"starts_at": format!("{}T09:15", s.date)})).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    assert!(
        res.body["starts_at"].as_str().expect("t").starts_with(&format!("{}T14:15:00", s.date))
    );
    assert!(
        res.body["ends_at"].as_str().expect("t").starts_with(&format!("{}T14:45:00", s.date)),
        "conserva la duración"
    );

    // Encima de otra reserva: no.
    let res = owner.post(&uri, json!({"starts_at": format!("{}T09:45", s.date)})).await;
    assert_eq!(res.status, StatusCode::CONFLICT);

    // A otro día, sí.
    let res = owner
        .post(&uri, json!({"starts_at": format!("{}T11:00", s.date + Duration::days(1))}))
        .await;
    assert_eq!(res.status, StatusCode::OK);

    // Una cancelada no se reprograma.
    status(&mut owner, &other, "cancelled").await;
    let res = owner
        .post(
            &format!("/api/v1/bookings/{other}/reschedule"),
            json!({"starts_at": format!("{}T11:00", s.date)}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
}

// --- Estados ----------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn status_transitions(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let id = id_of(book(&mut owner, &s, "09:00", None).await);

    // No se completa una cita futura.
    let res = status(&mut owner, &id, "completed").await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.error_fields(), vec!["status"]);

    // Cancelar libera el hueco.
    let res = owner
        .post(
            &format!("/api/v1/bookings/{id}/status"),
            json!({"status": "cancelled", "reason": "Enfermo"}),
        )
        .await;
    assert_eq!(res.body["status"], "cancelled");
    assert_eq!(res.body["cancellation_reason"], "Enfermo");
    assert!(res.body["cancelled_at"].is_string());
    assert_eq!(book(&mut owner, &s, "09:00", None).await.status, StatusCode::CREATED);

    // Un estado final no cambia; repetir el mismo estado es idempotente.
    assert_eq!(status(&mut owner, &id, "confirmed").await.status, StatusCode::CONFLICT);
    assert_eq!(status(&mut owner, &id, "cancelled").await.status, StatusCode::OK);

    // Una cita pasada se puede completar o marcar como no presentada.
    let past = id_of(book(&mut owner, &s, "11:00", None).await);
    sqlx::query(
        "UPDATE bookings SET starts_at = starts_at - interval '8 days', ends_at = ends_at - interval '8 days',
                             occupied_until = occupied_until - interval '8 days' WHERE id = $1",
    )
    .bind(past.parse::<Uuid>().expect("uuid"))
    .execute(&pool)
    .await
    .expect("update");
    assert_eq!(status(&mut owner, &past, "no_show").await.body["status"], "no_show");
}

// --- Listado, clientes e historial -------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn customers_and_booking_history(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;

    let customer = id_of(
        owner
            .post(
                "/api/v1/customers",
                json!({"full_name": "Lucía Gómez", "email": "LUCIA@example.com"}),
            )
            .await,
    );
    for time in ["09:00", "10:00"] {
        let res = owner
            .post(
                "/api/v1/bookings",
                json!({"service_id": s.service, "customer_id": customer, "starts_at": format!("{}T{time}", s.date)}),
            )
            .await;
        assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    }

    let found = owner.get("/api/v1/customers?q=lucía").await;
    assert_eq!(found.body.as_array().map(Vec::len), Some(1));
    assert_eq!(found.body[0]["email"], "lucia@example.com");
    assert_eq!(found.body[0]["bookings_count"], 2);
    assert_eq!(owner.get("/api/v1/customers?q=50%").await.body, json!([]), "comodines escapados");

    let history = owner
        .get(&format!("/api/v1/bookings?customer_id={customer}&from=2000-01-01T00:00:00Z&to=2100-01-01T00:00:00Z"))
        .await;
    assert_eq!(history.body.as_array().map(Vec::len), Some(2));

    // Listado del día filtrado por empleado.
    let from = format!("{}T05:00:00Z", s.date);
    let to = format!("{}T05:00:00Z", s.date + Duration::days(1));
    let day = owner
        .get(&format!("/api/v1/bookings?from={from}&to={to}&employee_id={}", s.employee))
        .await;
    assert_eq!(day.body.as_array().map(Vec::len), Some(2));

    // Validaciones de la reserva.
    let res = owner
        .post(
            "/api/v1/bookings",
            json!({"service_id": s.service, "starts_at": format!("{}T11:00", s.date)}),
        )
        .await;
    assert_eq!(res.error_fields(), vec!["customer_id"]);
    let res = owner
        .post(
            "/api/v1/bookings",
            json!({"service_id": s.service, "customer": {"full_name": " "}, "starts_at": format!("{}T11:00", s.date)}),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn services_and_employees_with_bookings_cannot_be_deleted(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    book(&mut owner, &s, "09:00", None).await;

    let res =
        owner.send(Method::DELETE, &format!("/api/v1/services/{}", s.service), None, true).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    let res =
        owner.send(Method::DELETE, &format!("/api/v1/employees/{}", s.employee), None, true).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    // Desactivarlos sí se puede.
    let res =
        owner.patch(&format!("/api/v1/services/{}", s.service), json!({"is_active": false})).await;
    assert_eq!(res.status, StatusCode::OK);
}

// --- Permisos y aislamiento ---------------------------------------------------

/// Un empleado gestiona solo su propia agenda: sus reservas, su horario y sus bloqueos.
/// Una cuenta de empleado sin ficha vinculada no ve reservas.
#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn employees_manage_only_their_own_agenda(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let s = setup(&mut owner, "centro").await;
    let marta = add_employee(&mut owner, &s.branch, "Marta", &s.service).await;
    let tenant =
        owner.get("/api/v1/auth/me").await.body["tenant"]["id"].as_str().expect("id").to_string();
    let luis_booking = id_of(book(&mut owner, &s, "09:00", Some(&s.employee)).await);
    let marta_booking = id_of(book(&mut owner, &s, "09:00", Some(&marta)).await);

    // Cuenta de empleado sin ficha vinculada: no gestiona reservas.
    insert_member(&pool, &tenant, "suelto@example.com", "employee").await;
    let mut loose = app.client();
    login(&mut loose, "suelto@example.com", "una-clave-segura").await;
    assert_eq!(loose.get("/api/v1/bookings").await.status, StatusCode::FORBIDDEN);
    assert_eq!(book(&mut loose, &s, "11:00", None).await.status, StatusCode::FORBIDDEN);

    // Cuenta vinculada a la ficha de Luis.
    insert_member(&pool, &tenant, "luis@example.com", "employee").await;
    sqlx::query("UPDATE employees SET user_id = (SELECT id FROM users WHERE email = 'luis@example.com') WHERE id = $1")
        .bind(s.employee.parse::<Uuid>().expect("uuid"))
        .execute(&pool)
        .await
        .expect("link");
    let mut luis = app.client();
    login(&mut luis, "luis@example.com", "una-clave-segura").await;
    assert_eq!(
        luis.get("/api/v1/auth/me").await.body["tenant"]["employee_id"],
        s.employee.as_str()
    );

    // Ve solo sus reservas, aunque pida las de otra.
    let list = luis.get(&format!("/api/v1/bookings?employee_id={marta}")).await.body;
    let ids: Vec<&str> =
        list.as_array().expect("list").iter().filter_map(|b| b["id"].as_str()).collect();
    assert_eq!(ids, [luis_booking.as_str()]);
    assert_eq!(
        luis.get(&format!("/api/v1/bookings/{marta_booking}")).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(status(&mut luis, &marta_booking, "cancelled").await.status, StatusCode::NOT_FOUND);

    // Reserva en su agenda (sin indicar empleado) pero no en la de otro.
    let own = book(&mut luis, &s, "10:00", None).await;
    assert_eq!(own.status, StatusCode::CREATED);
    assert_eq!(own.body["employee_id"], s.employee.as_str());
    assert_eq!(book(&mut luis, &s, "11:00", Some(&marta)).await.status, StatusCode::FORBIDDEN);
    assert_eq!(status(&mut luis, &luis_booking, "cancelled").await.status, StatusCode::OK);

    // Su horario y sus bloqueos sí; los de otros y los del local, no.
    let schedule =
        json!({"intervals": [{"weekday": 1, "opens_at": "09:00", "closes_at": "12:00"}]});
    assert_eq!(
        put(&mut luis, &format!("/api/v1/employees/{}/schedule", s.employee), schedule.clone())
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        put(&mut luis, &format!("/api/v1/employees/{marta}/schedule"), schedule).await.status,
        StatusCode::FORBIDDEN
    );
    let block = |employee: Option<&str>| {
        let mut body = json!({"starts_at": format!("{}T11:00", s.date), "ends_at": format!("{}T11:30", s.date)});
        match employee {
            Some(e) => body["employee_id"] = json!(e),
            None => body["branch_id"] = json!(s.branch),
        }
        body
    };
    let own_block = luis.post("/api/v1/time-blocks", block(Some(&s.employee))).await;
    assert_eq!(own_block.status, StatusCode::CREATED);
    assert_eq!(
        luis.post("/api/v1/time-blocks", block(Some(&marta))).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(luis.post("/api/v1/time-blocks", block(None)).await.status, StatusCode::FORBIDDEN);
    let block_id = own_block.body["id"].as_str().expect("id");
    assert_eq!(
        luis.send(Method::DELETE, &format!("/api/v1/time-blocks/{block_id}"), None, true)
            .await
            .status,
        StatusCode::NO_CONTENT
    );

    // Los indicadores (con ingresos) siguen reservados al propietario y administradores.
    let res =
        luis.get(&format!("/api/v1/dashboard/summary?from_date={0}&to_date={0}", s.date)).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn bookings_and_customers_are_isolated_per_tenant(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut a = app.client();
    let mut b = app.client();
    let sa = setup(&mut a, "empresa-a").await;
    let sb = setup(&mut b, "empresa-b").await;
    let booking_a = book(&mut a, &sa, "09:00", None).await.body;
    let id_a = booking_a["id"].as_str().expect("id");
    let customer_a = booking_a["customer_id"].as_str().expect("id");

    // B no ve nada de A.
    assert_eq!(b.get("/api/v1/customers").await.body, json!([]));
    assert_eq!(b.get(&format!("/api/v1/bookings/{id_a}")).await.status, StatusCode::NOT_FOUND);
    assert_eq!(
        b.get(&format!("/api/v1/customers/{customer_a}")).await.status,
        StatusCode::NOT_FOUND
    );
    let list = b.get("/api/v1/bookings").await;
    assert_eq!(list.body, json!([]));

    // Ni puede modificar sus reservas.
    assert_eq!(status(&mut b, id_a, "cancelled").await.status, StatusCode::NOT_FOUND);
    let res = b
        .post(
            &format!("/api/v1/bookings/{id_a}/reschedule"),
            json!({"starts_at": format!("{}T10:00", sb.date)}),
        )
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    // Ni reservar con recursos de A.
    let attempts = [
        json!({"service_id": sb.service, "customer_id": customer_a, "starts_at": format!("{}T10:00", sb.date)}),
        json!({"service_id": sa.service, "customer": new_customer("X"), "starts_at": format!("{}T10:00", sb.date)}),
        json!({"service_id": sb.service, "employee_id": sa.employee, "customer": new_customer("X"), "starts_at": format!("{}T10:00", sb.date)}),
    ];
    for body in attempts {
        let res = b.post("/api/v1/bookings", body).await;
        assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY, "{:?}", res.body);
    }

    // A sigue intacta.
    assert_eq!(a.get(&format!("/api/v1/bookings/{id_a}")).await.body["status"], "confirmed");
}
