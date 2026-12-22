use axum::{Json, extract::State, http::StatusCode};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    dto::{
        CreateEmployeeRequest, EmployeeResponse, EmployeeScheduleResponse, EmployeeServicesRequest,
        UpdateEmployeeRequest,
    },
    repo::{self, OwnedTable},
};
use crate::{
    authz::{Permission, TenantCtx},
    error::{AppError, AppResult, FieldError},
    extract::{IdPath, ValidatedJson},
    modules::{
        billing,
        branches::repo::{self as branches_repo, WeeklyOwner},
    },
    state::AppState,
};

/// Comprueba que todos los `ids` existen en esta empresa. Un id de otra empresa
/// se trata igual que uno inexistente (422), sin revelar que existe.
pub(crate) async fn ensure_owned(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    table: OwnedTable,
    ids: &mut Vec<Uuid>,
    field: &'static str,
) -> AppResult<()> {
    ids.sort_unstable();
    ids.dedup();
    if ids.is_empty() {
        return Ok(());
    }
    if repo::count_existing(conn, tenant_id, table, ids).await? != ids.len() {
        let message = match table {
            OwnedTable::Branches => "La sucursal no existe",
            OwnedTable::Services => "Alguno de los servicios no existe",
            OwnedTable::Employees => "Alguno de los empleados no existe",
            OwnedTable::Customers => "El cliente no existe",
        };
        return Err(AppError::Validation(vec![FieldError {
            field: field.into(),
            message: message.into(),
        }]));
    }
    Ok(())
}

#[utoipa::path(get, path = "/api/v1/employees", tag = "employees",
    responses((status = 200, body = [EmployeeResponse])))]
pub async fn list(
    State(s): State<AppState>,
    ctx: TenantCtx,
) -> AppResult<Json<Vec<EmployeeResponse>>> {
    ctx.require(Permission::CatalogRead)?;
    let mut tx = ctx.begin(&s.db).await?;
    let employees = repo::list(&mut tx, ctx.tenant_id).await?;
    tx.commit().await?;
    Ok(Json(employees))
}

#[utoipa::path(post, path = "/api/v1/employees", tag = "employees", request_body = CreateEmployeeRequest,
    responses((status = 201, body = EmployeeResponse), (status = 403), (status = 422)))]
pub async fn create(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ValidatedJson(mut req): ValidatedJson<CreateEmployeeRequest>,
) -> AppResult<(StatusCode, Json<EmployeeResponse>)> {
    ctx.require(Permission::CatalogWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    ensure_owned(
        &mut tx,
        ctx.tenant_id,
        OwnedTable::Branches,
        &mut vec![req.branch_id],
        "branch_id",
    )
    .await?;
    let mut service_ids = std::mem::take(&mut req.service_ids);
    ensure_owned(&mut tx, ctx.tenant_id, OwnedTable::Services, &mut service_ids, "service_ids")
        .await?;
    if req.is_active {
        billing::service::ensure_can_activate_employee(&mut tx, ctx.tenant_id).await?;
    }

    let id = repo::insert(&mut tx, ctx.tenant_id, &req).await?;
    repo::replace_services_of_employee(&mut tx, ctx.tenant_id, id, &service_ids).await?;
    let employee = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(employee)))
}

#[utoipa::path(get, path = "/api/v1/employees/{id}", tag = "employees",
    responses((status = 200, body = EmployeeResponse), (status = 404)))]
pub async fn get(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
) -> AppResult<Json<EmployeeResponse>> {
    ctx.require(Permission::CatalogRead)?;
    let mut tx = ctx.begin(&s.db).await?;
    let employee = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(employee))
}

#[utoipa::path(patch, path = "/api/v1/employees/{id}", tag = "employees", request_body = UpdateEmployeeRequest,
    responses((status = 200, body = EmployeeResponse), (status = 403), (status = 404), (status = 422)))]
