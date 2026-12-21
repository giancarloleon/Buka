//! Catálogo: sucursales, horario comercial, servicios y empleados.
//! Incluye permisos por rol y aislamiento entre empresas en cada recurso.

#![allow(clippy::expect_used)]

mod common;

use api::db::begin_tenant_tx;
use axum::http::{Method, StatusCode};
use common::{Client, TestApp, insert_member, login, register_owner};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

async fn main_branch(client: &mut Client<'_>) -> String {
    let res = client.get("/api/v1/branches").await;
    assert_eq!(res.status, StatusCode::OK);
    res.body[0]["id"].as_str().expect("branch id").to_string()
}

async fn create_service(client: &mut Client<'_>, name: &str) -> String {
    let res = client
        .post(
            "/api/v1/services",
            json!({"name": name, "price_cents": 2500, "duration_minutes": 30}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    res.body["id"].as_str().expect("id").to_string()
}

async fn create_employee(client: &mut Client<'_>, name: &str, services: &[&str]) -> Value {
    let branch = main_branch(client).await;
    let res = client
        .post(
            "/api/v1/employees",
            json!({"branch_id": branch, "display_name": name, "service_ids": services}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    res.body
}

async fn delete(client: &mut Client<'_>, uri: &str) -> StatusCode {
    client.send(Method::DELETE, uri, None, true).await.status
}

async fn put(client: &mut Client<'_>, uri: &str, body: Value) -> common::TestResponse {
    client.send(Method::PUT, uri, Some(body), true).await
}

// --- Sucursales -------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn registration_creates_a_main_branch(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "a@example.com", "centro").await;
    let res = owner.get("/api/v1/branches").await;
    assert_eq!(res.body.as_array().map(Vec::len), Some(1));
    assert_eq!(res.body[0]["name"], "Barbería Centro");
    assert_eq!(res.body[0]["timezone"], "America/Lima");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn branch_update_and_clearing_optional_fields(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "a@example.com", "centro").await;
    let id = main_branch(&mut owner).await;

    let res = owner
        .patch(
            &format!("/api/v1/branches/{id}"),
            json!({"address": " Av. Larco 123 ", "phone": "+51 999"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["address"], "Av. Larco 123");

    let res = owner.patch(&format!("/api/v1/branches/{id}"), json!({"address": ""})).await;
    assert_eq!(res.body["address"], Value::Null, "cadena vacía borra");
    assert_eq!(res.body["phone"], "+51 999", "los campos omitidos se mantienen");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn cannot_delete_last_branch_or_branch_with_employees(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "a@example.com", "centro").await;
    let main = main_branch(&mut owner).await;

    assert_eq!(delete(&mut owner, &format!("/api/v1/branches/{main}")).await, StatusCode::CONFLICT);

    let second = owner.post("/api/v1/branches", json!({"name": "Sucursal Norte"})).await;
    assert_eq!(second.status, StatusCode::CREATED);
    assert_eq!(second.body["timezone"], "America/Lima", "hereda la zona de la empresa");
    let second_id = second.body["id"].as_str().expect("id").to_string();

    owner.post("/api/v1/employees", json!({"branch_id": second_id, "display_name": "Luis"})).await;
    let res =
        owner.send(Method::DELETE, &format!("/api/v1/branches/{second_id}"), None, true).await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert!(res.body["error"]["message"].as_str().unwrap_or("").contains("empleados"));
}

// --- Horario comercial ------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn business_hours_are_replaced_as_a_whole(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "a@example.com", "centro").await;
    let id = main_branch(&mut owner).await;
    let uri = format!("/api/v1/branches/{id}/hours");

    assert_eq!(owner.get(&uri).await.body["intervals"], json!([]));

    let week = json!({"intervals": [
        {"weekday": 2, "opens_at": "09:00", "closes_at": "19:00"},
        {"weekday": 1, "opens_at": "15:00", "closes_at": "19:00"},
        {"weekday": 1, "opens_at": "09:00", "closes_at": "13:00"}
    ]});
    let res = put(&mut owner, &uri, week).await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    assert_eq!(
        res.body["intervals"],
        json!([
            {"weekday": 1, "opens_at": "09:00", "closes_at": "13:00"},
            {"weekday": 1, "opens_at": "15:00", "closes_at": "19:00"},
            {"weekday": 2, "opens_at": "09:00", "closes_at": "19:00"}
        ]),
        "ordenado por día y hora, en formato HH:MM"
    );

    let res = put(
        &mut owner,
        &uri,
        json!({"intervals": [{"weekday": 6, "opens_at": "10:00", "closes_at": "14:00"}]}),
    )
    .await;
    assert_eq!(
        res.body["intervals"].as_array().map(Vec::len),
        Some(1),
        "el horario anterior se sustituye"
    );
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn business_hours_validation(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "a@example.com", "centro").await;
    let id = main_branch(&mut owner).await;
    let uri = format!("/api/v1/branches/{id}/hours");

    let overlap = json!({"intervals": [
        {"weekday": 1, "opens_at": "09:00", "closes_at": "14:00"},
        {"weekday": 1, "opens_at": "13:00", "closes_at": "19:00"}
    ]});
    let res = put(&mut owner, &uri, overlap).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), vec!["intervals[1]"]);

    let inverted =
        json!({"intervals": [{"weekday": 1, "opens_at": "19:00", "closes_at": "09:00"}]});
    assert_eq!(put(&mut owner, &uri, inverted).await.status, StatusCode::UNPROCESSABLE_ENTITY);

    let bad_format =
        json!({"intervals": [{"weekday": 1, "opens_at": "9am", "closes_at": "19:00"}]});
    assert_eq!(put(&mut owner, &uri, bad_format).await.status, StatusCode::BAD_REQUEST);
}

/// Red de seguridad: aunque la validación de la API fallara, la restricción
/// EXCLUDE de la base de datos impide tramos solapados.
#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn database_rejects_overlapping_hours(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let tenant: Uuid =
        register_owner(&mut owner, "a@example.com", "centro").await.parse().expect("uuid");
    let branch: Uuid = main_branch(&mut owner).await.parse().expect("uuid");

    let insert = "INSERT INTO business_hours (tenant_id, branch_id, weekday, opens_at, closes_at) VALUES ($1, $2, 1, $3::time, $4::time)";
    sqlx::query(insert)
        .bind(tenant)
        .bind(branch)
        .bind("09:00")
        .bind("14:00")
        .execute(&pool)
        .await
        .expect("first");
    let err = sqlx::query(insert)
        .bind(tenant)
        .bind(branch)
        .bind("13:00")
        .bind("19:00")
        .execute(&pool)
        .await;
    assert!(err.is_err());
}

// --- Servicios --------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn service_crud(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "a@example.com", "centro").await;

    let res = owner
        .post(
            "/api/v1/services",
            json!({"name": " Corte clásico ", "description": "Tijera y máquina", "price_cents": 3000,
                   "duration_minutes": 45, "buffer_minutes": 10}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    assert_eq!(res.body["name"], "Corte clásico");
    assert_eq!(res.body["is_active"], true);
    assert_eq!(res.body["employee_ids"], json!([]));
    let id = res.body["id"].as_str().expect("id").to_string();

    let res = owner
        .patch(
            &format!("/api/v1/services/{id}"),
            json!({"price_cents": 3500, "is_active": false, "description": ""}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["price_cents"], 3500);
    assert_eq!(res.body["is_active"], false);
    assert_eq!(res.body["description"], Value::Null);
    assert_eq!(res.body["duration_minutes"], 45);

    assert_eq!(owner.get("/api/v1/services").await.body.as_array().map(Vec::len), Some(1));
    assert_eq!(delete(&mut owner, &format!("/api/v1/services/{id}")).await, StatusCode::NO_CONTENT);
    assert_eq!(owner.get(&format!("/api/v1/services/{id}")).await.status, StatusCode::NOT_FOUND);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn service_validation_and_duplicate_names(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "a@example.com", "centro").await;

    let res = owner
        .post(
            "/api/v1/services",
            json!({"name": "", "price_cents": -1, "duration_minutes": 2, "buffer_minutes": 500}),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        res.error_fields(),
        vec!["buffer_minutes", "duration_minutes", "name", "price_cents"]
    );

    create_service(&mut owner, "Barba").await;
    let res = owner
        .post(
            "/api/v1/services",
            json!({"name": "BARBA", "price_cents": 1, "duration_minutes": 15}),
        )
        .await;
    assert_eq!(res.status, StatusCode::CONFLICT);
    assert_eq!(res.error_fields(), vec!["name"]);
}

// --- Empleados y asignaciones -----------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn employee_crud_and_service_assignment_both_ways(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "a@example.com", "centro").await;
    let corte = create_service(&mut owner, "Corte").await;
    let barba = create_service(&mut owner, "Barba").await;

    let emp = create_employee(&mut owner, "Luis", &[&corte, &corte]).await;
    assert_eq!(emp["service_ids"], json!([corte]), "duplicados eliminados");
    let emp_id = emp["id"].as_str().expect("id").to_string();

    let res = put(
        &mut owner,
        &format!("/api/v1/employees/{emp_id}/services"),
        json!({"service_ids": [barba, corte]}),
    )
    .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["service_ids"].as_array().map(Vec::len), Some(2));

    // La relación se ve desde el servicio.
    let svc = owner.get(&format!("/api/v1/services/{barba}")).await;
    assert_eq!(svc.body["employee_ids"], json!([emp_id]));

    // Y se puede editar desde el servicio.
    let res = put(
        &mut owner,
        &format!("/api/v1/services/{barba}/employees"),
        json!({"employee_ids": []}),
    )
    .await;
    assert_eq!(res.body["employee_ids"], json!([]));
    let emp = owner.get(&format!("/api/v1/employees/{emp_id}")).await;
    assert_eq!(emp.body["service_ids"], json!([corte]));

    let res = owner
        .patch(
            &format!("/api/v1/employees/{emp_id}"),
            json!({"email": "LUIS@Example.com", "is_active": false}),
        )
        .await;
    assert_eq!(res.body["email"], "luis@example.com");
    assert_eq!(res.body["is_active"], false);

    // Borrar el servicio elimina la asignación, no el empleado.
    delete(&mut owner, &format!("/api/v1/services/{corte}")).await;
    assert_eq!(
        owner.get(&format!("/api/v1/employees/{emp_id}")).await.body["service_ids"],
        json!([])
    );

    assert_eq!(
        delete(&mut owner, &format!("/api/v1/employees/{emp_id}")).await,
        StatusCode::NO_CONTENT
    );
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn employee_validation(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "a@example.com", "centro").await;
    let branch = main_branch(&mut owner).await;

    let res = owner
        .post(
            "/api/v1/employees",
            json!({"branch_id": branch, "display_name": " ", "email": "no-email"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), vec!["display_name", "email"]);

    let res = owner
        .post("/api/v1/employees", json!({"branch_id": Uuid::now_v7(), "display_name": "Ana"}))
        .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), vec!["branch_id"]);
}

