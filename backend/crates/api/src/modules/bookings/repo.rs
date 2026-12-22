//! SQL de reservas. Siempre dentro de `TenantCtx::begin` (RLS).

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{domain::BookingStatus, dto::BookingResponse};

/// Reserva con los nombres de servicio, empleado y cliente.
const SELECT: &str = "
    SELECT b.id, b.status, b.starts_at, b.ends_at, b.branch_id, br.timezone,
           b.service_id, s.name AS service_name,
           b.employee_id, e.display_name AS employee_name,
           b.customer_id, c.full_name AS customer_name, c.phone AS customer_phone,
           c.email::text AS customer_email,
           b.price_cents, b.currency, b.notes, b.cancellation_reason, b.cancelled_at,
           b.series_id, b.created_at, b.updated_at
    FROM bookings b
    JOIN branches br ON br.tenant_id = b.tenant_id AND br.id = b.branch_id
    JOIN services s ON s.tenant_id = b.tenant_id AND s.id = b.service_id
    JOIN employees e ON e.tenant_id = b.tenant_id AND e.id = b.employee_id
    JOIN customers c ON c.tenant_id = b.tenant_id AND c.id = b.customer_id
    WHERE b.tenant_id = $1";

pub async fn find(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<BookingResponse>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{SELECT} AND b.id = $2")))
        .bind(tenant_id)
        .bind(id)
        .fetch_optional(conn)
        .await
}

pub struct ListFilter {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub employee_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    pub status: Option<BookingStatus>,
}

pub async fn list(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    f: &ListFilter,
) -> sqlx::Result<Vec<BookingResponse>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{SELECT} AND b.starts_at < $3 AND b.ends_at > $2
           AND ($4::uuid IS NULL OR b.employee_id = $4)
           AND ($5::uuid IS NULL OR b.customer_id = $5)
           AND ($6::text IS NULL OR b.status = $6)
         ORDER BY b.starts_at, b.id
         LIMIT 1000"
    )))
    .bind(tenant_id)
    .bind(f.from)
    .bind(f.to)
    .bind(f.employee_id)
    .bind(f.customer_id)
    .bind(f.status)
    .fetch_all(conn)
    .await
}

pub struct NewBooking<'a> {
    pub branch_id: Uuid,
    pub employee_id: Uuid,
    pub service_id: Uuid,
    pub customer_id: Uuid,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub occupied_until: DateTime<Utc>,
    pub status: BookingStatus,
    pub price_cents: i64,
    pub currency: &'a str,
    pub notes: Option<&'a str>,
    /// Usuario del panel que la crea; `None` si la hizo el cliente en la página pública.
    pub created_by: Option<Uuid>,
    /// Reserva fija a la que pertenece (F7.4).
    pub series_id: Option<Uuid>,
}

pub async fn insert(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    b: NewBooking<'_>,
) -> sqlx::Result<Uuid> {
    sqlx::query_scalar(
        "INSERT INTO bookings (tenant_id, branch_id, employee_id, service_id, customer_id, starts_at, ends_at,
                               occupied_until, status, price_cents, currency, notes, created_by, series_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, NULLIF(btrim($12), ''), $13, $14)
         RETURNING id",
    )
    .bind(tenant_id)
    .bind(b.branch_id)
    .bind(b.employee_id)
    .bind(b.service_id)
    .bind(b.customer_id)
    .bind(b.starts_at)
    .bind(b.ends_at)
    .bind(b.occupied_until)
    .bind(b.status)
    .bind(b.price_cents)
    .bind(b.currency)
    .bind(b.notes)
    .bind(b.created_by)
    .bind(b.series_id)
    .fetch_one(conn)
    .await
}

/// Estado, servicio y hora actuales; `FOR UPDATE` serializa cambios simultáneos
/// sobre la misma reserva.
#[derive(sqlx::FromRow)]
pub struct Current {
    pub status: BookingStatus,
    pub service_id: Uuid,
    pub employee_id: Uuid,
    pub starts_at: DateTime<Utc>,
    /// Veces que el cliente la ha reprogramado.
    pub customer_reschedules: i32,
}

pub async fn lock(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<Current>> {
    sqlx::query_as(
        "SELECT status, service_id, employee_id, starts_at, customer_reschedules FROM bookings
         WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(conn)
    .await
}

pub async fn set_status(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
    status: BookingStatus,
    reason: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE bookings SET
             status = $3,
             cancellation_reason = CASE WHEN $3 = 'cancelled' THEN NULLIF(btrim($4), '') ELSE cancellation_reason END,
             cancelled_at = CASE WHEN $3 = 'cancelled' THEN now() ELSE cancelled_at END
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .bind(status)
    .bind(reason)
    .execute(conn)
    .await?;
    Ok(())
}

/// Mueve la reserva. La duración y la limpieza se conservan (son las del momento de reservar).
pub async fn reschedule(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
    employee_id: Uuid,
    branch_id: Uuid,
    starts_at: DateTime<Utc>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE bookings SET
             employee_id = $3,
             branch_id = $4,
             ends_at = $5 + (ends_at - starts_at),
             occupied_until = $5 + (occupied_until - starts_at),
             starts_at = $5
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .bind(employee_id)
    .bind(branch_id)
    .bind(starts_at)
    .execute(conn)
    .await?;
    Ok(())
}

/// Empleado de la reserva (para comprobar el alcance de quien la pide).
pub async fn employee_of(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT employee_id FROM bookings WHERE tenant_id = $1 AND id = $2")
        .bind(tenant_id)
        .bind(id)
        .fetch_optional(conn)
        .await
}

/// Cuenta una reprogramación del cliente y deja la reserva en `status`.
pub async fn record_customer_reschedule(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
    status: BookingStatus,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE bookings SET customer_reschedules = customer_reschedules + 1, status = $3
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .bind(status)
    .execute(conn)
    .await?;
    Ok(())
}
