//! Perfil de empresa: permisos por rol y aislamiento entre empresas.

#![allow(clippy::expect_used)]

mod common;

use api::db::begin_tenant_tx;
use axum::http::StatusCode;
use common::{TestApp, insert_member, login, register_owner};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn owner_reads_and_updates_tenant(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "ana@example.com", "centro").await;

    let res = owner.get("/api/v1/tenant").await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.body["slug"], "centro");
    assert_eq!(res.body["timezone"], "America/Lima");

    let res = owner
        .patch("/api/v1/tenant", json!({"name": "  Barbería Norte ", "currency": "USD"}))
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    assert_eq!(res.body["name"], "Barbería Norte");
    assert_eq!(res.body["currency"], "USD");
    assert_eq!(res.body["timezone"], "America/Lima", "los campos omitidos no cambian");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn update_validates_input_and_rejects_slug_changes(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "ana@example.com", "centro").await;

    let res = owner.patch("/api/v1/tenant", json!({"timezone": "Nowhere/City", "name": " "})).await;
    assert_eq!(res.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(res.error_fields(), vec!["name", "timezone"]);

    let res = owner.patch("/api/v1/tenant", json!({"slug": "robado"})).await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn admin_can_update_but_employee_cannot(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let tenant_id = register_owner(&mut app.client(), "ana@example.com", "centro").await;
    insert_member(&pool, &tenant_id, "admin@example.com", "admin").await;
    insert_member(&pool, &tenant_id, "emp@example.com", "employee").await;

    let mut admin = app.client();
    login(&mut admin, "admin@example.com", "una-clave-segura").await;
    let res = admin.patch("/api/v1/tenant", json!({"name": "Por admin"})).await;
    assert_eq!(res.status, StatusCode::OK);

    let mut employee = app.client();
    login(&mut employee, "emp@example.com", "una-clave-segura").await;
    assert_eq!(employee.get("/api/v1/tenant").await.status, StatusCode::OK, "puede leer");
    let res = employee.patch("/api/v1/tenant", json!({"name": "Por empleado"})).await;
    assert_eq!(res.status, StatusCode::FORBIDDEN);
    assert_eq!(res.error_code(), "forbidden");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn revoking_membership_takes_effect_immediately(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let tenant_id = register_owner(&mut app.client(), "ana@example.com", "centro").await;
    insert_member(&pool, &tenant_id, "admin@example.com", "admin").await;

    let mut admin = app.client();
    login(&mut admin, "admin@example.com", "una-clave-segura").await;
    assert_eq!(admin.get("/api/v1/tenant").await.status, StatusCode::OK);

    sqlx::query("DELETE FROM memberships WHERE role = 'admin'")
        .execute(&pool)
        .await
        .expect("delete");
    // La sesión sigue viva, pero ya no da acceso a la empresa.
    assert_eq!(admin.get("/api/v1/auth/me").await.body["tenant"], serde_json::Value::Null);
    assert_eq!(admin.get("/api/v1/tenant").await.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn each_owner_only_sees_their_own_tenant(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut a = app.client();
    let mut b = app.client();
    let tenant_a = register_owner(&mut a, "a@example.com", "empresa-a").await;
    let tenant_b = register_owner(&mut b, "b@example.com", "empresa-b").await;
    assert_ne!(tenant_a, tenant_b);

    assert_eq!(a.get("/api/v1/tenant").await.body["id"], tenant_a.as_str());
    assert_eq!(b.get("/api/v1/tenant").await.body["id"], tenant_b.as_str());

    // A modifica "su" empresa: B no cambia.
    a.patch("/api/v1/tenant", json!({"name": "Cambiado por A"})).await;
    assert_eq!(b.get("/api/v1/tenant").await.body["name"], "Barbería Centro");
}

/// Segunda capa: aunque una consulta olvidara filtrar por tenant, PostgreSQL
/// (RLS) no deja ver ni tocar filas de otra empresa.
#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn row_level_security_blocks_cross_tenant_access(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let a: Uuid = register_owner(&mut app.client(), "a@example.com", "empresa-a")
        .await
        .parse()
        .expect("uuid");
    let b: Uuid = register_owner(&mut app.client(), "b@example.com", "empresa-b")
        .await
        .parse()
        .expect("uuid");

    let mut tx = begin_tenant_tx(&pool, a).await.expect("tx");

    // SELECT sin WHERE: solo aparece la empresa A.
    let visible: Vec<Uuid> =
        sqlx::query_scalar("SELECT id FROM tenants").fetch_all(&mut *tx).await.expect("select");
    assert_eq!(visible, vec![a]);
    let members: i64 = sqlx::query_scalar("SELECT count(*) FROM memberships")
        .fetch_one(&mut *tx)
        .await
        .expect("count");
    assert_eq!(members, 1);

    // UPDATE dirigido a B: no afecta a ninguna fila.
    let updated = sqlx::query("UPDATE tenants SET name = 'hackeado' WHERE id = $1")
        .bind(b)
        .execute(&mut *tx)
        .await
        .expect("update")
        .rows_affected();
    assert_eq!(updated, 0);

    // INSERT de una membresía en B: lo rechaza la política WITH CHECK.
    let user_a: Uuid = sqlx::query_scalar("SELECT user_id FROM memberships")
        .fetch_one(&mut *tx)
        .await
        .expect("user");
    let insert =
        sqlx::query("INSERT INTO memberships (tenant_id, user_id, role) VALUES ($1, $2, 'owner')")
            .bind(b)
            .bind(user_a)
            .execute(&mut *tx)
            .await;
    assert!(insert.is_err(), "RLS debe impedir escribir en otra empresa");
    drop(tx);

    let name_b: String = sqlx::query_scalar("SELECT name FROM tenants WHERE id = $1")
        .bind(b)
        .fetch_one(&pool)
        .await
        .expect("name");
    assert_eq!(name_b, "Barbería Centro");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn tenant_endpoints_require_authentication(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut anon = app.client();
    assert_eq!(anon.get("/api/v1/tenant").await.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        anon.patch("/api/v1/tenant", json!({"name": "x"})).await.status,
        StatusCode::UNAUTHORIZED
    );
}
