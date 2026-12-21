use axum::{Json, extract::State, http::StatusCode};
use chrono::{Duration, NaiveDateTime, TimeZone, Utc};
use chrono_tz::Tz;

use super::{
    dto::{CreateTimeBlockRequest, ListTimeBlocksQuery, TimeBlockResponse},
    repo::{self, NewBlock},
};
use crate::{
    authz::{Permission, TenantCtx},
    error::{AppError, AppResult, FieldError},
    extract::{ApiQuery, IdPath, ValidatedJson},
    state::AppState,
};

/// Duración máxima de un bloqueo (vacaciones largas incluidas).
const MAX_BLOCK_DAYS: i64 = 90;
/// Rango máximo de un listado.
const MAX_LIST_DAYS: i64 = 366;

fn field_error(field: &str, message: &str) -> AppError {
    AppError::Validation(vec![FieldError { field: field.into(), message: message.into() }])
}

/// Hora local de la sucursal → UTC. Una hora inexistente (salto de primavera)
/// se rechaza; una repetida (otoño) se interpreta como la primera.
fn to_utc(tz: Tz, local: NaiveDateTime, field: &str) -> AppResult<chrono::DateTime<Utc>> {
    tz.from_local_datetime(&local)
        .earliest()
        .map(|t| t.with_timezone(&Utc))
        .ok_or_else(|| field_error(field, "Esa hora no existe ese día (cambio de hora)"))
}

#[utoipa::path(get, path = "/api/v1/time-blocks", tag = "time-blocks", params(ListTimeBlocksQuery),
    responses((status = 200, body = [TimeBlockResponse])))]
pub async fn list(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ApiQuery(q): ApiQuery<ListTimeBlocksQuery>,
) -> AppResult<Json<Vec<TimeBlockResponse>>> {
    ctx.require(Permission::CatalogRead)?;
    let from = q.from.unwrap_or_else(Utc::now);
    let to = q.to.unwrap_or(from + Duration::days(90));
    if to <= from || to - from > Duration::days(MAX_LIST_DAYS) {
        return Err(AppError::BadRequest(format!(
            "Rango no válido: `to` debe ser posterior a `from` y como mucho {MAX_LIST_DAYS} días"
        )));
    }
    let mut tx = ctx.begin(&s.db).await?;
    let blocks = repo::list(&mut tx, ctx.tenant_id, from, to, q.employee_id).await?;
    tx.commit().await?;
    Ok(Json(blocks))
}

#[utoipa::path(post, path = "/api/v1/time-blocks", tag = "time-blocks", request_body = CreateTimeBlockRequest,
    responses((status = 201, body = TimeBlockResponse), (status = 403), (status = 422)))]
pub async fn create(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ValidatedJson(req): ValidatedJson<CreateTimeBlockRequest>,
) -> AppResult<(StatusCode, Json<TimeBlockResponse>)> {
    // Un empleado puede bloquear su propia agenda; los cierres del local, solo propietario y administradores.
    match req.employee_id {
        Some(employee_id) if ctx.can_manage_employee_agenda(employee_id) => {}
        _ => ctx.require(Permission::CatalogWrite)?,
    }
    let mut tx = ctx.begin(&s.db).await?;

    // La sucursal (y su zona horaria) sale del empleado o del `branch_id`, nunca de ambos.
    let (branch_id, timezone) = match (req.employee_id, req.branch_id) {
        (Some(employee_id), _) => repo::employee_branch(&mut tx, ctx.tenant_id, employee_id)
            .await?
            .ok_or_else(|| field_error("employee_id", "El empleado no existe"))?,
        (None, Some(branch_id)) => {
            let tz = repo::branch_timezone(&mut tx, ctx.tenant_id, branch_id)
                .await?
                .ok_or_else(|| field_error("branch_id", "La sucursal no existe"))?;
            (branch_id, tz)
        }
        (None, None) => {
            return Err(field_error("employee_id", "Indica un empleado o una sucursal"));
        }
    };
    let tz: Tz =
        timezone.parse().map_err(|_| AppError::Internal("zona horaria inválida en BD".into()))?;

    let starts_at = to_utc(tz, req.starts_at, "starts_at")?;
    let ends_at = to_utc(tz, req.ends_at, "ends_at")?;
    if ends_at <= starts_at {
        return Err(field_error("ends_at", "El fin debe ser posterior al inicio"));
    }
    if ends_at - starts_at > Duration::days(MAX_BLOCK_DAYS) {
        return Err(field_error("ends_at", "Un bloqueo puede durar como mucho 90 días"));
    }

    let block = repo::insert(
        &mut tx,
        ctx.tenant_id,
        NewBlock {
            branch_id,
            employee_id: req.employee_id,
            starts_at,
            ends_at,
            reason: req.reason.as_deref(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(block)))
}

#[utoipa::path(delete, path = "/api/v1/time-blocks/{id}", tag = "time-blocks",
    responses((status = 204), (status = 403), (status = 404)))]
pub async fn delete(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
) -> AppResult<StatusCode> {
    ctx.require(Permission::CatalogRead)?;
    let mut tx = ctx.begin(&s.db).await?;
    match repo::employee_of(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)? {
        Some(employee_id) if ctx.can_manage_employee_agenda(employee_id) => {}
        _ => ctx.require(Permission::CatalogWrite)?,
    }
    if !repo::delete(&mut tx, ctx.tenant_id, id).await? {
        return Err(AppError::NotFound);
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
