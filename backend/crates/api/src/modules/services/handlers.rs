use axum::{Json, extract::State, http::StatusCode};

use super::{
    dto::{CreateServiceRequest, ServiceEmployeesRequest, ServiceResponse, UpdateServiceRequest},
    repo,
};
use crate::{
    authz::{Permission, TenantCtx},
    error::{AppError, AppResult, is_unique_violation},
    extract::{IdPath, ValidatedJson},
    modules::employees::{handlers::ensure_owned, repo as employees_repo, repo::OwnedTable},
    state::AppState,
};

fn map_duplicate_name(e: sqlx::Error) -> AppError {
    if is_unique_violation(&e, "services_tenant_name_key") {
        AppError::Conflict {
            message: "Ya existe un servicio con ese nombre".into(),
            field: Some("name"),
        }
    } else {
        e.into()
    }
}

#[utoipa::path(get, path = "/api/v1/services", tag = "services",
    responses((status = 200, body = [ServiceResponse])))]
pub async fn list(
    State(s): State<AppState>,
    ctx: TenantCtx,
) -> AppResult<Json<Vec<ServiceResponse>>> {
    ctx.require(Permission::CatalogRead)?;
    let mut tx = ctx.begin(&s.db).await?;
    let services = repo::list(&mut tx, ctx.tenant_id).await?;
    tx.commit().await?;
    Ok(Json(services))
}

#[utoipa::path(post, path = "/api/v1/services", tag = "services", request_body = CreateServiceRequest,
    responses((status = 201, body = ServiceResponse), (status = 403), (status = 409), (status = 422)))]
pub async fn create(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ValidatedJson(req): ValidatedJson<CreateServiceRequest>,
) -> AppResult<(StatusCode, Json<ServiceResponse>)> {
    ctx.require(Permission::CatalogWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    let id = repo::insert(&mut tx, ctx.tenant_id, &req).await.map_err(map_duplicate_name)?;
    let service = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(service)))
}

#[utoipa::path(get, path = "/api/v1/services/{id}", tag = "services",
    responses((status = 200, body = ServiceResponse), (status = 404)))]
pub async fn get(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
) -> AppResult<Json<ServiceResponse>> {
    ctx.require(Permission::CatalogRead)?;
    let mut tx = ctx.begin(&s.db).await?;
    let service = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(service))
}

#[utoipa::path(patch, path = "/api/v1/services/{id}", tag = "services", request_body = UpdateServiceRequest,
    responses((status = 200, body = ServiceResponse), (status = 403), (status = 404), (status = 409), (status = 422)))]
pub async fn update(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
    ValidatedJson(req): ValidatedJson<UpdateServiceRequest>,
) -> AppResult<Json<ServiceResponse>> {
    ctx.require(Permission::CatalogWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    if !repo::update(&mut tx, ctx.tenant_id, id, &req).await.map_err(map_duplicate_name)? {
        return Err(AppError::NotFound);
    }
    let service = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(service))
}

/// Elimina el servicio. Para dejar de ofrecerlo conservando el historial,
/// es preferible desactivarlo (`is_active: false`).
#[utoipa::path(delete, path = "/api/v1/services/{id}", tag = "services",
    responses((status = 204), (status = 403), (status = 404)))]
pub async fn delete(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
) -> AppResult<StatusCode> {
    ctx.require(Permission::CatalogWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    let deleted = repo::delete(&mut tx, ctx.tenant_id, id).await.map_err(|e| {
        if crate::error::is_foreign_key_violation(&e, "bookings_tenant_id_service_id_fkey") {
            AppError::Conflict {
                message: "Tiene reservas registradas; desactívalo en lugar de eliminarlo".into(),
                field: None,
            }
        } else {
            e.into()
        }
    })?;
    if !deleted {
        return Err(AppError::NotFound);
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Sustituye la lista de empleados que realizan el servicio.
#[utoipa::path(put, path = "/api/v1/services/{id}/employees", tag = "services",
    request_body = ServiceEmployeesRequest,
    responses((status = 200, body = ServiceResponse), (status = 403), (status = 404), (status = 422)))]
pub async fn put_employees(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
    ValidatedJson(mut req): ValidatedJson<ServiceEmployeesRequest>,
) -> AppResult<Json<ServiceResponse>> {
    ctx.require(Permission::CatalogWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    ensure_owned(
        &mut tx,
        ctx.tenant_id,
        OwnedTable::Employees,
        &mut req.employee_ids,
        "employee_ids",
    )
    .await?;
    employees_repo::replace_employees_of_service(&mut tx, ctx.tenant_id, id, &req.employee_ids)
        .await?;
    let service = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(service))
}
