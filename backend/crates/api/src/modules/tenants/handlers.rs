use axum::{Json, extract::State};

use super::{
    dto::{TenantResponse, UpdateTenantRequest},
    repo,
};
use crate::{
    authz::{Permission, TenantCtx},
    error::AppResult,
    extract::ValidatedJson,
    state::AppState,
};

/// Perfil de la empresa activa del usuario.
#[utoipa::path(
    get,
    path = "/api/v1/tenant",
    tag = "tenants",
    responses(
        (status = 200, body = TenantResponse),
        (status = 401, body = crate::error::ErrorBody),
        (status = 403, body = crate::error::ErrorBody)
    )
)]
pub async fn get_current(
    State(state): State<AppState>,
    ctx: TenantCtx,
) -> AppResult<Json<TenantResponse>> {
    ctx.require(Permission::TenantRead)?;
    let mut tx = ctx.begin(&state.db).await?;
    let tenant = repo::find(&mut tx, ctx.tenant_id).await?;
    tx.commit().await?;
    Ok(Json(tenant))
}

/// Actualiza el perfil de la empresa. Requiere rol owner o admin.
#[utoipa::path(
    patch,
    path = "/api/v1/tenant",
    tag = "tenants",
    request_body = UpdateTenantRequest,
    responses(
        (status = 200, body = TenantResponse),
        (status = 403, body = crate::error::ErrorBody),
        (status = 422, body = crate::error::ErrorBody)
    )
)]
pub async fn update_current(
    State(state): State<AppState>,
    ctx: TenantCtx,
    ValidatedJson(changes): ValidatedJson<UpdateTenantRequest>,
) -> AppResult<Json<TenantResponse>> {
    ctx.require(Permission::TenantUpdate)?;
    let mut tx = ctx.begin(&state.db).await?;
    let tenant = repo::update(&mut tx, ctx.tenant_id, &changes).await?;
    tx.commit().await?;
    tracing::info!(tenant_id = %ctx.tenant_id, user_id = %ctx.user_id, "perfil de empresa actualizado");
    Ok(Json(tenant))
}
