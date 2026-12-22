//! Indicadores del negocio para el panel: totales, por día, por servicio y por empleado.
//!
//! El rango se pide en **fechas locales** de la sucursal principal; PostgreSQL las
//! convierte a instantes con `AT TIME ZONE`, así que los días de cambio de hora
//! cuentan bien (23 o 25 horas).

use axum::{Json, Router, extract::State, routing::get};
use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use crate::{
    authz::{Permission, TenantCtx},
    error::{AppError, AppResult},
    extract::ApiQuery,
    state::AppState,
};

const MAX_DAYS: i64 = 366;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SummaryQuery {
    /// Primer día (local), incluido.
    #[param(value_type = String, example = "2027-01-01")]
    pub from_date: NaiveDate,
    /// Último día (local), incluido.
    #[param(value_type = String, example = "2027-01-31")]
    pub to_date: NaiveDate,
}

impl SummaryQuery {
    pub fn validate(&self) -> AppResult<()> {
        validate_range(self.from_date, self.to_date, "from_date", "to_date")
    }
}

/// Rango de como mucho [`MAX_DAYS`] días, con `to` ≥ `from` (los nombres son los de los parámetros).
pub fn validate_range(
    from: NaiveDate,
    to: NaiveDate,
    from_name: &str,
    to_name: &str,
) -> AppResult<()> {
    if to < from || to - from >= Duration::days(MAX_DAYS) {
        return Err(AppError::BadRequest(format!(
            "Rango no válido: `{to_name}` debe ser igual o posterior a `{from_name}` y como mucho {MAX_DAYS} días"
        )));
    }
    Ok(())
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct Totals {
    /// Todas las reservas del periodo (cualquier estado).
    pub bookings: i64,
    pub pending: i64,
    pub confirmed: i64,
    pub completed: i64,
    pub cancelled: i64,
    pub no_show: i64,
    /// Ingresos de reservas completadas.
    pub revenue_completed_cents: i64,
    /// Ingresos previstos: pendientes y confirmadas (aún por realizar).
    pub revenue_expected_cents: i64,
    /// Clientes creados en el periodo.
    pub new_customers: i64,
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct DayStat {
    #[schema(value_type = String)]
    pub date: NaiveDate,
    /// Reservas que ocupan agenda (pendientes, confirmadas y completadas).
    pub bookings: i64,
    /// Ingresos de esas reservas (realizados + previstos).
    pub revenue_cents: i64,
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct Breakdown {
    pub id: Uuid,
    pub name: String,
    pub bookings: i64,
    pub revenue_cents: i64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Summary {
    pub timezone: String,
    pub currency: String,
    #[schema(value_type = String)]
    pub from_date: NaiveDate,
    #[schema(value_type = String)]
    pub to_date: NaiveDate,
    pub totals: Totals,
    pub by_day: Vec<DayStat>,
    pub by_service: Vec<Breakdown>,
    pub by_employee: Vec<Breakdown>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/dashboard/summary", get(summary))
}

#[utoipa::path(get, path = "/api/v1/dashboard/summary", tag = "dashboard", params(SummaryQuery),
    responses((status = 200, body = Summary), (status = 400), (status = 403)))]
pub async fn summary(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ApiQuery(q): ApiQuery<SummaryQuery>,
) -> AppResult<Json<Summary>> {
    ctx.require(Permission::ReportsRead)?;
    q.validate()?;
    let mut tx = ctx.begin(&s.db).await?;
    let result = load(&mut tx, ctx.tenant_id, q.from_date, q.to_date).await?;
    tx.commit().await?;
    Ok(Json(result))
}

/// Estados que cuentan como trabajo hecho o por hacer (ocupan agenda y generan ingresos).
pub(crate) const BILLABLE: &str = "('pending', 'confirmed', 'completed')";

/// Condición "`col` cae entre las medianoches locales de `$2` y del día siguiente a `$3`" (zona `$4`).
pub(crate) fn in_local_range(col: &str) -> String {
    format!(
        "{col} >= ($2::date)::timestamp AT TIME ZONE $4 AND {col} < ($3::date + 1)::timestamp AT TIME ZONE $4"
    )
}

async fn load(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
) -> AppResult<Summary> {
    let (timezone, currency) = timezone_and_currency(conn, tenant_id).await?;
    let totals = totals(conn, tenant_id, from, to, &timezone, &currency).await?;

    // Serie diaria completa (los días sin reservas salen a cero).
    let by_day: Vec<DayStat> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT d::date AS date,
                count(b.id) AS bookings,
                COALESCE(sum(b.price_cents) FILTER (WHERE b.currency = $5), 0)::bigint AS revenue_cents
         FROM generate_series($2::date, $3::date, interval '1 day') AS d
         LEFT JOIN bookings b
           ON b.tenant_id = $1 AND b.status IN {BILLABLE}
          AND (b.starts_at AT TIME ZONE $4)::date = d::date
         GROUP BY d ORDER BY d"
    )))
    .bind(tenant_id)
    .bind(from)
    .bind(to)
    .bind(&timezone)
    .bind(&currency)
    .fetch_all(&mut *conn)
    .await?;

    let breakdown = |join: &str, id: &str, name: &str| {
        format!(
            "SELECT x.id, x.{name} AS name, count(*) AS bookings,
                    COALESCE(sum(b.price_cents) FILTER (WHERE b.currency = $5), 0)::bigint AS revenue_cents
             FROM bookings b JOIN {join} x ON x.tenant_id = b.tenant_id AND x.id = b.{id}
             WHERE b.tenant_id = $1 AND b.status IN {BILLABLE} AND {range}
             GROUP BY x.id, x.{name}
             ORDER BY bookings DESC, revenue_cents DESC, x.id
             LIMIT 20",
            range = in_local_range("b.starts_at"),
        )
    };

    let mut lists = Vec::with_capacity(2);
    for (join, id, name) in
        [("services", "service_id", "name"), ("employees", "employee_id", "display_name")]
    {
        let rows: Vec<Breakdown> = sqlx::query_as(sqlx::AssertSqlSafe(breakdown(join, id, name)))
            .bind(tenant_id)
            .bind(from)
            .bind(to)
            .bind(&timezone)
            .bind(&currency)
            .fetch_all(&mut *conn)
            .await?;
        lists.push(rows);
    }
    let by_employee = lists.pop().unwrap_or_default();
    let by_service = lists.pop().unwrap_or_default();

    Ok(Summary {
        timezone,
        currency,
        from_date: from,
        to_date: to,
        totals,
        by_day,
        by_service,
        by_employee,
    })
}