// --- Permisos ---------------------------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn employees_role_can_read_catalog_but_not_write(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let tenant = register_owner(&mut owner, "a@example.com", "centro").await;
    let service = create_service(&mut owner, "Corte").await;
    let branch = main_branch(&mut owner).await;
    insert_member(&pool, &tenant, "emp@example.com", "employee").await;

    let mut emp = app.client();
    login(&mut emp, "emp@example.com", "una-clave-segura").await;

    assert_eq!(emp.get("/api/v1/services").await.status, StatusCode::OK);
    assert_eq!(emp.get("/api/v1/employees").await.status, StatusCode::OK);
    assert_eq!(emp.get(&format!("/api/v1/branches/{branch}/hours")).await.status, StatusCode::OK);

    let forbidden = [
        emp.post(
            "/api/v1/services",
            json!({"name": "X", "price_cents": 1, "duration_minutes": 10}),
        )
        .await
        .status,
        emp.patch(&format!("/api/v1/services/{service}"), json!({"price_cents": 1})).await.status,
        delete(&mut emp, &format!("/api/v1/services/{service}")).await,
        emp.post("/api/v1/employees", json!({"branch_id": branch, "display_name": "X"}))
            .await
            .status,
        emp.post("/api/v1/branches", json!({"name": "X"})).await.status,
        put(&mut emp, &format!("/api/v1/branches/{branch}/hours"), json!({"intervals": []}))
            .await
            .status,
    ];
    assert!(forbidden.iter().all(|s| *s == StatusCode::FORBIDDEN), "{forbidden:?}");
}

