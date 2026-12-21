//! Casos de uso de reservas: elegir empleado y validar la hora, crear,
//! reprogramar y cambiar de estado.
//!
//! La comprobación de la aplicación (horario, bloqueos, otras reservas) da
//! mensajes claros; la restricción EXCLUDE de PostgreSQL es la garantía final
//! cuando dos peticiones compiten por el mismo hueco.

use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    domain::{BookingStatus, check_transition},
    dto::{CreateBookingRequest, RescheduleRequest, StatusRequest},
    repo::{self, NewBooking},
};
use crate::{
    authz::TenantCtx,
    error::{AppError, AppResult, FieldError, is_exclusion_violation},
    modules::{
        availability::{
            domain::{Unavailable, check_start},
            service::{DayContext, load_day},
        },
        customers::repo as customers_repo,
        employees::{handlers::ensure_owned, repo::OwnedTable},
    },
};

fn field(field: &str, message: impl Into<String>) -> AppError {
    AppError::Validation(vec![FieldError { field: field.into(), message: message.into() }])
}

fn slot_taken() -> AppError {
    AppError::Conflict {
        message: "Ese horario ya no está disponible".into(),
        field: Some("starts_at"),
    }
}

/// Traduce la violación de la restricción EXCLUDE (dos peticiones a la vez) en un 409.
fn map_overlap(e: sqlx::Error) -> AppError {
    if is_exclusion_violation(&e, "bookings_no_overlap") { slot_taken() } else { e.into() }
}

/// Empleado elegido y hora UTC de inicio.
struct Placement {
    employee_id: Uuid,
    branch_id: Uuid,
    starts_at: DateTime<Utc>,
}

/// Busca un empleado libre a la hora local indicada. Con `employee_id`, solo él.
/// El personal no está sujeto a la antelación ni a la rejilla (atiende sin cita),
/// pero sí al horario, los bloqueos y las demás reservas.
fn place(day: &DayContext, local: NaiveDateTime) -> AppResult<Placement> {
    if day.employees.is_empty() {
        return Err(field("employee_id", "Ningún empleado activo realiza este servicio"));
    }
    let mut last_reason = Unavailable::OutsideHours;
    for employee in &day.employees {
        let Some(starts_at) =
            employee.tz.from_local_datetime(&local).earliest().map(|t| t.with_timezone(&Utc))
        else {
            return Err(field("starts_at", "Esa hora no existe ese día (cambio de hora)"));
        };
        match check_start(&day.request(employee, DateTime::<Utc>::MIN_UTC), starts_at) {
            Ok(()) => {
                return Ok(Placement {
                    employee_id: employee.id,
                    branch_id: employee.branch_id,
                    starts_at,
                });
            }
            Err(reason) => last_reason = reason,
        }
    }
    Err(match last_reason {
        Unavailable::Conflict => slot_taken(),
        Unavailable::OutsideHours | Unavailable::TooSoon => {
            field("starts_at", "Fuera del horario o no cabe antes del cierre")
        }
    })
}

pub async fn create(
    conn: &mut PgConnection,
    ctx: &TenantCtx,
    req: CreateBookingRequest,
) -> AppResult<Uuid> {
    let tenant_id = ctx.tenant_id;

    // Cliente: existente (de esta empresa) o nuevo.
    let customer_id = match (req.customer_id, &req.customer) {
        (Some(id), None) => {
            ensure_owned(conn, tenant_id, OwnedTable::Customers, &mut vec![id], "customer_id")
                .await?;
            id
        }
        (None, Some(new)) => customers_repo::insert(conn, tenant_id, new).await?,
        _ => {
            return Err(field(
                "customer_id",
                "Indica un cliente existente o los datos de uno nuevo",
            ));
        }
    };
    if let Some(employee_id) = req.employee_id {
        ensure_owned(conn, tenant_id, OwnedTable::Employees, &mut vec![employee_id], "employee_id")
            .await?;
    }

    let day =
        load_day(conn, tenant_id, req.service_id, req.starts_at.date(), req.employee_id, None)
            .await?;
    if !day.service.is_active {
        return Err(field("service_id", "El servicio no está disponible"));
    }
    let placement = place(&day, req.starts_at)?;
    let ends_at = placement.starts_at + day.service.duration();

    repo::insert(
        conn,
        tenant_id,
        NewBooking {
            branch_id: placement.branch_id,
            employee_id: placement.employee_id,
            service_id: req.service_id,
            customer_id,
            starts_at: placement.starts_at,
            ends_at,
            occupied_until: ends_at + day.service.buffer(),
            status: BookingStatus::initial(day.settings.require_booking_approval),
            price_cents: day.service.price_cents,
            currency: &day.settings.currency,
            notes: req.notes.as_deref(),
            created_by: ctx.user_id,
        },
    )
    .await
    .map_err(map_overlap)
}

pub async fn reschedule(
    conn: &mut PgConnection,
    ctx: &TenantCtx,
    id: Uuid,
    req: RescheduleRequest,
) -> AppResult<()> {
    let tenant_id = ctx.tenant_id;
    let current = repo::lock(conn, tenant_id, id).await?.ok_or(AppError::NotFound)?;
    if !current.status.is_active() {
        return Err(AppError::Conflict {
            message: "Solo se pueden reprogramar reservas pendientes o confirmadas".into(),
            field: None,
        });
    }
    let employee_id = req.employee_id.unwrap_or(current.employee_id);
    ensure_owned(conn, tenant_id, OwnedTable::Employees, &mut vec![employee_id], "employee_id")
        .await?;

    // La propia reserva no cuenta como ocupación (puede moverse unos minutos).
    let day = load_day(
        conn,
        tenant_id,
        current.service_id,
        req.starts_at.date(),
        Some(employee_id),
        Some(id),
    )
    .await?;
    let placement = place(&day, req.starts_at)?;
    repo::reschedule(
        conn,
        tenant_id,
        id,
        placement.employee_id,
        placement.branch_id,
        placement.starts_at,
    )
    .await
    .map_err(map_overlap)
}

pub async fn change_status(
    conn: &mut PgConnection,
    ctx: &TenantCtx,
    id: Uuid,
    req: StatusRequest,
    now: DateTime<Utc>,
) -> AppResult<()> {
    let current = repo::lock(conn, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    if current.status == req.status {
        return Ok(()); // idempotente
    }
    check_transition(current.status, req.status, current.starts_at, now)
        .map_err(|e| AppError::Conflict { message: e.message(), field: Some("status") })?;
    repo::set_status(conn, ctx.tenant_id, id, req.status, req.reason.as_deref()).await?;
    Ok(())
}
