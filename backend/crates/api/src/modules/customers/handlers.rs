use axum::{Json, extract::State, http::StatusCode};

use super::{
    dto::{CreateCustomerRequest, CustomerResponse, ListCustomersQuery, UpdateCustomerRequest},
    repo,
};
use crate::{
    authz::{Permission, TenantCtx},
    error::{AppError, AppResult},
    extract::{ApiQuery, IdPath, ValidatedJson},
    state::AppState,
};

#[utoipa::path(get, path = "/api/v1/customers", tag = "customers", params(ListCustomersQuery),
    responses((status = 200, body = [CustomerResponse])))]
pub async fn list(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ApiQuery(q): ApiQuery<ListCustomersQuery>,
) -> AppResult<Json<Vec<CustomerResponse>>> {
    ctx.require(Permission::BookingsRead)?;
    let mut tx = ctx.begin(&s.db).await?;
    let customers = repo::list(&mut tx, ctx.tenant_id, q.q.as_deref()).await?;
    tx.commit().await?;
    Ok(Json(customers))
}

#[utoipa::path(post, path = "/api/v1/customers", tag = "customers", request_body = CreateCustomerRequest,
    responses((status = 201, body = CustomerResponse), (status = 403), (status = 422)))]
pub async fn create(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ValidatedJson(req): ValidatedJson<CreateCustomerRequest>,
) -> AppResult<(StatusCode, Json<CustomerResponse>)> {
    ctx.require(Permission::BookingsWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    let id = repo::insert(&mut tx, ctx.tenant_id, &req).await?;
    let customer = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(customer)))
}

#[utoipa::path(get, path = "/api/v1/customers/{id}", tag = "customers",
    responses((status = 200, body = CustomerResponse), (status = 404)))]
pub async fn get(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
) -> AppResult<Json<CustomerResponse>> {
    ctx.require(Permission::BookingsRead)?;
    let mut tx = ctx.begin(&s.db).await?;
    let customer = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(customer))
}

#[utoipa::path(patch, path = "/api/v1/customers/{id}", tag = "customers", request_body = UpdateCustomerRequest,
    responses((status = 200, body = CustomerResponse), (status = 403), (status = 404), (status = 422)))]
pub async fn update(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
    ValidatedJson(req): ValidatedJson<UpdateCustomerRequest>,
) -> AppResult<Json<CustomerResponse>> {
    ctx.require(Permission::BookingsWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    if !repo::update(&mut tx, ctx.tenant_id, id, &req).await? {
        return Err(AppError::NotFound);
    }
    let customer = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(customer))
}
