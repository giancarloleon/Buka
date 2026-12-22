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
        AvailableDays, AvailableDaysQuery, ManageQuery, PublicBookingCreated, PublicBookingLink,
        PublicBookingRequest, PublicBookingView, PublicCancelRequest, PublicProfile,
        PublicRescheduleRequest,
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
            service::{
                Channel, CustomerRef, CustomerReschedule, NewBookingInput, apply_status,
                create_booking, customer_policy, reschedule_by_customer,
            },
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
        opening_hours: repo::opening_hours(&mut tx, tenant_id).await?,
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

/// Días (de los próximos 14 como mucho) con alguna hora libre para clientes.
#[utoipa::path(get, path = "/api/v1/public/{slug}/availability/days", tag = "public", params(AvailableDaysQuery),
    responses((status = 200, body = AvailableDays), (status = 404), (status = 422)))]
pub async fn available_days(
    State(s): State<AppState>,
    Path(slug): Path<String>,
    ApiQuery(q): ApiQuery<AvailableDaysQuery>,
) -> AppResult<Json<AvailableDays>> {
    let days = q.days.unwrap_or(14);
    if !(1..=14).contains(&days) {
        return Err(AppError::Validation(vec![crate::error::FieldError {
            field: "days".into(),
            message: "Entre 1 y 14 días".into(),
        }]));
    }
    let (tenant_id, mut tx) = tenant_tx(&s, &slug).await?;
    let now = Utc::now();
    let mut available = Vec::new();
    for offset in 0..i64::from(days) {
        let Some(date) = q.from.checked_add_signed(chrono::Duration::days(offset)) else {
            break;
        };
        let result = availability::compute(
            &mut tx,
            tenant_id,
            availability::Query { service_id: q.service_id, date, employee_id: q.employee_id, now },
        )
        .await?;
        if !result.slots.is_empty() {
            available.push(date);
        }
    }
    tx.commit().await?;
    Ok(Json(AvailableDays { available }))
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

    // Varias horas (F7.3): todas distintas y dentro del máximo del negocio.
    let max_slots: i32 = sqlx::query_scalar("SELECT max_public_slots FROM tenants WHERE id = $1")
        .bind(tenant_id)
        .fetch_one(&mut *tx)
        .await?;
    let mut starts = vec![req.starts_at];
    starts.extend(req.extra_starts_at.iter().copied());
    if starts.len() > usize::try_from(max_slots).unwrap_or(1) {
        return Err(field_error(
            "extra_starts_at",
            &if max_slots == 1 {
                "Este negocio admite una sola hora por reserva".to_string()
            } else {
                format!("Puedes elegir como mucho {max_slots} horas")
            },
        ));
    }
    let mut unique = starts.clone();
    unique.sort_unstable();
    unique.dedup();
    if unique.len() != starts.len() {
        return Err(field_error("extra_starts_at", "Has elegido la misma hora dos veces"));
    }

    let now = Utc::now();
    let mut created: Vec<PublicBookingLink> = Vec::with_capacity(starts.len());
    let mut first: Option<(Uuid, Uuid)> = None; // (cliente, empleado) de la primera hora
    for start in starts {
        let (customer_ref, employee_id) = match first {
            None => (CustomerRef::Public(&customer), req.employee_id),
            // Mismo cliente para todas las horas y, si no eligió cancha o profesional,
            // la misma que la primera hora cuando está libre (18:00 y 19:00 seguidas).
            Some((customer_id, first_employee)) => {
                let employee = match req.employee_id {
                    Some(e) => Some(e),
                    None => {
                        same_employee_if_free(
                            &mut tx,
                            tenant_id,
                            req.service_id,
                            start,
                            first_employee,
                            now,
                        )
                        .await?
                    }
                };
                (CustomerRef::Existing(customer_id), employee)
            }
        };
        let id = create_booking(
            &mut tx,
            tenant_id,
            NewBookingInput {
                service_id: req.service_id,
                employee_id,
                customer: customer_ref,
                starts_at: start,
                notes: req.notes.as_deref(),
                channel: Channel::Public { now },
                series_id: None,
                quiet: false,
            },
        )
        .await?;
        if first.is_none() {
            let (customer_id, employee_id): (Uuid, Uuid) = sqlx::query_as(
                "SELECT customer_id, employee_id FROM bookings WHERE tenant_id = $1 AND id = $2",
            )
            .bind(tenant_id)
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
            first = Some((customer_id, employee_id));
        }
        // Enlace para la pantalla de confirmación; el correo (en cola) lleva el suyo.
        let manage_token = new_booking_link(&mut tx, tenant_id, id).await?;
        let booking = repo::view(&mut tx, tenant_id, id).await?.ok_or(AppError::NotFound)?;
        created.push(PublicBookingLink { booking, manage_token });
    }
    tx.commit().await?;
    tracing::info!(%tenant_id, bookings = created.len(), "reserva creada desde la página pública");
    let mut created = created.into_iter();
    let main = created.next().ok_or(AppError::NotFound)?;
    Ok((
        StatusCode::CREATED,
        Json(PublicBookingCreated {
            booking: main.booking,
            manage_token: main.manage_token,
            also: created.collect(),
        }),
    ))
}

