use axum::{Json, extract::State};
use chrono::Utc;

use super::{
    dto::{AvailabilityQuery, AvailabilityResponse},
    service,
};
use crate::{
    authz::{Permission, TenantCtx},
    error::AppResult,
    extract::ApiQuery,
    state::AppState,
};

/// Horas libres para un servicio en un día, combinando a los empleados que lo realizan.
#[utoipa::path(get, path = "/api/v1/availability", tag = "availability", params(AvailabilityQuery),
    responses((status = 200, body = AvailabilityResponse), (status = 422)))]
pub async fn get(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ApiQuery(q): ApiQuery<AvailabilityQuery>,
) -> AppResult<Json<AvailabilityResponse>> {
    ctx.require(Permission::CatalogRead)?;
    let mut tx = ctx.begin(&s.db).await?;
    let result = service::compute(
        &mut tx,
        ctx.tenant_id,
        service::Query {
            service_id: q.service_id,
            date: q.date,
            employee_id: q.employee_id,
            now: Utc::now(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(result))
}
