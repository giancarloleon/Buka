use axum::{Json, extract::State};
use chrono::Utc;

use super::{
    domain::Plan,
    dto::{BillingResponse, Price, Usage},
    repo, service,
};
use crate::{
    authz::{Permission, TenantCtx},
    error::AppResult,
    state::AppState,
};

/// Plan, prueba y uso de la empresa activa. Solo propietario y administradores.
#[utoipa::path(
    get,
    path = "/api/v1/billing",
    tag = "billing",
    responses(
        (status = 200, body = BillingResponse),
        (status = 401, body = crate::error::ErrorBody),
        (status = 403, body = crate::error::ErrorBody)
    )
)]
pub async fn get(State(s): State<AppState>, ctx: TenantCtx) -> AppResult<Json<BillingResponse>> {
    ctx.require(Permission::BillingRead)?;
    let now = Utc::now();
    let mut tx = ctx.begin(&s.db).await?;
    let sub = service::subscription(&mut tx, ctx.tenant_id).await?;
    let usage = Usage {
        active_employees: repo::active_employees(&mut tx, ctx.tenant_id).await?,
        bookings_this_month: repo::bookings_this_month(&mut tx, ctx.tenant_id).await?,
    };
    tx.commit().await?;

    let billing = &s.config.billing;
    Ok(Json(BillingResponse {
        plan: sub.effective_plan(now),
        status: sub.status(now),
        pro_until: sub.pro_until,
        trial_days_left: sub.trial_days_left(now),
        limits: sub.effective_plan(now).limits(),
        free_limits: Plan::Free.limits(),
        pro_limits: Plan::Pro.limits(),
        usage,
        pro_price: Price {
            amount_cents: billing.pro_price_cents,
            currency: billing.currency.clone(),
        },
        payment_instructions: billing.payment_instructions.clone(),
    }))
}
