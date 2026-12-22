//! SQL de las reservas fijas. Siempre dentro de `TenantCtx::begin` (RLS).

use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use super::dto::SeriesResponse;

pub struct NewSeries<'a> {
    pub service_id: Uuid,
    pub employee_id: Uuid,
    pub customer_id: Uuid,
    pub first_date: NaiveDate,
    pub start_time: NaiveTime,
    pub weeks: i32,
    pub notes: Option<&'a str>,
    pub created_by: Uuid,
}

pub async fn insert(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    s: NewSeries<'_>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO booking_series (tenant_id, service_id, employee_id, customer_id, first_date,
                                     start_time, weeks, notes, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, NULLIF(btrim($8), ''), $9) RETURNING id",
    )
    .bind(tenant_id)
    .bind(s.service_id)
    .bind(s.employee_id)
    .bind(s.customer_id)
    .bind(s.first_date)
    .bind(s.start_time)
    .bind(s.weeks)
    .bind(s.notes)
    .bind(s.created_by)
    .fetch_one(conn)
    .await
}

const SELECT: &str = "
    SELECT bs.id, bs.service_id, s.name AS service_name, bs.employee_id, e.display_name AS employee_name,
           bs.customer_id, c.full_name AS customer_name, bs.first_date, bs.start_time, bs.weeks,
           bs.notes, bs.cancelled_at,
           (SELECT count(*) FROM bookings b WHERE b.tenant_id = bs.tenant_id AND b.series_id = bs.id
              AND b.status IN ('pending', 'confirmed') AND b.starts_at > now()) AS upcoming,
           (SELECT min(b.starts_at) FROM bookings b WHERE b.tenant_id = bs.tenant_id AND b.series_id = bs.id
              AND b.status IN ('pending', 'confirmed') AND b.starts_at > now()) AS next_starts_at,
           bs.created_at
    FROM booking_series bs
    JOIN services s ON s.tenant_id = bs.tenant_id AND s.id = bs.service_id
    JOIN employees e ON e.tenant_id = bs.tenant_id AND e.id = bs.employee_id
    JOIN customers c ON c.tenant_id = bs.tenant_id AND c.id = bs.customer_id
    WHERE bs.tenant_id = $1";

/// Series de la empresa (o solo las de un empleado), las activas primero.
pub async fn list(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    employee_id: Option<Uuid>,
) -> sqlx::Result<Vec<SeriesResponse>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} AND ($2::uuid IS NULL OR bs.employee_id = $2)
         ORDER BY bs.cancelled_at IS NOT NULL, bs.created_at DESC LIMIT 200"
    )))
    .bind(tenant_id)
    .bind(employee_id)
    .fetch_all(conn)
    .await
}

pub async fn find(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<SeriesResponse>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} AND bs.id = $2")))
        .bind(tenant_id)
        .bind(id)
        .fetch_optional(conn)
        .await
}

/// Marca la serie como cancelada; `None` si no existe o ya lo estaba.
pub async fn mark_cancelled(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<DateTime<Utc>>> {
    sqlx::query_scalar(
        "UPDATE booking_series SET cancelled_at = now()
         WHERE tenant_id = $1 AND id = $2 AND cancelled_at IS NULL RETURNING cancelled_at",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(conn)
    .await
}

/// Reservas activas futuras de la serie, bloqueadas para cancelarlas.
pub async fn upcoming_for_update(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT id FROM bookings WHERE tenant_id = $1 AND series_id = $2
           AND status IN ('pending', 'confirmed') AND starts_at > now()
         ORDER BY starts_at FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_all(conn)
    .await
}
