//! Equipo: invitaciones (nueva cuenta y cuenta existente), vínculo con la ficha
//! de empleado, retirar miembros, cambiar de empresa, permisos y aislamiento.

#![allow(clippy::expect_used)]

mod common;

use api::db::begin_tenant_tx;
use axum::http::{Method, StatusCode};
use common::{Client, TestApp, TestResponse, insert_member, login, register_owner};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

fn token_from(text: &str) -> String {
    text.split("token=")
        .nth(1)
        .and_then(|r| r.split_whitespace().next())
        .expect("token")
        .to_string()
}

async fn invite(
    owner: &mut Client<'_>,
    email: &str,
    role: &str,
    employee: Option<&str>,
) -> TestResponse {
    let mut body = json!({"email": email, "role": role});
    if let Some(e) = employee {
        body["employee_id"] = json!(e);
    }
    owner.post("/api/v1/team/invitations", body).await
}

async fn add_employee(owner: &mut Client<'_>, name: &str) -> String {
    let branch =
        owner.get("/api/v1/branches").await.body[0]["id"].as_str().expect("id").to_string();
    owner
        .post("/api/v1/employees", json!({"branch_id": branch, "display_name": name}))
        .await
        .body["id"]
        .as_str()
        .expect("id")
        .to_string()
}

async fn remove(client: &mut Client<'_>, user_id: &str) -> StatusCode {
    client.send(Method::DELETE, &format!("/api/v1/team/members/{user_id}"), None, true).await.status
}