/// `Some(employee_id)` si ese empleado (o cancha) tiene libre `start` para el servicio.
async fn same_employee_if_free(
    conn: &mut sqlx::PgConnection,
    tenant_id: Uuid,
    service_id: Uuid,
    start: chrono::NaiveDateTime,
    employee_id: Uuid,
    now: chrono::DateTime<Utc>,
) -> AppResult<Option<Uuid>> {
    let day = availability::compute(
        conn,
        tenant_id,
        availability::Query { service_id, date: start.date(), employee_id: Some(employee_id), now },
    )
    .await?;
    let tz: chrono_tz::Tz = day.timezone.parse().unwrap_or(chrono_tz::UTC);
    let free =
        day.slots.iter().any(|slot| slot.starts_at.with_timezone(&tz).naive_local() == start);
    Ok(free.then_some(employee_id))
}

fn field_error(field: &str, message: &str) -> AppError {
    AppError::Validation(vec![crate::error::FieldError {
        field: field.into(),
        message: message.into(),
    }])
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

/// El cliente cancela su reserva con el token de su enlace, dentro del plazo de la empresa.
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
    // Repetir la cancelación es inocuo; si no, se aplican el inicio y el plazo de la empresa.
    if current.status != BookingStatus::Cancelled {
        customer_policy(&mut tx, tenant_id)
            .await?
            .check_change(current.status, current.starts_at, Utc::now())
            .map_err(|e| AppError::Conflict { message: e.message(), field: None })?;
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

/// El cliente cambia la hora de su reserva con el token de su enlace: una de las
/// horas ofrecidas, dentro del plazo y del número de cambios de la empresa.
#[utoipa::path(post, path = "/api/v1/public/{slug}/bookings/{id}/reschedule", tag = "public",
    request_body = PublicRescheduleRequest,
    responses(
        (status = 200, body = PublicBookingView),
        (status = 404),
        (status = 409, description = "Fuera de plazo, sin cambios disponibles o esa hora ya no está libre"),
        (status = 422),
        (status = 429)
    ))]
pub async fn reschedule_booking(
    State(s): State<AppState>,
    Path((slug, id)): Path<(String, Uuid)>,
    ValidatedJson(req): ValidatedJson<PublicRescheduleRequest>,
) -> AppResult<Json<PublicBookingView>> {
    let (tenant_id, mut tx) = tenant_tx(&s, &slug).await?;
    repo::view_with_token(&mut tx, tenant_id, id, &hash_token(&req.token))
        .await?
        .ok_or(AppError::NotFound)?;
    reschedule_by_customer(
        &mut tx,
        tenant_id,
        id,
        CustomerReschedule {
            starts_at: req.starts_at,
            employee_id: req.employee_id,
            now: Utc::now(),
        },
    )
    .await?;
    let booking = repo::view(&mut tx, tenant_id, id).await?.ok_or(AppError::NotFound)?;
    tx.commit().await?;
    tracing::info!(booking_id = %id, %tenant_id, "reserva reprogramada por el cliente");
    Ok(Json(booking))
}
