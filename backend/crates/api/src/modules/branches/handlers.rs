use axum::{Json, extract::State, http::StatusCode};

use super::{
    domain::{Interval, validate_week},
    dto::{BranchResponse, BusinessHours, CreateBranchRequest, UpdateBranchRequest},
    repo,
};
use crate::{
    authz::{Permission, TenantCtx},
    error::{AppError, AppResult, is_exclusion_violation, is_foreign_key_violation},
    extract::{IdPath, ValidatedJson},
    state::AppState,
};

#[utoipa::path(get, path = "/api/v1/branches", tag = "branches",
    responses((status = 200, body = [BranchResponse])))]
pub async fn list(
    State(s): State<AppState>,
    ctx: TenantCtx,
) -> AppResult<Json<Vec<BranchResponse>>> {
    ctx.require(Permission::CatalogRead)?;
    let mut tx = ctx.begin(&s.db).await?;
    let branches = repo::list(&mut tx, ctx.tenant_id).await?;
    tx.commit().await?;
    Ok(Json(branches))
}

#[utoipa::path(post, path = "/api/v1/branches", tag = "branches", request_body = CreateBranchRequest,
    responses((status = 201, body = BranchResponse), (status = 403), (status = 422)))]
pub async fn create(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ValidatedJson(req): ValidatedJson<CreateBranchRequest>,
) -> AppResult<(StatusCode, Json<BranchResponse>)> {
    ctx.require(Permission::CatalogWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    let branch = repo::insert(&mut tx, ctx.tenant_id, &req).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(branch)))
}

#[utoipa::path(get, path = "/api/v1/branches/{id}", tag = "branches",
    responses((status = 200, body = BranchResponse), (status = 404)))]
pub async fn get(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
) -> AppResult<Json<BranchResponse>> {
    ctx.require(Permission::CatalogRead)?;
    let mut tx = ctx.begin(&s.db).await?;
    let branch = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(branch))
}

#[utoipa::path(patch, path = "/api/v1/branches/{id}", tag = "branches", request_body = UpdateBranchRequest,
    responses((status = 200, body = BranchResponse), (status = 403), (status = 404), (status = 422)))]
pub async fn update(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
    ValidatedJson(req): ValidatedJson<UpdateBranchRequest>,
) -> AppResult<Json<BranchResponse>> {
    ctx.require(Permission::CatalogWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    let branch = repo::update(&mut tx, ctx.tenant_id, id, &req).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(branch))
}

#[utoipa::path(delete, path = "/api/v1/branches/{id}", tag = "branches",
    responses((status = 204), (status = 404), (status = 409, description = "Última sucursal o con empleados")))]
pub async fn delete(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
) -> AppResult<StatusCode> {
    ctx.require(Permission::CatalogWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    if repo::count(&mut tx, ctx.tenant_id).await? <= 1 {
        return Err(AppError::Conflict {
            message: "La empresa debe tener al menos una sucursal".into(),
            field: None,
        });
    }
    repo::delete(&mut tx, ctx.tenant_id, id).await.map_err(|e| {
        if is_foreign_key_violation(&e, "employees_branch_fkey")
            || is_foreign_key_violation(&e, "bookings_tenant_id_branch_id_fkey")
        {
            AppError::Conflict {
                message: "La sucursal tiene empleados; reasígnalos antes de eliminarla".into(),
                field: None,
            }
        } else {
            e.into()
        }
    })?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[utoipa::path(get, path = "/api/v1/branches/{id}/hours", tag = "branches",
    responses((status = 200, body = BusinessHours), (status = 404)))]
pub async fn get_hours(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
) -> AppResult<Json<BusinessHours>> {
    ctx.require(Permission::CatalogRead)?;
    let mut tx = ctx.begin(&s.db).await?;
    repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    let intervals = repo::weekly(&mut tx, ctx.tenant_id, repo::WeeklyOwner::Branch(id)).await?;
    tx.commit().await?;
    Ok(Json(BusinessHours { intervals }))
}

/// Sustituye el horario semanal completo de la sucursal.
#[utoipa::path(put, path = "/api/v1/branches/{id}/hours", tag = "branches", request_body = BusinessHours,
    responses((status = 200, body = BusinessHours), (status = 403), (status = 404), (status = 422)))]
pub async fn put_hours(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
    ValidatedJson(req): ValidatedJson<BusinessHours>,
) -> AppResult<Json<BusinessHours>> {
    ctx.require(Permission::CatalogWrite)?;
    let intervals: Vec<Interval> = req.intervals.iter().copied().map(Into::into).collect();
    validate_week(&intervals).map_err(AppError::Validation)?;

    let mut tx = ctx.begin(&s.db).await?;
    repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    repo::replace_weekly(&mut tx, ctx.tenant_id, repo::WeeklyOwner::Branch(id), &req.intervals)
        .await
        .map_err(|e| {
            if is_exclusion_violation(&e, "business_hours_no_overlap") {
                AppError::Validation(vec![crate::error::FieldError {
                    field: "intervals".into(),
                    message: "Hay tramos que se solapan".into(),
                }])
            } else {
                e.into()
            }
        })?;
    let intervals = repo::weekly(&mut tx, ctx.tenant_id, repo::WeeklyOwner::Branch(id)).await?;
    tx.commit().await?;
    Ok(Json(BusinessHours { intervals }))
}
