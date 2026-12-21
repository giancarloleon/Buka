//! SQL de sucursales y horario comercial. Siempre dentro de `TenantCtx::begin` (RLS)
//! y filtrando explícitamente por `tenant_id`.

use sqlx::PgConnection;
use uuid::Uuid;

use super::dto::{BranchResponse, CreateBranchRequest, HoursInterval, UpdateBranchRequest};

pub async fn list(conn: &mut PgConnection, tenant_id: Uuid) -> sqlx::Result<Vec<BranchResponse>> {
    sqlx::query_as(
        "SELECT id, name, address, phone, timezone, created_at, updated_at
         FROM branches WHERE tenant_id = $1 ORDER BY created_at, id",
    )
    .bind(tenant_id)
    .fetch_all(conn)
    .await
}

pub async fn find(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<BranchResponse>> {
    sqlx::query_as(
        "SELECT id, name, address, phone, timezone, created_at, updated_at
         FROM branches WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(conn)
    .await
}

pub async fn insert(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    req: &CreateBranchRequest,
) -> sqlx::Result<BranchResponse> {
    sqlx::query_as(
        "INSERT INTO branches (tenant_id, name, address, phone, timezone)
         VALUES ($1, btrim($2), NULLIF(btrim($3), ''), NULLIF(btrim($4), ''),
                 COALESCE($5, (SELECT timezone FROM tenants WHERE id = $1)))
         RETURNING id, name, address, phone, timezone, created_at, updated_at",
    )
    .bind(tenant_id)
    .bind(&req.name)
    .bind(req.address.as_deref())
    .bind(req.phone.as_deref())
    .bind(req.timezone.as_deref())
    .fetch_one(conn)
    .await
}

pub async fn update(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
    req: &UpdateBranchRequest,
) -> sqlx::Result<Option<BranchResponse>> {
    // Campo ausente (NULL) → se mantiene; cadena vacía → se borra.
    sqlx::query_as(
        "UPDATE branches SET
             name = COALESCE(btrim($3), name),
             address = CASE WHEN $4::text IS NULL THEN address ELSE NULLIF(btrim($4), '') END,
             phone = CASE WHEN $5::text IS NULL THEN phone ELSE NULLIF(btrim($5), '') END,
             timezone = COALESCE($6, timezone)
         WHERE tenant_id = $1 AND id = $2
         RETURNING id, name, address, phone, timezone, created_at, updated_at",
    )
    .bind(tenant_id)
    .bind(id)
    .bind(req.name.as_deref())
    .bind(req.address.as_deref())
    .bind(req.phone.as_deref())
    .bind(req.timezone.as_deref())
    .fetch_optional(conn)
    .await
}

pub async fn count(conn: &mut PgConnection, tenant_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM branches WHERE tenant_id = $1")
        .bind(tenant_id)
        .fetch_one(conn)
        .await
}

pub async fn delete(conn: &mut PgConnection, tenant_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query("DELETE FROM branches WHERE tenant_id = $1 AND id = $2")
        .bind(tenant_id)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn hours(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    branch_id: Uuid,
) -> sqlx::Result<Vec<HoursInterval>> {
    sqlx::query_as(
        "SELECT weekday, opens_at, closes_at FROM business_hours
         WHERE tenant_id = $1 AND branch_id = $2 ORDER BY weekday, opens_at",
    )
    .bind(tenant_id)
    .bind(branch_id)
    .fetch_all(conn)
    .await
}

/// Sustituye el horario completo (borrar + insertar en la misma transacción).
pub async fn replace_hours(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    branch_id: Uuid,
    intervals: &[HoursInterval],
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM business_hours WHERE tenant_id = $1 AND branch_id = $2")
        .bind(tenant_id)
        .bind(branch_id)
        .execute(&mut *conn)
        .await?;

    let weekdays: Vec<i16> = intervals.iter().map(|i| i.weekday).collect();
    let opens: Vec<chrono::NaiveTime> = intervals.iter().map(|i| i.opens_at).collect();
    let closes: Vec<chrono::NaiveTime> = intervals.iter().map(|i| i.closes_at).collect();
    sqlx::query(
        "INSERT INTO business_hours (tenant_id, branch_id, weekday, opens_at, closes_at)
         SELECT $1, $2, w, o, c FROM unnest($3::smallint[], $4::time[], $5::time[]) AS t(w, o, c)",
    )
    .bind(tenant_id)
    .bind(branch_id)
    .bind(weekdays)
    .bind(opens)
    .bind(closes)
    .execute(conn)
    .await?;
    Ok(())
}
