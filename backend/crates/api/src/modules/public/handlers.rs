//! Endpoints públicos (sin sesión). La empresa sale del slug de la URL; cada
//! operación corre en una transacción con RLS para esa empresa.

use axum::{
    Json,
    extract::{Path, State},
    http::StatusCode,
};
use chrono::Utc;
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use super::{
    dto::{
        ManageQuery, PublicBookingCreated, PublicBookingRequest, PublicBookingView,
        PublicCancelRequest, PublicProfile,
    },
    repo,
};
use crate::{
    db,
    error::{AppError, AppResult},
    extract::{ApiQuery, ValidatedJson},
    modules::{
        auth::session::hash_token,
        availability::{
            dto::{AvailabilityQuery, AvailabilityResponse},
            service as availability,
        },
        bookings::{
            domain::BookingStatus,
            dto::StatusRequest,
            repo as bookings_repo,
            service::{Channel, CustomerRef, NewBookingInput, apply_status, create_booking},
        },
        customers::dto::CreateCustomerRequest,
        notifications::{Actor, new_booking_link},
    },
    state::AppState,
};

/// Abre una transacción con RLS para la empresa del slug. Slug desconocido → 404.
async fn tenant_tx(
    state: &AppState,
    slug: &str,
) -> AppResult<(Uuid, Transaction<'static, Postgres>)> {
    let mut conn = state.db.acquire().await?;
    let tenant_id = repo::tenant_id_by_slug(&mut conn, slug).await?.ok_or(AppError::NotFound)?;
    drop(conn);
    Ok((tenant_id, db::begin_tenant_tx(&state.db, tenant_id).await?))
}

#[utoipa::path(get, path = "/api/v1/public/{slug}", tag = "public",
    responses((status = 200, body = PublicProfile), (status = 404)))]
pub async fn profile(
    State(s): State<AppState>,
    Path(slug): Path<String>,
) -> AppResult<Json<PublicProfile>> {
    let (tenant_id, mut tx) = tenant_tx(&s, &slug).await?;
    let profile = PublicProfile {
        business: repo::business(&mut tx, tenant_id).await?,
        services: repo::services(&mut tx, tenant_id).await?,
        employees: repo::employees(&mut tx, tenant_id).await?,
    };
    tx.commit().await?;
    Ok(Json(profile))
}

/// Horas libres para clientes (con antelación mínima y máxima).
#[utoipa::path(get, path = "/api/v1/public/{slug}/availability", tag = "public", params(AvailabilityQuery),
    responses((status = 200, body = AvailabilityResponse), (status = 404), (status = 422)))]
pub async fn availability(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    ApiQuery(q): ApiQuery<AvailabilityQuery>,
) -> AppResult<Json<AvailabilityResponse>> {
    let (tenant_id, mut tx) = tenant_tx(&s, &slug).await?;
    let result = availability::compute(
        &mut tx,
        tenant_id,
        availability::Query {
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

#[utoipa::path(post, path = "/api/v1/public/{slug}/bookings", tag = "public", request_body = PublicBookingRequest,
    responses(
        (status = 201, body = PublicBookingCreated),
        (status = 404),
        (status = 409, description = "Esa hora ya no está disponible"),
        (status = 422),
        (status = 429)
    ))]
pub async fn create_booking_public(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    ValidatedJson(req): ValidatedJson<PublicBookingRequest>,
) -> AppResult<(StatusCode, Json<PublicBookingCreated>)> {
    let (tenant_id, mut tx) = tenant_tx(&s, &slug).await?;
    let email = req
        .customer
        .email
        .as_deref()
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .map(str::to_lowercase);
    let customer = CreateCustomerRequest {
        full_name: req.customer.full_name.clone(),
        email,
        phone: Some(req.customer.phone.clone()),
        notes: None,
    };

    let id = create_booking(
        &mut tx,
        tenant_id,
        NewBookingInput {
            service_id: req.service_id,
            employee_id: req.employee_id,
            customer: CustomerRef::Public(&customer),
            starts_at: req.starts_at,
            notes: req.notes.as_deref(),
            channel: Channel::Public { now: Utc::now() },
        },
    )
    .await?;
    // Enlace para la pantalla de confirmación; el correo (en cola) lleva el suyo.
    let token = new_booking_link(&mut tx, tenant_id, id).await?;
    let booking = repo::view(&mut tx, tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    tracing::info!(booking_id = %id, %tenant_id, "reserva creada desde la página pública");
    Ok((StatusCode::CREATED, Json(PublicBookingCreated { booking, manage_token: token })))
}

#[utoipa::path(get, path = "/api/v1/public/{slug}/bookings/{id}", tag = "public", params(ManageQuery),
    responses((status = 200, body = PublicBookingView), (status = 404)))]
pub async fn view_booking(
    State(s): State<AppState>,
    Path((slug, id)): Path<(String, Uuid)>,
    ApiQuery(q): ApiQuery<ManageQuery>,
) -> AppResult<Json<PublicBookingView>> {
    let (tenant_id, mut tx) = tenant_tx(&s, &slug).await?;
    let booking = repo::view_with_token(&mut tx, tenant_id, id, &hash_token(&q.token))
        .await?
        .ok_or(AppError::NotFound)?;
    tx.commit().await?;
    Ok(Json(booking))
}

/// El cliente cancela su reserva con el token de su enlace (antes de que empiece).
#[utoipa::path(post, path = "/api/v1/public/{slug}/bookings/{id}/cancel", tag = "public",
    request_body = PublicCancelRequest,
    responses((status = 200, body = PublicBookingView), (status = 404), (status = 409)))]
pub async fn cancel_booking(
    State(s): State<AppState>,
    Path((slug, id)): Path<(String, Uuid)>,
    ValidatedJson(req): ValidatedJson<PublicCancelRequest>,
) -> AppResult<Json<PublicBookingView>> {
    let (tenant_id, mut tx) = tenant_tx(&s, &slug).await?;
    repo::view_with_token(&mut tx, tenant_id, id, &hash_token(&req.token))
        .await?
        .ok_or(AppError::NotFound)?;

    let current = bookings_repo::lock(&mut tx, tenant_id, id).await?.ok_or(AppError::NotFound)?;
    if current.starts_at <= Utc::now() && current.status.is_active() {
        return Err(AppError::Conflict {
            message: "La cita ya ha empezado; contacta con el negocio".into(),
            field: None,
        });
    }
    apply_status(
        &mut tx,
        tenant_id,
        id,
        current,
        StatusRequest {
            status: BookingStatus::Cancelled,
            reason: Some("Cancelada por el cliente".into()),
        },
        Utc::now(),
        Actor::Customer,
    )
    .await?;
    let booking = repo::view(&mut tx, tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    tracing::info!(booking_id = %id, %tenant_id, "reserva cancelada por el cliente");
    Ok(Json(booking))
}
