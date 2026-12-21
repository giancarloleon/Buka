//! SQL de bloqueos puntuales. Siempre dentro de `TenantCtx::begin` (RLS).

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use super::dto::TimeBlockResponse;

pub struct NewBlock<'a> {
    pub branch_id: Uuid,
    pub employee_id: Option<Uuid>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub reason: Option<&'a str>,
}

pub async fn insert(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    b: NewBlock<'_>,
) -> sqlx::Result<TimeBlockResponse> {
    sqlx::query_as(
        "INSERT INTO time_blocks (tenant_id, branch_id, employee_id, starts_at, ends_at, reason)
         VALUES ($1, $2, $3, $4, $5, NULLIF(btrim($6), ''))
         RETURNING id, branch_id, employee_id, starts_at, ends_at, reason, created_at",
    )
    .bind(tenant_id)
    .bind(b.branch_id)
    .bind(b.employee_id)
    .bind(b.starts_at)
    .bind(b.ends_at)
    .bind(b.reason)
    .fetch_one(conn)
    .await
}

/// Bloqueos que se solapan con `[from, to)`. Con `employee_id`, incluye también
/// los bloqueos de toda la sucursal de ese empleado.
pub async fn list(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    employee_id: Option<Uuid>,
) -> sqlx::Result<Vec<TimeBlockResponse>> {
    sqlx::query_as(
        "SELECT b.id, b.branch_id, b.employee_id, b.starts_at, b.ends_at, b.reason, b.created_at
         FROM time_blocks b
         WHERE b.tenant_id = $1 AND b.starts_at < $3 AND b.ends_at > $2
           AND ($4::uuid IS NULL
                OR b.employee_id = $4
                OR (b.employee_id IS NULL
                    AND b.branch_id = (SELECT branch_id FROM employees WHERE tenant_id = $1 AND id = $4)))
         ORDER BY b.starts_at, b.id",
    )
    .bind(tenant_id)
    .bind(from)
    .bind(to)
    .bind(employee_id)
    .fetch_all(conn)
    .await
}

pub async fn delete(conn: &mut PgConnection, tenant_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let r = sqlx::query("DELETE FROM time_blocks WHERE tenant_id = $1 AND id = $2")
        .bind(tenant_id)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(r.rows_affected() == 1)
}

/// Sucursal y zona horaria de un empleado de la empresa.
pub async fn employee_branch(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    employee_id: Uuid,
) -> sqlx::Result<Option<(Uuid, String)>> {
    sqlx::query_as(
        "SELECT b.id, b.timezone FROM employees e
         JOIN branches b ON b.tenant_id = e.tenant_id AND b.id = e.branch_id
         WHERE e.tenant_id = $1 AND e.id = $2",
    )
    .bind(tenant_id)
    .bind(employee_id)
    .fetch_optional(conn)
    .await
}

pub async fn branch_timezone(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    branch_id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT timezone FROM branches WHERE tenant_id = $1 AND id = $2")
        .bind(tenant_id)
        .bind(branch_id)
        .fetch_optional(conn)
        .await
}

/// Empleado del bloqueo: `None` si no existe; `Some(None)` si es de toda la sucursal.
pub async fn employee_of(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<Option<Uuid>>> {
    sqlx::query_scalar("SELECT employee_id FROM time_blocks WHERE tenant_id = $1 AND id = $2")
        .bind(tenant_id)
        .bind(id)
        .fetch_optional(conn)
        .await
}