async fn last_token(app: &TestApp) -> String {
    token_from(&app.wait_for_email().await.text)
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn invite_new_employee_and_link_their_record(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut owner = app.client();
    register_owner(&mut owner, "owner@example.com", "centro").await;
    let luis = add_employee(&mut owner, "Luis").await;

    let res = invite(&mut owner, "LUIS@example.com", "employee", Some(&luis)).await;
    assert_eq!(res.status, StatusCode::CREATED, "{:?}", res.body);
    assert_eq!(res.body["email"], "luis@example.com");
    assert_eq!(res.body["employee_name"], "Luis");
    assert!(res.body.get("token").is_none(), "el token solo viaja en el email");
    let email = app.wait_for_email().await;
    assert_eq!(email.to, "luis@example.com");
    assert!(email.text.contains("http://app.test/invitacion?token="));
    let token = token_from(&email.text);

    let mut guest = app.client();
    let preview = guest.get(&format!("/api/v1/invitations/lookup?token={token}")).await;
    assert_eq!(
        preview.body,
        json!({"business_name": "Barbería Centro", "email": "luis@example.com", "role": "employee", "account_exists": false})
    );

    // Cuenta nueva: hace falta nombre y una contraseña segura.
    let res = guest
        .post("/api/v1/invitations/accept", json!({"token": token, "password": "corta"}))
        .await;
    assert_eq!(res.error_fields(), vec!["full_name"]);
    let res = guest
        .post(
            "/api/v1/invitations/accept",
            json!({"token": token, "full_name": "Luis Pérez", "password": "corta"}),
        )
        .await;
    assert_eq!(res.error_fields(), vec!["password"]);
    let res = guest
        .post(
            "/api/v1/invitations/accept",
            json!({"token": token, "full_name": "Luis Pérez", "password": "clave-de-luis"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK, "{:?}", res.body);
    assert_eq!(res.body["tenant"]["role"], "employee");
    assert_eq!(res.body["tenant"]["employee_id"], luis.as_str());

    // Ya dentro del panel, con la ficha vinculada.
    assert_eq!(guest.get("/api/v1/auth/me").await.body["user"]["full_name"], "Luis Pérez");
    assert!(owner.get(&format!("/api/v1/employees/{luis}")).await.body["user_id"].is_string());

    // La invitación ya no se puede reutilizar ni aparece como pendiente.
    let again = app
        .client()
        .post(
            "/api/v1/invitations/accept",
            json!({"token": token, "full_name": "X", "password": "otra-clave-1"}),
        )
        .await;
    assert_eq!(again.status, StatusCode::BAD_REQUEST);
    assert_eq!(owner.get("/api/v1/team/invitations").await.body, json!([]));
    let members = owner.get("/api/v1/team/members").await.body;
    assert_eq!(members.as_array().map(Vec::len), Some(2));
    assert_eq!(members[1]["employee_name"], "Luis");
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn existing_account_joins_with_password_and_switches_business(pool: PgPool) {
    let app = TestApp::new(pool);
    let mut a = app.client();
    let tenant_a = register_owner(&mut a, "ana@example.com", "empresa-a").await;
    let mut b = app.client();
    let tenant_b = register_owner(&mut b, "beto@example.com", "empresa-b").await;

    // Beto invita a Ana (que ya tiene cuenta) como administradora.
    assert_eq!(invite(&mut b, "ana@example.com", "admin", None).await.status, StatusCode::CREATED);
    let token = last_token(&app).await;
    let mut ana = app.client();
    assert_eq!(
        ana.get(&format!("/api/v1/invitations/lookup?token={token}")).await.body["account_exists"],
        true
    );

    let wrong = ana
        .post("/api/v1/invitations/accept", json!({"token": token, "password": "incorrecta"}))
        .await;
    assert_eq!(wrong.status, StatusCode::UNAUTHORIZED);
    let ok = ana
        .post("/api/v1/invitations/accept", json!({"token": token, "password": "una-clave-segura"}))
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{:?}", ok.body);
    assert_eq!(ok.body["tenant"]["id"], tenant_b.as_str());
    assert_eq!(ok.body["tenant"]["role"], "admin");

    // Pertenece a las dos empresas y cambia de una a otra.
    let tenants = ana.get("/api/v1/auth/tenants").await.body;
    assert_eq!(tenants.as_array().map(Vec::len), Some(2));
    let res = ana.post("/api/v1/auth/switch-tenant", json!({"tenant_id": tenant_a})).await;
    assert_eq!(res.body["tenant"]["role"], "owner");
    assert_eq!(ana.get("/api/v1/tenant").await.body["id"], tenant_a.as_str());

    // No puede cambiar a una empresa a la que no pertenece.
    let mut carlos = app.client();
    let tenant_c = register_owner(&mut carlos, "carlos@example.com", "empresa-c").await;
    let res = ana.post("/api/v1/auth/switch-tenant", json!({"tenant_id": tenant_c})).await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);
    assert_eq!(ana.get("/api/v1/tenant").await.body["id"], tenant_a.as_str());
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn invitation_rules(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let tenant = register_owner(&mut owner, "owner@example.com", "centro").await;
    let luis = add_employee(&mut owner, "Luis").await;

    assert_eq!(
        invite(&mut owner, "x@example.com", "owner", None).await.error_fields(),
        vec!["role"]
    );
    assert_eq!(
        invite(&mut owner, "owner@example.com", "employee", None).await.status,
        StatusCode::CONFLICT,
        "ya es miembro"
    );
    assert_eq!(
        invite(&mut owner, "luis@example.com", "employee", Some(&luis)).await.status,
        StatusCode::CREATED
    );
    let dup = invite(&mut owner, "luis@example.com", "employee", None).await;
    assert_eq!(dup.status, StatusCode::CONFLICT, "ya hay una pendiente");

    // Un administrador invita empleados, pero no administradores.
    insert_member(&pool, &tenant, "admin@example.com", "admin").await;
    let mut admin = app.client();
    login(&mut admin, "admin@example.com", "una-clave-segura").await;
    assert_eq!(
        invite(&mut admin, "otro@example.com", "admin", None).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        invite(&mut admin, "otro@example.com", "employee", None).await.status,
        StatusCode::CREATED
    );

    // Un empleado no gestiona el equipo.
    insert_member(&pool, &tenant, "emp@example.com", "employee").await;
    let mut emp = app.client();
    login(&mut emp, "emp@example.com", "una-clave-segura").await;
    assert_eq!(emp.get("/api/v1/team/members").await.status, StatusCode::FORBIDDEN);
    assert_eq!(
        invite(&mut emp, "z@example.com", "employee", None).await.status,
        StatusCode::FORBIDDEN
    );

    // Revocar y caducar invalidan el enlace.
    app.outbox.lock().expect("outbox").clear();
    let res = invite(&mut owner, "rev@example.com", "employee", None).await;
    let token = last_token(&app).await;
    let id = res.body["id"].as_str().expect("id");
    assert_eq!(
        owner
            .send(Method::DELETE, &format!("/api/v1/team/invitations/{id}"), None, true)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        app.client().get(&format!("/api/v1/invitations/lookup?token={token}")).await.status,
        StatusCode::BAD_REQUEST
    );

    app.outbox.lock().expect("outbox").clear();
    invite(&mut owner, "late@example.com", "employee", None).await;
    let token = last_token(&app).await;
    sqlx::query("UPDATE invitations SET expires_at = now() - interval '1 second' WHERE email = 'late@example.com'")
        .execute(&pool)
        .await
        .expect("expire");
    let res = app
        .client()
        .post(
            "/api/v1/invitations/accept",
            json!({"token": token, "full_name": "Tarde", "password": "clave-larga-1"}),
        )
        .await;
    assert_eq!(res.status, StatusCode::BAD_REQUEST);
    // Caducada: se puede volver a invitar.
    assert_eq!(
        invite(&mut owner, "late@example.com", "employee", None).await.status,
        StatusCode::CREATED
    );
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn removing_members(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut owner = app.client();
    let tenant = register_owner(&mut owner, "owner@example.com", "centro").await;
    let owner_id =
        owner.get("/api/v1/auth/me").await.body["user"]["id"].as_str().expect("id").to_string();
    let luis = add_employee(&mut owner, "Luis").await;
    invite(&mut owner, "luis@example.com", "employee", Some(&luis)).await;
    let token = last_token(&app).await;
    let mut luis_client = app.client();
    let accepted = luis_client
        .post(
            "/api/v1/invitations/accept",
            json!({"token": token, "full_name": "Luis", "password": "clave-de-luis"}),
        )
        .await;
    let luis_user = accepted.body["user"]["id"].as_str().expect("id").to_string();
    insert_member(&pool, &tenant, "admin1@example.com", "admin").await;
    insert_member(&pool, &tenant, "admin2@example.com", "admin").await;
    let mut admin1 = app.client();
    login(&mut admin1, "admin1@example.com", "una-clave-segura").await;
    let admin2_id: Uuid =
        sqlx::query_scalar("SELECT id FROM users WHERE email = 'admin2@example.com'")
            .fetch_one(&pool)
            .await
            .expect("id");

    assert_eq!(
        remove(&mut admin1, &owner_id).await,
        StatusCode::CONFLICT,
        "el propietario no se retira"
    );
    assert_eq!(
        remove(&mut admin1, &admin2_id.to_string()).await,
        StatusCode::FORBIDDEN,
        "un admin no retira a otro admin"
    );
    assert_eq!(
        remove(&mut owner, &owner_id).await,
        StatusCode::CONFLICT,
        "nadie se retira a sí mismo"
    );

    // Retirar a Luis: pierde el acceso al instante y su ficha queda sin cuenta (con su historial).
    assert_eq!(luis_client.get("/api/v1/tenant").await.status, StatusCode::OK);
    assert_eq!(remove(&mut owner, &luis_user).await, StatusCode::NO_CONTENT);
    assert_eq!(luis_client.get("/api/v1/tenant").await.status, StatusCode::FORBIDDEN);
    assert!(owner.get(&format!("/api/v1/employees/{luis}")).await.body["user_id"].is_null());
}

#[sqlx::test(migrator = "api::db::MIGRATOR")]
async fn team_data_is_isolated_per_tenant(pool: PgPool) {
    let app = TestApp::new(pool.clone());
    let mut a = app.client();
    let tenant_a: Uuid =
        register_owner(&mut a, "ana@example.com", "empresa-a").await.parse().expect("uuid");
    let mut b = app.client();
    let tenant_b: Uuid =
        register_owner(&mut b, "beto@example.com", "empresa-b").await.parse().expect("uuid");
    invite(&mut a, "secreto@example.com", "employee", None).await;

    let members_b = b.get("/api/v1/team/members").await.body;
    assert!(!members_b.to_string().contains("ana@example.com"));
    assert_eq!(b.get("/api/v1/team/invitations").await.body, json!([]));
    let invitation_a: Uuid =
        sqlx::query_scalar("SELECT id FROM invitations").fetch_one(&pool).await.expect("id");
    let res = b
        .send(Method::DELETE, &format!("/api/v1/team/invitations/{invitation_a}"), None, true)
        .await;
    assert_eq!(res.status, StatusCode::NOT_FOUND);

    // A nivel de base de datos: en una transacción de B, la vista de miembros y las
    // invitaciones solo muestran filas de B, y `users` no es accesible.
    let mut tx = begin_tenant_tx(&pool, tenant_b).await.expect("tx");
    let emails: Vec<String> = sqlx::query_scalar("SELECT email FROM tenant_members")
        .fetch_all(&mut *tx)
        .await
        .expect("view");
    assert_eq!(emails, vec!["beto@example.com"]);
    let invitations: i64 = sqlx::query_scalar("SELECT count(*) FROM invitations")
        .fetch_one(&mut *tx)
        .await
        .expect("count");
    assert_eq!(invitations, 0);
    let users = sqlx::query("SELECT email FROM users").fetch_all(&mut *tx).await;
    assert!(users.is_err(), "el rol restringido no debe leer la tabla de usuarios");
    let _ = tenant_a;
}
