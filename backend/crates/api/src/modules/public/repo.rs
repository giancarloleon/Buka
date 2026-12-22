//! SQL de la página pública. La empresa se resuelve por su slug; todo lo demás
//! va dentro de una transacción con RLS para esa empresa.

use chrono::Utc;
use sqlx::PgConnection;
use uuid::Uuid;

use super::dto::{OpeningWindow, PublicBookingView, PublicBusiness, PublicEmployee, PublicService};

/// Empresa publicada con ese slug. Hasta que el propietario verifica su email,
/// la página no se publica (responde igual que un slug que no existe).
pub async fn tenant_id_by_slug(conn: &mut PgConnection, slug: &str) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "SELECT t.id FROM tenants t
         WHERE t.slug = $1
           AND EXISTS (SELECT 1 FROM memberships m JOIN users u ON u.id = m.user_id
                       WHERE m.tenant_id = t.id AND m.role = 'owner' AND u.email_verified_at IS NOT NULL)",
    )
        .bind(slug.trim().to_lowercase())
        .fetch_optional(conn)
        .await
}

pub async fn business(conn: &mut PgConnection, tenant_id: Uuid) -> sqlx::Result<PublicBusiness> {
    // Datos de contacto de la sucursal principal (el MVP muestra una).
    sqlx::query_as(
        "SELECT t.name, t.slug, t.business_type, t.timezone, t.currency, t.max_advance_days,
                b.address, b.phone, t.max_public_slots
         FROM tenants t
         LEFT JOIN LATERAL (
             SELECT address, phone FROM branches WHERE tenant_id = t.id ORDER BY created_at, id LIMIT 1
         ) b ON true
         WHERE t.id = $1",
    )
    .bind(tenant_id)
    .fetch_one(conn)
    .await
}

/// Horario semanal de la sucursal principal (la misma que da la dirección y el teléfono).
pub async fn opening_hours(
    conn: &mut PgConnection,
    tenant_id: Uuid,
) -> sqlx::Result<Vec<OpeningWindow>> {
    sqlx::query_as(
        "SELECT h.weekday, h.opens_at, h.closes_at FROM business_hours h
         WHERE h.tenant_id = $1 AND h.branch_id = (
             SELECT id FROM branches WHERE tenant_id = $1 ORDER BY created_at, id LIMIT 1)
         ORDER BY h.weekday, h.opens_at",
    )
    .bind(tenant_id)
    .fetch_all(conn)
    .await
}

pub async fn services(
    conn: &mut PgConnection,
    tenant_id: Uuid,
) -> sqlx::Result<Vec<PublicService>> {
    sqlx::query_as(
        "SELECT s.id, s.name, s.description, s.price_cents,
                LEAST(s.price_cents, (SELECT min(r.price_cents) FROM service_rates r
                                      WHERE r.tenant_id = s.tenant_id AND r.service_id = s.id))
                    AS min_price_cents,
                GREATEST(s.price_cents, (SELECT max(r.price_cents) FROM service_rates r
                                         WHERE r.tenant_id = s.tenant_id AND r.service_id = s.id))
                    AS max_price_cents,
                s.duration_minutes,
                array_agg(e.id ORDER BY e.id) AS employee_ids
         FROM services s
         JOIN employee_services es ON es.tenant_id = s.tenant_id AND es.service_id = s.id
         JOIN employees e ON e.tenant_id = es.tenant_id AND e.id = es.employee_id AND e.is_active
         WHERE s.tenant_id = $1 AND s.is_active
         GROUP BY s.id
         ORDER BY lower(s.name), s.id",
    )
    .bind(tenant_id)
    .fetch_all(conn)
    .await
}

pub async fn employees(
    conn: &mut PgConnection,
    tenant_id: Uuid,
) -> sqlx::Result<Vec<PublicEmployee>> {
    sqlx::query_as(
        "SELECT DISTINCT e.id, e.display_name, lower(e.display_name) AS sort_key
         FROM employees e
         JOIN employee_services es ON es.tenant_id = e.tenant_id AND es.employee_id = e.id
         JOIN services s ON s.tenant_id = es.tenant_id AND s.id = es.service_id AND s.is_active
         WHERE e.tenant_id = $1 AND e.is_active
         ORDER BY sort_key, e.id",
    )
    .bind(tenant_id)
    .fetch_all(conn)
    .await
}

const VIEW: &str = "
    SELECT b.id, b.status, b.service_id, b.employee_id, b.starts_at, b.ends_at, br.timezone,
           t.name AS business_name, s.name AS service_name, e.display_name AS employee_name,
           c.full_name AS customer_name, b.price_cents, b.currency, b.customer_reschedules,
           t.customer_change_min_hours, t.customer_max_reschedules
    FROM bookings b
    JOIN tenants t ON t.id = b.tenant_id
    JOIN branches br ON br.tenant_id = b.tenant_id AND br.id = b.branch_id
    JOIN services s ON s.tenant_id = b.tenant_id AND s.id = b.service_id
    JOIN employees e ON e.tenant_id = b.tenant_id AND e.id = b.employee_id
    JOIN customers c ON c.tenant_id = b.tenant_id AND c.id = b.customer_id
    WHERE b.tenant_id = $1 AND b.id = $2";

pub async fn view(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
) -> sqlx::Result<Option<PublicBookingView>> {
    let view: Option<PublicBookingView> =
        sqlx::query_as(VIEW).bind(tenant_id).bind(id).fetch_optional(conn).await?;
    Ok(view.map(|v| v.with_permissions(Utc::now())))
}

/// La reserva solo se muestra con uno de sus tokens. Token incorrecto = "no existe".
pub async fn view_with_token(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
    token_hash: &[u8],
) -> sqlx::Result<Option<PublicBookingView>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{VIEW} AND EXISTS (SELECT 1 FROM booking_links l
                            WHERE l.token_hash = $3 AND l.tenant_id = b.tenant_id AND l.booking_id = b.id)"
    )))
        .bind(tenant_id)
        .bind(id)
        .bind(token_hash)
        .fetch_optional(conn)
        .await
        .map(|v: Option<PublicBookingView>| v.map(|v| v.with_permissions(Utc::now())))
}