/// Zona de la sucursal principal y moneda de la empresa. Las sumas solo incluyen
/// reservas en la moneda actual (si cambiara, las antiguas no se mezclan).
pub(crate) async fn timezone_and_currency(
    conn: &mut PgConnection,
    tenant_id: Uuid,
) -> AppResult<(String, String)> {
    Ok(sqlx::query_as(
        "SELECT b.timezone, t.currency FROM tenants t
         JOIN LATERAL (SELECT timezone FROM branches WHERE tenant_id = t.id ORDER BY created_at, id LIMIT 1) b ON true
         WHERE t.id = $1",
    )
    .bind(tenant_id)
    .fetch_one(&mut *conn)
    .await?)
}

/// Totales por estado, ingresos y clientes nuevos de un rango de fechas locales.
pub(crate) async fn totals(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
    timezone: &str,
    currency: &str,
) -> AppResult<Totals> {
    Ok(sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT count(*) AS bookings,
                count(*) FILTER (WHERE status = 'pending') AS pending,
                count(*) FILTER (WHERE status = 'confirmed') AS confirmed,
                count(*) FILTER (WHERE status = 'completed') AS completed,
                count(*) FILTER (WHERE status = 'cancelled') AS cancelled,
                count(*) FILTER (WHERE status = 'no_show') AS no_show,
                COALESCE(sum(price_cents) FILTER (WHERE status = 'completed' AND currency = $5), 0)::bigint
                    AS revenue_completed_cents,
                COALESCE(sum(price_cents) FILTER (WHERE status IN ('pending', 'confirmed') AND currency = $5), 0)::bigint
                    AS revenue_expected_cents,
                (SELECT count(*) FROM customers WHERE tenant_id = $1 AND {customers_range}) AS new_customers
         FROM bookings WHERE tenant_id = $1 AND {bookings_range}",
        customers_range = in_local_range("created_at"),
        bookings_range = in_local_range("starts_at"),
    )))
    .bind(tenant_id)
    .bind(from)
    .bind(to)
    .bind(timezone)
    .bind(currency)
    .fetch_one(&mut *conn)
    .await?)
}