// --- Aislamiento entre empresas ---------------------------------------------

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn other_tenants_resources_are_invisible(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut a = app.client();
    let mut b = app.client();
    register_owner(&mut a, "a@example.com", "empresa-a").await;
    register_owner(&mut b, "b@example.com", "empresa-b").await;

    let service_a = create_service(&mut a, "Corte A").await;
    let employee_a = create_employee(&mut a, "Empleado A", &[&service_a]).await["id"]
        .as_str()
        .expect("id")
        .to_string();
    let branch_a = main_branch(&mut a).await;

    // B no ve los recursos de A en los listados…
    assert_eq!(b.get("/api/v1/services").await.body, json!([]));
    assert_eq!(b.get("/api/v1/employees").await.body, json!([]));
    assert_eq!(b.get("/api/v1/branches").await.body.as_array().map(Vec::len), Some(1));

    // …ni por id, ni puede modificarlos o borrarlos: 404 como si no existieran.
    for uri in [
        format!("/api/v1/services/{service_a}"),
        format!("/api/v1/employees/{employee_a}"),
        format!("/api/v1/branches/{branch_a}"),
        format!("/api/v1/branches/{branch_a}/hours"),
    ] {
        assert_eq!(b.get(&uri).await.status, StatusCode::NOT_FOUND, "{uri}");
    }
    assert_eq!(
        b.patch(&format!("/api/v1/services/{service_a}"), json!({"price_cents": 1})).await.status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        delete(&mut b, &format!("/api/v1/employees/{employee_a}")).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        put(&mut b, &format!("/api/v1/branches/{branch_a}/hours"), json!({"intervals": []}))
            .await
            .status,
        StatusCode::NOT_FOUND
    );

    // A sigue intacto.
    assert_eq!(a.get(&format!("/api/v1/services/{service_a}")).await.body["price_cents"], 2500);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn cannot_link_resources_across_tenants(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut a = app.client();
    let mut b = app.client();
    register_owner(&mut a, "a@example.com", "empresa-a").await;
    register_owner(&mut b, "b@example.com", "empresa-b").await;
    let service_a = create_service(&mut a, "Corte A").await;
    let branch_a = main_branch(&mut a).await;
    let employee_b =
        create_employee(&mut b, "Empleado B", &[]).await["id"].as_str().expect("id").to_string();
    let service_b = create_service(&mut b, "Corte B").await;

    // Asignar a un empleado de B un servicio de A.
    let res = put(
        &mut b,
        &format!("/api/v1/employees/{employee_b}/services"),
        json!({"service_ids": [service_a]}),
    )
    .await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), vec!["service_ids"]);

    // Crear en B un empleado en la sucursal de A.
    let res = b
        .post("/api/v1/employees", json!({"branch_id": branch_a, "display_name": "Intruso"}))
        .await;
    assert_eq!(res.error_fields(), vec!["branch_id"]);

    // Mover un empleado de B a la sucursal de A.
    let res =
        b.patch(&format!("/api/v1/employees/{employee_b}"), json!({"branch_id": branch_a})).await;
    assert_eq!(res.error_fields(), vec!["branch_id"]);

    // Asignar a un servicio de B un empleado de A.
    let employee_a =
        create_employee(&mut a, "Empleado A", &[]).await["id"].as_str().expect("id").to_string();
    let res = put(
        &mut b,
        &format!("/api/v1/services/{service_b}/employees"),
        json!({"employee_ids": [employee_a]}),
    )
    .await;
    assert_eq!(res.error_fields(), vec!["employee_ids"]);
}