pub async fn update(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
    ValidatedJson(req): ValidatedJson<UpdateEmployeeRequest>,
) -> AppResult<Json<EmployeeResponse>> {
    ctx.require(Permission::CatalogWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    if let Some(branch_id) = req.branch_id {
        ensure_owned(
            &mut tx,
            ctx.tenant_id,
            OwnedTable::Branches,
            &mut vec![branch_id],
            "branch_id",
        )
        .await?;
    }
    // Reactivar a un empleado cuenta para el límite del plan, igual que darlo de alta.
    if req.is_active == Some(true) {
        let current = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
        if !current.is_active {
            billing::service::ensure_can_activate_employee(&mut tx, ctx.tenant_id).await?;
        }
    }
    if !repo::update(&mut tx, ctx.tenant_id, id, &req).await? {
        return Err(AppError::NotFound);
    }
    let employee = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(employee))
}

#[utoipa::path(delete, path = "/api/v1/employees/{id}", tag = "employees",
    responses((status = 204), (status = 403), (status = 404)))]
pub async fn delete(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
) -> AppResult<StatusCode> {
    ctx.require(Permission::CatalogWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    let deleted = repo::delete(&mut tx, ctx.tenant_id, id).await.map_err(|e| {
        if crate::error::is_foreign_key_violation(&e, "bookings_tenant_id_employee_id_fkey") {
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

/// Sustituye la lista de servicios que realiza el empleado.
#[utoipa::path(put, path = "/api/v1/employees/{id}/services", tag = "employees",
    request_body = EmployeeServicesRequest,
    responses((status = 200, body = EmployeeResponse), (status = 403), (status = 404), (status = 422)))]
pub async fn put_services(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
    ValidatedJson(mut req): ValidatedJson<EmployeeServicesRequest>,
) -> AppResult<Json<EmployeeResponse>> {
    ctx.require(Permission::CatalogWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    ensure_owned(&mut tx, ctx.tenant_id, OwnedTable::Services, &mut req.service_ids, "service_ids")
        .await?;
    repo::replace_services_of_employee(&mut tx, ctx.tenant_id, id, &req.service_ids).await?;
    let employee = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(employee))
}

#[utoipa::path(get, path = "/api/v1/employees/{id}/schedule", tag = "employees",
    responses((status = 200, body = EmployeeScheduleResponse), (status = 404)))]
pub async fn get_schedule(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
) -> AppResult<Json<EmployeeScheduleResponse>> {
    ctx.require(Permission::CatalogRead)?;
    let mut tx = ctx.begin(&s.db).await?;
    repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    let intervals =
        branches_repo::weekly(&mut tx, ctx.tenant_id, WeeklyOwner::Employee(id)).await?;
    tx.commit().await?;
    Ok(Json(EmployeeScheduleResponse { uses_business_hours: intervals.is_empty(), intervals }))
}

/// Sustituye el horario semanal del empleado. Una lista vacía vuelve al horario del local.
#[utoipa::path(put, path = "/api/v1/employees/{id}/schedule", tag = "employees",
    request_body = crate::modules::branches::dto::BusinessHours,
    responses((status = 200, body = EmployeeScheduleResponse), (status = 403), (status = 404), (status = 422)))]
pub async fn put_schedule(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
    ValidatedJson(req): ValidatedJson<crate::modules::branches::dto::BusinessHours>,
) -> AppResult<Json<EmployeeScheduleResponse>> {
    use crate::modules::branches::domain::{Interval, validate_week};
    // Un empleado puede cambiar su propio horario; el de los demás, solo propietario y administradores.
    if !ctx.can_manage_employee_agenda(id) {
        return Err(AppError::Forbidden);
    }
    let intervals: Vec<Interval> = req.intervals.iter().copied().map(Into::into).collect();
    validate_week(&intervals).map_err(AppError::Validation)?;

    let mut tx = ctx.begin(&s.db).await?;
    repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    branches_repo::replace_weekly(
        &mut tx,
        ctx.tenant_id,
        WeeklyOwner::Employee(id),
        &req.intervals,
    )
    .await?;
    let intervals =
        branches_repo::weekly(&mut tx, ctx.tenant_id, WeeklyOwner::Employee(id)).await?;
    tx.commit().await?;
    Ok(Json(EmployeeScheduleResponse { uses_business_hours: intervals.is_empty(), intervals }))
}
