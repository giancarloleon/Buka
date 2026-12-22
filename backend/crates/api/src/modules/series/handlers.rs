use axum::{Json, extract::State, http::StatusCode};
use chrono::Utc;

use super::{
    dto::{
        CancelSeriesRequest, CreateSeriesRequest, SeriesCancelled, SeriesCreated, SeriesDate,
        SeriesPreview, SeriesPreviewRequest, SeriesResponse,
    },
    repo::{self, NewSeries},
    service::{Pattern, book_dates},
};
use crate::{
    authz::{BookingScope, Permission, TenantCtx},
    error::{AppError, AppResult, FieldError},
    extract::{IdPath, ValidatedJson},
    modules::{
        bookings::{domain::BookingStatus, repo as bookings_repo},
        customers::{dto::CreateCustomerRequest, repo as customers_repo},
        employees::{handlers::ensure_owned, repo::OwnedTable},
        notifications::{self, Kind},
    },
    state::AppState,
};

/// Comprobaciones comunes: permiso, alcance (un empleado, solo su agenda) y que el
/// servicio y el empleado o cancha sean de la empresa.
async fn check_pattern(
    conn: &mut sqlx::PgConnection,
    ctx: &TenantCtx,
    service_id: uuid::Uuid,
    employee_id: uuid::Uuid,
) -> AppResult<()> {
    ctx.require(Permission::BookingsWrite)?;
    if let BookingScope::Employee(own) = ctx.booking_scope()?
        && own != employee_id
    {
        return Err(AppError::Forbidden);
    }
    ensure_owned(conn, ctx.tenant_id, OwnedTable::Services, &mut vec![service_id], "service_id")
        .await?;
    ensure_owned(conn, ctx.tenant_id, OwnedTable::Employees, &mut vec![employee_id], "employee_id")
        .await
}

/// Qué fechas de la serie se podrían reservar, sin reservar nada.
#[utoipa::path(post, path = "/api/v1/booking-series/preview", tag = "booking-series",
    request_body = SeriesPreviewRequest,
    responses((status = 200, body = SeriesPreview), (status = 403), (status = 422)))]
pub async fn preview(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ValidatedJson(req): ValidatedJson<SeriesPreviewRequest>,
) -> AppResult<Json<SeriesPreview>> {
    let mut tx = ctx.begin(&s.db).await?;
    check_pattern(&mut tx, &ctx, req.service_id, req.employee_id).await?;
    // Ficha provisional: todo se deshace al final.
    let placeholder = CreateCustomerRequest {
        full_name: "Vista previa".into(),
        email: None,
        phone: None,
        notes: None,
    };
    let customer_id = customers_repo::insert(&mut tx, ctx.tenant_id, &placeholder).await?;
    let pattern = Pattern {
        service_id: req.service_id,
        employee_id: req.employee_id,
        first_date: req.first_date,
        start_time: req.start_time,
        weeks: req.weeks,
        notes: None,
    };
    let (created, skipped) =
        book_dates(&mut tx, ctx.tenant_id, ctx.user_id, &pattern, customer_id, None, Utc::now())
            .await?;
    tx.rollback().await?;

    let mut dates: Vec<SeriesDate> = created
        .into_iter()
        .map(|(date, _)| SeriesDate { date, available: true, reason: None })
        .chain(skipped)
        .collect();
    dates.sort_by_key(|d| d.date);
    Ok(Json(SeriesPreview { dates }))
}

/// Crea la reserva fija: reserva las fechas libres y salta las demás. Un solo correo al cliente.
#[utoipa::path(post, path = "/api/v1/booking-series", tag = "booking-series", request_body = CreateSeriesRequest,
    responses((status = 201, body = SeriesCreated), (status = 403), (status = 409), (status = 422)))]