/// Segunda y tercera capa: RLS oculta las filas de otra empresa y las FKs
/// compuestas impiden enlazarlas aunque la aplicación lo intentara.
#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn database_layers_block_cross_tenant_rows(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut a = app.client();
    let mut b = app.client();
    let tenant_a: Uuid =
        register_owner(&mut a, "a@example.com", "empresa-a").await.parse().expect("uuid");
    let tenant_b: Uuid =
        register_owner(&mut b, "b@example.com", "empresa-b").await.parse().expect("uuid");
    let service_a: Uuid = create_service(&mut a, "Corte A").await.parse().expect("uuid");
    create_employee(&mut a, "Empleado A", &[&service_a.to_string()]).await;
    let employee_b: Uuid = create_employee(&mut b, "Empleado B", &[]).await["id"]
        .as_str()
        .expect("id")
        .parse()
        .expect("uuid");

    let mut tx = begin_tenant_tx(&pool, tenant_b).await.expect("tx");
    for table in [
        "branches",
        "services",
        "employees",
        "employee_services",
        "business_hours",
        "employee_schedules",
        "time_blocks",
        "customers",
        "bookings",
    ] {
        let foreign: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
            "SELECT count(*) FROM {table} WHERE tenant_id <> $1"
        )))
        .bind(tenant_b)
        .fetch_one(&mut *tx)
        .await
        .expect("count");
        assert_eq!(foreign, 0, "RLS: {table} no debe mostrar filas de otras empresas");
    }
    drop(tx);

    // FK compuesta: enlazar empleado de B con servicio de A falla incluso sin RLS.
    let err = sqlx::query(
        "INSERT INTO employee_services (tenant_id, employee_id, service_id) VALUES ($1, $2, $3)",
    )
    .bind(tenant_b)
    .bind(employee_b)
    .bind(service_a)
    .execute(&pool)
    .await;
    assert!(err.is_err(), "la FK compuesta debe impedir el enlace entre empresas");
    let _ = tenant_a;
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn malformed_ids_return_404(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "a@example.com", "centro").await;
    let res = owner.get("/api/v1/services/no-es-un-uuid").await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(res.error_code(), "not_found");
}
