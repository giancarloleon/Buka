//! SQL de notificaciones y enlaces de gestión.
//!
//! Encolar y preparar mensajes corre siempre en una transacción con RLS de la
//! empresa. Solo dos consultas del proceso en segundo plano (`claim_due` y
//! `due_reminders`) recorren todas las empresas: devuelven identificadores y el
//! trabajo con cada uno se hace después en la transacción de su empresa.

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::Kind;
use super::templates::SeriesInfo;
use crate::modules::{bookings::domain::BookingStatus, tenants::domain::BusinessType};

// --- Enlaces "gestionar mi reserva" ------------------------------------------------

pub async fn insert_link(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    booking_id: Uuid,
    token_hash: &[u8],
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO booking_links (token_hash, tenant_id, booking_id) VALUES ($1, $2, $3)",
    )
    .bind(token_hash)
    .bind(tenant_id)
    .bind(booking_id)
    .execute(conn)
    .await?;
    Ok(())
}

// --- Encolar -------------------------------------------------------------------

/// Aviso al cliente de la reserva, solo si tiene email.
pub async fn enqueue_customer(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    booking_id: Uuid,
    kind: Kind,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO notifications (tenant_id, booking_id, kind)
         SELECT b.tenant_id, b.id, $3
         FROM bookings b JOIN customers c ON c.tenant_id = b.tenant_id AND c.id = b.customer_id
         WHERE b.tenant_id = $1 AND b.id = $2 AND c.email IS NOT NULL",
    )
    .bind(tenant_id)
    .bind(booking_id)
    .bind(kind)
    .execute(conn)
    .await?;
    Ok(())
}

/// Aviso al equipo: propietario, administradores y el empleado de la cita (si
/// tiene cuenta). Nada si la empresa desactivó los avisos al equipo.
pub async fn enqueue_team(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    booking_id: Uuid,
    kind: Kind,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO notifications (tenant_id, booking_id, kind, recipient_user_id)
         SELECT $1, $2, $3, r.user_id
         FROM (
             SELECT m.user_id FROM memberships m
             WHERE m.tenant_id = $1 AND m.role IN ('owner', 'admin')
             UNION
             SELECT e.user_id FROM bookings b
             JOIN employees e ON e.tenant_id = b.tenant_id AND e.id = b.employee_id
             WHERE b.tenant_id = $1 AND b.id = $2 AND e.user_id IS NOT NULL
         ) r
         WHERE (SELECT notify_team FROM tenants WHERE id = $1)",
    )
    .bind(tenant_id)
    .bind(booking_id)
    .bind(kind)
    .execute(conn)
    .await?;
    Ok(())
}

// --- Recordatorios ---------------------------------------------------------------

