use axum::{Json, extract::State, http::StatusCode};
use chrono::{Duration, Utc};

use super::{
    dto::{
        BookingResponse, CreateBookingRequest, ListBookingsQuery, RescheduleRequest, StatusRequest,
    },
    repo::{self, ListFilter},
    service,
};
use crate::{
    authz::{Permission, TenantCtx},
    error::{AppError, AppResult},
    extract::{ApiQuery, IdPath, ValidatedJson},
    state::AppState,
};

const MAX_RANGE_DAYS: i64 = 92;

#[utoipa::path(get, path = "/api/v1/bookings", tag = "bookings", params(ListBookingsQuery),
    responses((status = 200, body = [BookingResponse]), (status = 400)))]
pub async fn list(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ApiQuery(q): ApiQuery<ListBookingsQuery>,
) -> AppResult<Json<Vec<BookingResponse>>> {
    ctx.require(Permission::BookingsRead)?;
    let from = q.from.unwrap_or_else(|| Utc::now() - Duration::days(1));
    let to = q.to.unwrap_or(from + Duration::days(31));
    // El historial de un cliente puede abarcar años (y es acotado por naturaleza);
    // el resto de listados, un rango de como mucho 92 días.
    let too_long = q.customer_id.is_none() && to - from > Duration::days(MAX_RANGE_DAYS);
    if to <= from || too_long {
        return Err(AppError::BadRequest(
            "Rango no válido: `to` debe ser posterior a `from` y el rango no puede superar 92 días"
                .into(),
        ));
    }
    let mut tx = ctx.begin(&s.db).await?;
    let filter = ListFilter {
        from,
        to,
        employee_id: q.employee_id,
        customer_id: q.customer_id,
        status: q.status,
    };
    let bookings = repo::list(&mut tx, ctx.tenant_id, &filter).await?;
    tx.commit().await?;
    Ok(Json(bookings))
}

#[utoipa::path(post, path = "/api/v1/bookings", tag = "bookings", request_body = CreateBookingRequest,
    responses(
        (status = 201, body = BookingResponse),
        (status = 409, description = "Ese horario ya no está disponible", body = crate::error::ErrorBody),
        (status = 422, body = crate::error::ErrorBody)
    ))]
pub async fn create(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ValidatedJson(req): ValidatedJson<CreateBookingRequest>,
) -> AppResult<(StatusCode, Json<BookingResponse>)> {
    ctx.require(Permission::BookingsWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    let id = service::create(&mut tx, &ctx, req).await?;
    let booking = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    tracing::info!(booking_id = %id, tenant_id = %ctx.tenant_id, "reserva creada");
    Ok((StatusCode::CREATED, Json(booking)))
}

#[utoipa::path(get, path = "/api/v1/bookings/{id}", tag = "bookings",
    responses((status = 200, body = BookingResponse), (status = 404)))]
pub async fn get(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
) -> AppResult<Json<BookingResponse>> {
    ctx.require(Permission::BookingsRead)?;
    let mut tx = ctx.begin(&s.db).await?;
    let booking = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(booking))
}

#[utoipa::path(post, path = "/api/v1/bookings/{id}/reschedule", tag = "bookings", request_body = RescheduleRequest,
    responses((status = 200, body = BookingResponse), (status = 404), (status = 409), (status = 422)))]
pub async fn reschedule(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
    ValidatedJson(req): ValidatedJson<RescheduleRequest>,
) -> AppResult<Json<BookingResponse>> {
    ctx.require(Permission::BookingsWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    service::reschedule(&mut tx, &ctx, id, req).await?;
    let booking = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(booking))
}

/// Confirmar, cancelar, completar o marcar como no presentada.
#[utoipa::path(post, path = "/api/v1/bookings/{id}/status", tag = "bookings", request_body = StatusRequest,
    responses((status = 200, body = BookingResponse), (status = 404), (status = 409, description = "Transición no permitida")))]
pub async fn change_status(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
    ValidatedJson(req): ValidatedJson<StatusRequest>,
) -> AppResult<Json<BookingResponse>> {
    ctx.require(Permission::BookingsWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    service::change_status(&mut tx, &ctx, id, req, Utc::now()).await?;
    let booking = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(booking))
}
