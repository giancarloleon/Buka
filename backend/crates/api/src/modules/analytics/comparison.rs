//! F8.3 — Comparación entre dos periodos: los totales del panel y la ocupación del
//! periodo elegido y de otro de referencia. El frontend elige cuál es el anterior
//! (la semana anterior, el mes anterior o los 30 días previos), así que aquí solo
//! se valida que cada rango sea correcto.

use axum::{Json, extract::State};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sqlx::PgConnection;
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::occupancy::{self, Minutes};
use crate::{
    authz::{Permission, TenantCtx},
    error::AppResult,
    extract::ApiQuery,
    modules::{
        billing,
        dashboard::{Totals, timezone_and_currency, totals, validate_range},
    },
    state::AppState,
};

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ComparisonQuery {
    /// Periodo elegido: primer día (local), incluido.
    #[param(value_type = String, example = "2027-02-01")]
    pub from_date: NaiveDate,
    /// Periodo elegido: último día (local), incluido.
    #[param(value_type = String, example = "2027-02-28")]
    pub to_date: NaiveDate,
    /// Periodo de referencia: primer día (local), incluido.
    #[param(value_type = String, example = "2027-01-01")]
    pub previous_from: NaiveDate,
    /// Periodo de referencia: último día (local), incluido.
    #[param(value_type = String, example = "2027-01-31")]
    pub previous_to: NaiveDate,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PeriodStats {
    #[schema(value_type = String)]
    pub from_date: NaiveDate,
    #[schema(value_type = String)]
    pub to_date: NaiveDate,
    /// Los mismos totales que el resumen del panel.
    pub totals: Totals,
    /// Horario abierto y reservado (como el total de la ocupación).
    pub occupancy: Minutes,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Comparison {
    pub currency: String,
    pub current: PeriodStats,
    pub previous: PeriodStats,
}

#[utoipa::path(get, path = "/api/v1/analytics/comparison", tag = "analytics", params(ComparisonQuery),
    responses((status = 200, body = Comparison), (status = 400), (status = 402), (status = 403)))]
pub async fn comparison(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ApiQuery(q): ApiQuery<ComparisonQuery>,
) -> AppResult<Json<Comparison>> {
    ctx.require(Permission::ReportsRead)?;
    validate_range(q.from_date, q.to_date, "from_date", "to_date")?;
    validate_range(q.previous_from, q.previous_to, "previous_from", "previous_to")?;
    let mut tx = ctx.begin(&s.db).await?;
    billing::service::ensure_analytics(&mut tx, ctx.tenant_id).await?;
    let (timezone, currency) = timezone_and_currency(&mut tx, ctx.tenant_id).await?;
    let current =
        period(&mut tx, ctx.tenant_id, q.from_date, q.to_date, &timezone, &currency).await?;
    let previous =
        period(&mut tx, ctx.tenant_id, q.previous_from, q.previous_to, &timezone, &currency)
            .await?;
    tx.commit().await?;
    Ok(Json(Comparison { currency, current, previous }))
}

async fn period(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
    timezone: &str,
    currency: &str,
) -> AppResult<PeriodStats> {
    let totals = totals(conn, tenant_id, from, to, timezone, currency).await?;
    let occupancy = occupancy::load(conn, tenant_id, from, to).await?.totals;
    Ok(PeriodStats { from_date: from, to_date: to, totals, occupancy })
}