/// Si la cita empieza antes de que tocara el recordatorio (reserva o cambio de
/// última hora), se da por gestionado: el correo de la reserva ya informa.
pub async fn skip_reminder_if_due(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    booking_id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE bookings b SET reminder_sent_for = b.starts_at
         FROM tenants t
         WHERE t.id = b.tenant_id AND b.tenant_id = $1 AND b.id = $2
           AND b.starts_at <= now() + make_interval(hours => t.reminder_hours_before)",
    )
    .bind(tenant_id)
    .bind(booking_id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Reservas activas (de todas las empresas) cuyo recordatorio toca ya.
pub async fn due_reminders(pool: &PgPool, limit: i64) -> sqlx::Result<Vec<(Uuid, Uuid)>> {
    sqlx::query_as(
        "SELECT b.tenant_id, b.id FROM bookings b
         JOIN tenants t ON t.id = b.tenant_id
         WHERE t.reminders_enabled
           -- Los recordatorios son de Pro (`billing::domain::Plan::limits`): un Pro
           -- vigente es `plan = 'pro'` sin fin o con el fin aún por llegar.
           AND EXISTS (SELECT 1 FROM subscriptions s
                       WHERE s.tenant_id = t.id AND s.plan = 'pro'
                         AND (s.pro_until IS NULL OR s.pro_until > now()))
           AND b.status IN ('pending', 'confirmed')
           AND b.starts_at > now()
           AND b.starts_at <= now() + make_interval(hours => t.reminder_hours_before)
           AND b.reminder_sent_for IS DISTINCT FROM b.starts_at
         ORDER BY b.starts_at
         LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await
}

/// Marca el recordatorio de la hora actual como gestionado. Devuelve `false` si
/// otro proceso ya lo hizo o la reserva dejó de estar activa.
pub async fn claim_reminder(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    booking_id: Uuid,
) -> sqlx::Result<bool> {
    let r = sqlx::query(
        "UPDATE bookings SET reminder_sent_for = starts_at
         WHERE tenant_id = $1 AND id = $2 AND status IN ('pending', 'confirmed')
           AND starts_at > now() AND reminder_sent_for IS DISTINCT FROM starts_at",
    )
    .bind(tenant_id)
    .bind(booking_id)
    .execute(conn)
    .await?;
    Ok(r.rows_affected() == 1)
}

// --- Entrega ----------------------------------------------------------------------

/// Plazo que tiene un proceso para entregar lo que reclama; si muere a mitad,
/// otro lo reintenta pasado este tiempo.
const LEASE_MINUTES: i32 = 10;

#[derive(Debug, sqlx::FromRow)]
pub struct Claimed {
    pub id: Uuid,
    pub tenant_id: Uuid,
    /// `None` en los avisos del plan (`Kind::is_plan`).
    pub booking_id: Option<Uuid>,
    pub kind: Kind,
    pub recipient_user_id: Option<Uuid>,
    pub attempts: i32,
}

/// Reclama notificaciones pendientes (de todas las empresas). `SKIP LOCKED`
/// permite varias réplicas sin que dos envíen la misma.
pub async fn claim_due(pool: &PgPool, limit: i64) -> sqlx::Result<Vec<Claimed>> {
    sqlx::query_as(
        "WITH due AS (
             SELECT id FROM notifications
             WHERE status = 'pending' AND next_attempt_at <= now()
             ORDER BY next_attempt_at
             LIMIT $1
             FOR UPDATE SKIP LOCKED
         )
         UPDATE notifications n
         SET attempts = n.attempts + 1, next_attempt_at = now() + make_interval(mins => $2)
         FROM due WHERE n.id = due.id
         RETURNING n.id, n.tenant_id, n.booking_id, n.kind, n.recipient_user_id, n.attempts",
    )
    .bind(limit)
    .bind(LEASE_MINUTES)
    .fetch_all(pool)
    .await
}

/// Datos de la reserva para redactar el correo, leídos en el momento de enviarlo.
#[derive(Debug, sqlx::FromRow)]
pub struct BookingInfo {
    pub status: BookingStatus,
    pub business_type: BusinessType,
    pub starts_at: DateTime<Utc>,
    pub timezone: String,
    pub business_name: String,
    pub slug: String,
    pub service_name: String,
    pub employee_name: String,
    pub customer_name: String,
    pub customer_email: Option<String>,
    pub customer_phone: Option<String>,
}

pub async fn booking_info(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    booking_id: Uuid,
) -> sqlx::Result<Option<BookingInfo>> {
    sqlx::query_as(
        "SELECT b.status, t.business_type, b.starts_at, br.timezone, t.name AS business_name, t.slug,
                s.name AS service_name, e.display_name AS employee_name,
                c.full_name AS customer_name, c.email::text AS customer_email, c.phone AS customer_phone
         FROM bookings b
         JOIN tenants t ON t.id = b.tenant_id
         JOIN branches br ON br.tenant_id = b.tenant_id AND br.id = b.branch_id
         JOIN services s ON s.tenant_id = b.tenant_id AND s.id = b.service_id
         JOIN employees e ON e.tenant_id = b.tenant_id AND e.id = b.employee_id
         JOIN customers c ON c.tenant_id = b.tenant_id AND c.id = b.customer_id
         WHERE b.tenant_id = $1 AND b.id = $2",
    )
    .bind(tenant_id)
    .bind(booking_id)
    .fetch_optional(conn)
    .await
}

/// Reserva fija de la reserva `booking_id`, con sus fechas: las activas si se creó; las
/// anuladas al cancelarla (las que empezaban después de la cancelación).
pub async fn series_info(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    booking_id: Uuid,
    cancelled: bool,
) -> sqlx::Result<Option<SeriesInfo>> {
    type Row = (Uuid, String, BusinessType, String, String, String, String);
    let row: Option<Row> = sqlx::query_as(
        "SELECT bs.id, t.name, t.business_type, c.full_name, s.name, e.display_name, br.timezone
         FROM bookings b
         JOIN booking_series bs ON bs.tenant_id = b.tenant_id AND bs.id = b.series_id
         JOIN tenants t ON t.id = b.tenant_id
         JOIN customers c ON c.tenant_id = bs.tenant_id AND c.id = bs.customer_id
         JOIN services s ON s.tenant_id = bs.tenant_id AND s.id = bs.service_id
         JOIN employees e ON e.tenant_id = bs.tenant_id AND e.id = bs.employee_id
         JOIN branches br ON br.tenant_id = b.tenant_id AND br.id = b.branch_id
         WHERE b.tenant_id = $1 AND b.id = $2",
    )
    .bind(tenant_id)
    .bind(booking_id)
    .fetch_optional(&mut *conn)
    .await?;
    let Some((
        series_id,
        business_name,
        business_type,
        customer_name,
        service_name,
        employee_name,
        timezone,
    )) = row
    else {
        return Ok(None);
    };
    let dates = sqlx::query_scalar(
        "SELECT b.starts_at FROM bookings b
         JOIN booking_series bs ON bs.tenant_id = b.tenant_id AND bs.id = b.series_id
         WHERE b.tenant_id = $1 AND b.series_id = $2
           AND CASE WHEN $3 THEN b.status = 'cancelled' AND b.starts_at > bs.cancelled_at
                    ELSE b.status IN ('pending', 'confirmed') END
         ORDER BY b.starts_at",
    )
    .bind(tenant_id)
    .bind(series_id)
    .bind(cancelled)
    .fetch_all(conn)
    .await?;
    Ok(Some(SeriesInfo {
        business_name,
        business_type,
        customer_name,
        service_name,
        employee_name,
        timezone,
        dates,
    }))
}

/// Email de un miembro actual del equipo (vista `tenant_members`, limitada a la empresa).
pub async fn member_email(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    user_id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar("SELECT email FROM tenant_members WHERE tenant_id = $1 AND user_id = $2")
        .bind(tenant_id)
        .bind(user_id)
        .fetch_optional(conn)
        .await
}

pub async fn mark_sent(conn: &mut PgConnection, tenant_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE notifications SET status = 'sent', sent_at = now(), last_error = NULL
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Ya no tiene sentido enviarla (reserva cancelada, cliente sin email, miembro retirado…).
pub async fn mark_skipped(conn: &mut PgConnection, tenant_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE notifications SET status = 'skipped' WHERE tenant_id = $1 AND id = $2")
        .bind(tenant_id)
        .bind(id)
        .execute(conn)
        .await?;
    Ok(())
}

/// Fallo de envío: se reintenta más tarde o, agotados los intentos, queda como fallida.
pub async fn mark_failed(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
    error: &str,
    retry_in_minutes: Option<i32>,
) -> sqlx::Result<()> {
    let error: String = error.chars().take(300).collect();
    sqlx::query(
        "UPDATE notifications SET
             last_error = $3,
             status = CASE WHEN $4::int IS NULL THEN 'failed' ELSE 'pending' END,
             next_attempt_at = CASE WHEN $4::int IS NULL THEN next_attempt_at
                                    ELSE now() + make_interval(mins => $4) END
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .bind(error)
    .bind(retry_in_minutes)
    .execute(conn)
    .await?;
    Ok(())
}
