//! SQL del equipo. Lo del panel va dentro de `TenantCtx::begin` (RLS); aceptar
//! una invitación ocurre sin empresa activa y usa el rol de conexión.

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use super::dto::{InvitationPreview, InvitationResponse, MemberResponse};
use crate::authz::Role;

pub async fn members(
    conn: &mut PgConnection,
    tenant_id: Uuid,
) -> sqlx::Result<Vec<MemberResponse>> {
    // `tenant_members` solo expone a los miembros de la empresa de la transacción.
    sqlx::query_as(
        "SELECT tm.user_id, tm.full_name, tm.email, tm.role, e.id AS employee_id,
                e.display_name AS employee_name, tm.created_at AS joined_at
         FROM tenant_members tm
         LEFT JOIN employees e ON e.tenant_id = tm.tenant_id AND e.user_id = tm.user_id
         WHERE tm.tenant_id = $1
         ORDER BY CASE tm.role WHEN 'owner' THEN 0 WHEN 'admin' THEN 1 ELSE 2 END, lower(tm.full_name)",
    )
    .bind(tenant_id)
    .fetch_all(conn)
    .await
}

pub async fn member_role(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Option<Role>> {
    sqlx::query_scalar("SELECT role FROM memberships WHERE tenant_id = $1 AND user_id = $2")
        .bind(tenant_id)
        .bind(user_id)
        .fetch_optional(conn)
        .await
}

pub async fn is_member_email(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    email: &str,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM tenant_members WHERE tenant_id = $1 AND email = lower($2))",
    )
    .bind(tenant_id)
    .bind(email)
    .fetch_one(conn)
    .await
}

/// Retira a un miembro y desvincula su ficha de empleado (la ficha y su historial se conservan).
pub async fn remove_member(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE employees SET user_id = NULL WHERE tenant_id = $1 AND user_id = $2")
        .bind(tenant_id)
        .bind(user_id)
        .execute(&mut *conn)
        .await?;
    sqlx::query("DELETE FROM memberships WHERE tenant_id = $1 AND user_id = $2")
        .bind(tenant_id)
        .bind(user_id)
        .execute(conn)
        .await?;
    Ok(())
}

const PENDING: &str = "
    SELECT i.id, i.email::text AS email, i.role, i.employee_id, e.display_name AS employee_name,
           i.expires_at, i.created_at
    FROM invitations i
    LEFT JOIN employees e ON e.tenant_id = i.tenant_id AND e.id = i.employee_id
    WHERE i.tenant_id = $1 AND i.accepted_at IS NULL AND i.revoked_at IS NULL AND i.expires_at > now()";

pub async fn pending(
    conn: &mut PgConnection,
    tenant_id: Uuid,
) -> sqlx::Result<Vec<InvitationResponse>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{PENDING} ORDER BY i.created_at DESC")))
        .bind(tenant_id)
        .fetch_all(conn)
        .await
}

pub async fn find_pending(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<InvitationResponse>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{PENDING} AND i.id = $2")))
        .bind(tenant_id)
        .bind(id)
        .fetch_optional(conn)
        .await
}

pub struct NewInvitation<'a> {
    pub email: &'a str,
    pub role: Role,
    pub employee_id: Option<Uuid>,
    pub token_hash: &'a [u8],
    pub invited_by: Uuid,
    pub expires_at: DateTime<Utc>,
}

pub async fn insert(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    i: NewInvitation<'_>,
) -> sqlx::Result<Uuid> {
    // Una invitación caducada sin aceptar deja de contar como pendiente.
    sqlx::query(
        "UPDATE invitations SET revoked_at = now()
         WHERE tenant_id = $1 AND email = lower($2) AND accepted_at IS NULL AND revoked_at IS NULL
           AND expires_at <= now()",
    )
    .bind(tenant_id)
    .bind(i.email)
    .execute(&mut *conn)
    .await?;
    sqlx::query_scalar(
        "INSERT INTO invitations (tenant_id, email, role, employee_id, token_hash, invited_by, expires_at)
         VALUES ($1, lower(btrim($2)), $3, $4, $5, $6, $7) RETURNING id",
    )
    .bind(tenant_id)
    .bind(i.email)
    .bind(i.role)
    .bind(i.employee_id)
    .bind(i.token_hash)
    .bind(i.invited_by)
    .bind(i.expires_at)
    .fetch_one(conn)
    .await
}

pub async fn revoke(conn: &mut PgConnection, tenant_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE invitations SET revoked_at = now()
         WHERE tenant_id = $1 AND id = $2 AND accepted_at IS NULL AND revoked_at IS NULL",
    )
    .bind(tenant_id)
    .bind(id)
    .execute(conn)
    .await?;
    Ok(r.rows_affected() == 1)
}

pub async fn employee_is_linked(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    employee_id: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT user_id IS NOT NULL FROM employees WHERE tenant_id = $1 AND id = $2")
        .bind(tenant_id)
        .bind(employee_id)
        .fetch_optional(conn)
        .await
        .map(|linked| linked.unwrap_or(false))
}

// --- Aceptar (sin empresa activa) ---------------------------------------------

#[derive(sqlx::FromRow)]
pub struct Valid {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub email: String,
    pub role: Role,
    pub employee_id: Option<Uuid>,
}

/// Invitación vigente por el hash de su token; `FOR UPDATE` evita aceptarla dos veces a la vez.
pub async fn valid_by_token(
    conn: &mut PgConnection,
    token_hash: &[u8],
) -> sqlx::Result<Option<Valid>> {
    sqlx::query_as(
        "SELECT id, tenant_id, email::text AS email, role, employee_id FROM invitations
         WHERE token_hash = $1 AND accepted_at IS NULL AND revoked_at IS NULL AND expires_at > now()
         FOR UPDATE",
    )
    .bind(token_hash)
    .fetch_optional(conn)
    .await
}

pub async fn preview(
    conn: &mut PgConnection,
    token_hash: &[u8],
) -> sqlx::Result<Option<InvitationPreview>> {
    sqlx::query_as(
        "SELECT t.name AS business_name, i.email::text AS email, i.role,
                EXISTS (SELECT 1 FROM users u WHERE u.email = i.email) AS account_exists
         FROM invitations i JOIN tenants t ON t.id = i.tenant_id
         WHERE i.token_hash = $1 AND i.accepted_at IS NULL AND i.revoked_at IS NULL AND i.expires_at > now()",
    )
    .bind(token_hash)
    .fetch_optional(conn)
    .await
}

pub async fn add_membership(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    user_id: Uuid,
    role: Role,
) -> sqlx::Result<()> {
    // Si ya era miembro, se conserva su rol (una invitación nunca rebaja a un propietario).
    sqlx::query(
        "INSERT INTO memberships (tenant_id, user_id, role) VALUES ($1, $2, $3)
         ON CONFLICT (tenant_id, user_id) DO NOTHING",
    )
    .bind(tenant_id)
    .bind(user_id)
    .bind(role)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn link_employee(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    employee_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE employees SET user_id = $3 WHERE tenant_id = $1 AND id = $2 AND user_id IS NULL",
    )
    .bind(tenant_id)
    .bind(employee_id)
    .bind(user_id)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn mark_accepted(conn: &mut PgConnection, tenant_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE invitations SET accepted_at = now() WHERE tenant_id = $1 AND id = $2")
        .bind(tenant_id)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}
