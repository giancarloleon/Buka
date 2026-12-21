//! SQL de servicios. Siempre dentro de `TenantCtx::begin` (RLS) y filtrando por `tenant_id`.

use sqlx::PgConnection;
use uuid::Uuid;

use super::dto::{CreateServiceRequest, ServiceResponse, UpdateServiceRequest};

/// SELECT común: el servicio con la lista de empleados que lo ofrecen.
const SELECT: &str = "
    SELECT s.id, s.name, s.description, s.price_cents, s.duration_minutes, s.buffer_minutes,
           s.is_active, s.created_at, s.updated_at,
           COALESCE(array_agg(es.employee_id ORDER BY es.employee_id)
                    FILTER (WHERE es.employee_id IS NOT NULL), '{}') AS employee_ids
    FROM services s
    LEFT JOIN employee_services es ON es.tenant_id = s.tenant_id AND es.service_id = s.id
    WHERE s.tenant_id = $1";

pub async fn list(conn: &mut PgConnection, tenant_id: Uuid) -> sqlx::Result<Vec<ServiceResponse>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} GROUP BY s.id ORDER BY lower(s.name), s.id"
    )))
    .bind(tenant_id)
    .fetch_all(conn)
    .await
}

pub async fn find(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<ServiceResponse>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} AND s.id = $2 GROUP BY s.id")))
        .bind(tenant_id)
        .bind(id)
        .fetch_optional(conn)
        .await
}

pub async fn insert(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    req: &CreateServiceRequest,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO services (tenant_id, name, description, price_cents, duration_minutes, buffer_minutes, is_active)
         VALUES ($1, btrim($2), NULLIF(btrim($3), ''), $4, $5, $6, $7)
         RETURNING id",
    )
    .bind(tenant_id)
    .bind(&req.name)
    .bind(req.description.as_deref())
    .bind(req.price_cents)
    .bind(req.duration_minutes)
    .bind(req.buffer_minutes)
    .bind(req.is_active)
    .fetch_one(conn)
    .await
}

/// Devuelve `false` si el servicio no existe en esta empresa.
pub async fn update(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
    req: &UpdateServiceRequest,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "UPDATE services SET
             name = COALESCE(btrim($3), name),
             description = CASE WHEN $4::text IS NULL THEN description ELSE NULLIF(btrim($4), '') END,
             price_cents = COALESCE($5, price_cents),
             duration_minutes = COALESCE($6, duration_minutes),
             buffer_minutes = COALESCE($7, buffer_minutes),
             is_active = COALESCE($8, is_active)
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .bind(req.name.as_deref())
    .bind(req.description.as_deref())
    .bind(req.price_cents)
    .bind(req.duration_minutes)
    .bind(req.buffer_minutes)
    .bind(req.is_active)
    .execute(conn)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn delete(conn: &mut PgConnection, tenant_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query("DELETE FROM services WHERE tenant_id = $1 AND id = $2")
        .bind(tenant_id)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(result.rows_affected() == 1)
}