pub async fn create(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ValidatedJson(req): ValidatedJson<CreateSeriesRequest>,
) -> AppResult<(StatusCode, Json<SeriesCreated>)> {
    let mut tx = ctx.begin(&s.db).await?;
    check_pattern(&mut tx, &ctx, req.service_id, req.employee_id).await?;
    let customer_id = match (req.customer_id, &req.customer) {
        (Some(id), None) => {
            ensure_owned(
                &mut tx,
                ctx.tenant_id,
                OwnedTable::Customers,
                &mut vec![id],
                "customer_id",
            )
            .await?;
            id
        }
        (None, Some(new)) => customers_repo::insert(&mut tx, ctx.tenant_id, new).await?,
        _ => {
            return Err(AppError::Validation(vec![FieldError {
                field: "customer_id".into(),
                message: "Indica un cliente existente o los datos de uno nuevo".into(),
            }]));
        }
    };
    let pattern = Pattern {
        service_id: req.service_id,
        employee_id: req.employee_id,
        first_date: req.first_date,
        start_time: req.start_time,
        weeks: req.weeks,
        notes: req.notes.as_deref(),
    };
    let series_id = repo::insert(
        &mut tx,
        ctx.tenant_id,
        NewSeries {
            service_id: req.service_id,
            employee_id: req.employee_id,
            customer_id,
            first_date: req.first_date,
            start_time: req.start_time,
            weeks: req.weeks,
            notes: req.notes.as_deref(),
            created_by: ctx.user_id,
        },
    )
    .await?;
    let (created, skipped) = book_dates(
        &mut tx,
        ctx.tenant_id,
        ctx.user_id,
        &pattern,
        customer_id,
        Some(series_id),
        Utc::now(),
    )
    .await?;
    let Some((_, first_booking)) = created.first() else {
        return Err(AppError::Conflict {
            message: "Ninguna de esas fechas está libre".into(),
            field: None,
        });
    };
    notifications::series_notice(
        &mut tx,
        ctx.tenant_id,
        *first_booking,
        Kind::BookingSeriesCreated,
    )
    .await?;
    tx.commit().await?;
    tracing::info!(tenant_id = %ctx.tenant_id, %series_id, created = created.len(), skipped = skipped.len(),
        "reserva fija creada");
    Ok((
        StatusCode::CREATED,
        Json(SeriesCreated {
            id: series_id,
            created: created.into_iter().map(|(d, _)| d).collect(),
            skipped,
        }),
    ))
}

/// Reservas fijas de la empresa (un empleado, solo las suyas).
#[utoipa::path(get, path = "/api/v1/booking-series", tag = "booking-series",
    responses((status = 200, body = [SeriesResponse]), (status = 403)))]
pub async fn list(
    State(s): State<AppState>,
    ctx: TenantCtx,
) -> AppResult<Json<Vec<SeriesResponse>>> {
    ctx.require(Permission::BookingsRead)?;
    let employee = match ctx.booking_scope()? {
        BookingScope::All => None,
        BookingScope::Employee(own) => Some(own),
    };
    let mut tx = ctx.begin(&s.db).await?;
    let series = repo::list(&mut tx, ctx.tenant_id, employee).await?;
    tx.commit().await?;
    Ok(Json(series))
}

/// Cancela la reserva fija: anula sus fechas futuras (las pasadas quedan como están).
#[utoipa::path(post, path = "/api/v1/booking-series/{id}/cancel", tag = "booking-series",
    request_body = CancelSeriesRequest,
    responses((status = 200, body = SeriesCancelled), (status = 403), (status = 404), (status = 409)))]
pub async fn cancel(
    State(s): State<AppState>,
    ctx: TenantCtx,
    IdPath(id): IdPath,
    ValidatedJson(req): ValidatedJson<CancelSeriesRequest>,
) -> AppResult<Json<SeriesCancelled>> {
    ctx.require(Permission::BookingsWrite)?;
    let mut tx = ctx.begin(&s.db).await?;
    let series = repo::find(&mut tx, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    if let BookingScope::Employee(own) = ctx.booking_scope()?
        && own != series.employee_id
    {
        return Err(AppError::NotFound);
    }
    if repo::mark_cancelled(&mut tx, ctx.tenant_id, id).await?.is_none() {
        return Err(AppError::Conflict {
            message: "La reserva fija ya está cancelada".into(),
            field: None,
        });
    }
    let reason = req
        .reason
        .as_deref()
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .unwrap_or("Reserva fija cancelada");
    let upcoming = repo::upcoming_for_update(&mut tx, ctx.tenant_id, id).await?;
    for booking in &upcoming {
        bookings_repo::set_status(
            &mut tx,
            ctx.tenant_id,
            *booking,
            BookingStatus::Cancelled,
            Some(reason),
        )
        .await?;
    }
    if let Some(first) = upcoming.first() {
        notifications::series_notice(&mut tx, ctx.tenant_id, *first, Kind::BookingSeriesCancelled)
            .await?;
    }
    tx.commit().await?;
    tracing::info!(tenant_id = %ctx.tenant_id, series_id = %id, cancelled = upcoming.len(), "reserva fija cancelada");
    Ok(Json(SeriesCancelled { cancelled: i64::try_from(upcoming.len()).unwrap_or(i64::MAX) }))
}
