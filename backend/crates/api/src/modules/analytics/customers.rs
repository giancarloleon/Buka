//! F8.2 — Clientes y canal, para un rango de fechas locales (como el resto del panel,
//! en la zona de la sucursal principal; cuenta la fecha de **inicio** de la reserva).
//!
//! - **Clientes activos:** con alguna reserva no cancelada en el rango. Son
//!   **recurrentes** si ya tenían una reserva no cancelada antes del rango, y
//!   **nuevos** si no.
//! - **Mejores clientes:** los 10 con más reservas no canceladas en el rango.
//! - **Canal** de cada reserva: **fija** si pertenece a una serie (F7.4), **online**
//!   si la hizo el cliente en la página pública (sin `created_by`: los usuarios no
//!   se borran nunca) y **panel** en otro caso.

use axum::{Json, extract::State};
use chrono::NaiveDate;
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::{
    authz::{Permission, TenantCtx},
    error::AppResult,
    extract::ApiQuery,
    modules::{
        billing,
        dashboard::{BILLABLE, SummaryQuery, in_local_range},
    },
    state::AppState,
};

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct CustomerCounts {
    /// Clientes con alguna reserva no cancelada en el periodo.
    pub active: i64,
    /// De ellos, los que ya habían reservado antes del periodo.
    pub returning: i64,
    /// De ellos, los que reservan por primera vez (`active - returning`).
    pub new: i64,
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct TopCustomer {
    pub id: Uuid,
    pub name: String,
    /// Reservas no canceladas en el periodo.
    pub bookings: i64,
    /// De ellas, en las que no se presentó.
    pub no_shows: i64,
    /// Ingresos de las pendientes, confirmadas y completadas.
    pub revenue_cents: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    /// Página pública de reservas.
    Online,
    /// Creada por el equipo en el panel.
    Panel,
    /// Parte de una reserva fija semanal.
    Recurring,
}

impl Channel {
    const ALL: [Channel; 3] = [Channel::Online, Channel::Panel, Channel::Recurring];

    fn key(self) -> &'static str {
        match self {
            Channel::Online => "online",
            Channel::Panel => "panel",
            Channel::Recurring => "recurring",
        }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ChannelStat {
    pub channel: Channel,
    /// Todas las reservas del canal (cualquier estado).
    pub bookings: i64,
    pub cancelled: i64,
    pub completed: i64,
    pub no_show: i64,
    /// Ingresos de las pendientes, confirmadas y completadas.
    pub revenue_cents: i64,
}

#[derive(sqlx::FromRow)]
struct ChannelRow {
    channel: String,
    bookings: i64,
    cancelled: i64,
    completed: i64,
    no_show: i64,
    revenue_cents: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CustomersReport {
    pub timezone: String,
    pub currency: String,
    #[schema(value_type = String)]
    pub from_date: NaiveDate,
    #[schema(value_type = String)]
    pub to_date: NaiveDate,
    pub customers: CustomerCounts,
    /// Como mucho 10, de más a menos reservas.
    pub top_customers: Vec<TopCustomer>,
    /// Siempre los tres canales, en este orden: online, panel y fijas.
    pub channels: Vec<ChannelStat>,
}

#[utoipa::path(get, path = "/api/v1/analytics/customers", tag = "analytics", params(SummaryQuery),
    responses((status = 200, body = CustomersReport), (status = 400), (status = 402), (status = 403)))]
pub async fn customers(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ApiQuery(q): ApiQuery<SummaryQuery>,
) -> AppResult<Json<CustomersReport>> {
    ctx.require(Permission::ReportsRead)?;
    q.validate()?;
    let mut tx = ctx.begin(&s.db).await?;
    billing::service::ensure_analytics(&mut tx, ctx.tenant_id).await?;
    let result = load(&mut tx, ctx.tenant_id, q.from_date, q.to_date).await?;
    tx.commit().await?;
    Ok(Json(result))
}

async fn load(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
) -> AppResult<CustomersReport> {
    let (timezone, currency): (String, String) = sqlx::query_as(
        "SELECT b.timezone, t.currency FROM tenants t
         JOIN LATERAL (SELECT timezone FROM branches WHERE tenant_id = t.id ORDER BY created_at, id LIMIT 1) b ON true
         WHERE t.id = $1",
    )
    .bind(tenant_id)
    .fetch_one(&mut *conn)
    .await?;

    // `returning` es palabra reservada en PostgreSQL: va entre comillas.
    // Parámetros comunes: $1 empresa, $2–$3 fechas locales, $4 zona y $5 moneda.
    let customers: CustomerCounts = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "WITH active AS (
             SELECT DISTINCT customer_id FROM bookings
             WHERE tenant_id = $1 AND status <> 'cancelled' AND {range}
         ),
         counted AS (
             SELECT count(*) AS active,
                    count(*) FILTER (WHERE EXISTS (
                        SELECT 1 FROM bookings p
                        WHERE p.tenant_id = $1 AND p.customer_id = a.customer_id
                          AND p.status <> 'cancelled'
                          AND p.starts_at < ($2::date)::timestamp AT TIME ZONE $4
                    )) AS \"returning\"
             FROM active a
         )
         SELECT active, \"returning\", active - \"returning\" AS new FROM counted",
        range = in_local_range("starts_at"),
    )))
    .bind(tenant_id)
    .bind(from)
    .bind(to)
    .bind(&timezone)
    .fetch_one(&mut *conn)
    .await?;

    let top_customers: Vec<TopCustomer> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT c.id, c.full_name AS name, count(*) AS bookings,
                count(*) FILTER (WHERE b.status = 'no_show') AS no_shows,
                COALESCE(sum(b.price_cents) FILTER (WHERE b.status IN {BILLABLE} AND b.currency = $5), 0)::bigint
                    AS revenue_cents
         FROM bookings b JOIN customers c ON c.tenant_id = b.tenant_id AND c.id = b.customer_id
         WHERE b.tenant_id = $1 AND b.status <> 'cancelled' AND {range}
         GROUP BY c.id, c.full_name
         ORDER BY bookings DESC, revenue_cents DESC, c.id
         LIMIT 10",
        range = in_local_range("b.starts_at"),
    )))
    .bind(tenant_id)
    .bind(from)
    .bind(to)
    .bind(&timezone)
    .bind(&currency)
    .fetch_all(&mut *conn)
    .await?;

    let rows: Vec<ChannelRow> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT CASE WHEN series_id IS NOT NULL THEN 'recurring'
                     WHEN created_by IS NULL THEN 'online'
                     ELSE 'panel' END AS channel,
                count(*) AS bookings,
                count(*) FILTER (WHERE status = 'cancelled') AS cancelled,
                count(*) FILTER (WHERE status = 'completed') AS completed,
                count(*) FILTER (WHERE status = 'no_show') AS no_show,
                COALESCE(sum(price_cents) FILTER (WHERE status IN {BILLABLE} AND currency = $5), 0)::bigint
                    AS revenue_cents
         FROM bookings WHERE tenant_id = $1 AND {range}
         GROUP BY 1",
        range = in_local_range("starts_at"),
    )))
    .bind(tenant_id)
    .bind(from)
    .bind(to)
    .bind(&timezone)
    .bind(&currency)
    .fetch_all(&mut *conn)
    .await?;
    let channels = Channel::ALL
        .into_iter()
        .map(|channel| {
            let row = rows.iter().find(|r| r.channel == channel.key());
            ChannelStat {
                channel,
                bookings: row.map_or(0, |r| r.bookings),
                cancelled: row.map_or(0, |r| r.cancelled),
                completed: row.map_or(0, |r| r.completed),
                no_show: row.map_or(0, |r| r.no_show),
                revenue_cents: row.map_or(0, |r| r.revenue_cents),
            }
        })
        .collect();

    Ok(CustomersReport {
        timezone,
        currency,
        from_date: from,
        to_date: to,
        customers,
        top_customers,
        channels,
    })
}
