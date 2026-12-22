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
    domain::{BookingStatus, CustomerPolicy, check_transition},
    dto::{CreateBookingRequest, RescheduleRequest, StatusRequest},
    repo::{self, NewBooking},
};
use crate::modules::customers::dto::CreateCustomerRequest;
use crate::{
    authz::TenantCtx,
    error::{AppError, AppResult, FieldError, is_exclusion_violation},
    modules::{
        availability::{
            domain::{Unavailable, available_starts, check_start},
            service::{DayContext, load_day},
        },
        billing::{self, service::BookingOrigin},
        customers::repo as customers_repo,
        employees::{handlers::ensure_owned, repo::OwnedTable},
        notifications::{self, Actor},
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

/// Traduce los errores de competir por el mismo hueco en un 409:
/// - violación de la restricción EXCLUDE (otra petición ganó el hueco);
/// - interbloqueo (`40P01`) o fallo de serialización (`40001`): PostgreSQL puede
///   abortar así una de varias inserciones simultáneas contra la restricción.
///   La reserva que gana se mantiene; la otra recibe el mismo mensaje.
fn map_overlap(e: sqlx::Error) -> AppError {
    if is_exclusion_violation(&e, "bookings_no_overlap") {
        return slot_taken();
    }
    if let sqlx::Error::Database(db) = &e
        && matches!(db.code().as_deref(), Some("40P01") | Some("40001"))
    {
        tracing::warn!(code = ?db.code(), "conflicto de concurrencia al reservar; se responde 409");
        return slot_taken();
    }
    e.into()
}

/// Empleado elegido y hora UTC de inicio.
struct Placement {
    employee_id: Uuid,
    branch_id: Uuid,
    starts_at: DateTime<Utc>,
}

/// Quién reserva. Cambia las reglas de colocación.
#[derive(Clone, Copy)]
pub enum Channel {
    /// Personal en el panel: puede reservar fuera de la rejilla y sin antelación
    /// mínima (atiende sin cita), pero respetando horario, bloqueos y reservas.
    Staff { user_id: Uuid },
    /// Cliente en la página pública: solo horas ofrecidas (rejilla), dentro de
    /// la antelación mínima y máxima.
    Public { now: DateTime<Utc> },
}

/// Busca un empleado libre a la hora local indicada. Con `employee_id` en la
/// carga del día, solo él.
fn place(day: &DayContext, local: NaiveDateTime, channel: Channel) -> AppResult<Placement> {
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
        let result = match channel {
            Channel::Staff { .. } => {
                check_start(&day.request(employee, DateTime::<Utc>::MIN_UTC), starts_at)
            }
            Channel::Public { now } => {
                let req = day.request(employee, day.earliest_for_customers(now));
                if !day.within_booking_window(employee.tz, now) {
                    Err(Unavailable::TooSoon)
                } else if available_starts(&req).contains(&starts_at) {
                    Ok(())
                } else {
                    // Para el mensaje: ¿ocupada, fuera de plazo o no ofrecida?
                    check_start(&req, starts_at).and(Err(Unavailable::OutsideHours))
                }
            }
        };
        match result {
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
    Err(match (last_reason, channel) {
        (Unavailable::Conflict, _) => slot_taken(),
        (Unavailable::TooSoon, Channel::Public { .. }) => {
            field("starts_at", "Esa hora ya no se puede reservar online; elige otra")
        }
        (_, Channel::Public { .. }) => field("starts_at", "Elige una de las horas disponibles"),
        (_, Channel::Staff { .. }) => {
            field("starts_at", "Fuera del horario o no cabe antes del cierre")
        }
    })
}

/// Cliente de la reserva.
pub enum CustomerRef<'a> {
    /// Cliente existente de la empresa (panel).
    Existing(Uuid),
    /// Cliente nuevo (panel).
    New(&'a CreateCustomerRequest),
    /// Cliente desde la página pública: se reutiliza su ficha solo si coinciden
    /// email **y** teléfono; si no, se crea una nueva. Así nadie puede añadir
    /// reservas a la ficha de otro conociendo solo su email.
    Public(&'a CreateCustomerRequest),
}

pub struct NewBookingInput<'a> {
    pub service_id: Uuid,
    pub employee_id: Option<Uuid>,
    pub customer: CustomerRef<'a>,
    pub starts_at: NaiveDateTime,
    pub notes: Option<&'a str>,
    pub channel: Channel,
    /// Reserva fija a la que pertenece (F7.4).
    pub series_id: Option<Uuid>,
    /// Sin aviso por reserva: la serie manda un único correo con todas las fechas.
    pub quiet: bool,
}

pub async fn create_booking(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    input: NewBookingInput<'_>,
) -> AppResult<Uuid> {
    // Límite mensual del plan. Bloquea hasta el final de la transacción las demás
    // altas de la empresa, para que dos reservas simultáneas no lo superen.
    let origin = match input.channel {
        Channel::Staff { .. } => BookingOrigin::Staff,
        Channel::Public { .. } => BookingOrigin::Public,
    };
    billing::service::ensure_can_book(conn, tenant_id, origin).await?;
    let customer_id = match input.customer {
        CustomerRef::Existing(id) => {
            ensure_owned(conn, tenant_id, OwnedTable::Customers, &mut vec![id], "customer_id")
                .await?;
            id
        }
        CustomerRef::New(new) => customers_repo::insert(conn, tenant_id, new).await?,
        CustomerRef::Public(new) => {
            match customers_repo::find_by_contact(conn, tenant_id, new).await? {
                Some(id) => id,
                None => customers_repo::insert(conn, tenant_id, new).await?,
            }
        }
    };
    if let Some(employee_id) = input.employee_id {
        ensure_owned(conn, tenant_id, OwnedTable::Employees, &mut vec![employee_id], "employee_id")
            .await?;
    }

    let day = load_day(
        conn,
        tenant_id,
        input.service_id,
        input.starts_at.date(),
        input.employee_id,
        None,
    )
    .await?;
    if !day.service.is_active {
        return Err(field("service_id", "El servicio no está disponible"));
    }
    let placement = place(&day, input.starts_at, input.channel)?;
    let ends_at = placement.starts_at + day.service.duration();

    let id = repo::insert(
        conn,
        tenant_id,
        NewBooking {
            branch_id: placement.branch_id,
            employee_id: placement.employee_id,
            service_id: input.service_id,
            customer_id,
            starts_at: placement.starts_at,
            ends_at,
            occupied_until: ends_at + day.service.buffer(),
            status: BookingStatus::initial(day.settings.require_booking_approval),
            // Tarifa de la franja en la que empieza (o el precio base), congelada en la reserva.
            price_cents: day.price_at(placement.starts_at, day.tz_of(placement.employee_id)),
            currency: &day.settings.currency,
            notes: input.notes,
            created_by: match input.channel {
                Channel::Staff { user_id } => Some(user_id),
                Channel::Public { .. } => None,
            },
            series_id: input.series_id,
        },
    )
    .await
    .map_err(map_overlap)?;
    let actor = match input.channel {
        Channel::Staff { .. } => Actor::Staff,
        Channel::Public { .. } => Actor::Customer,
    };
    if input.quiet {
        notifications::skip_reminder_if_due(conn, tenant_id, id).await?;
    } else {
        notifications::booking_created(conn, tenant_id, id, actor).await?;
    }
    Ok(id)
}

/// Reserva desde el panel.
pub async fn create(
    conn: &mut PgConnection,
    ctx: &TenantCtx,
    req: CreateBookingRequest,
) -> AppResult<Uuid> {
    let customer = match (req.customer_id, &req.customer) {
        (Some(id), None) => CustomerRef::Existing(id),
        (None, Some(new)) => CustomerRef::New(new),
        _ => {
            return Err(field(
                "customer_id",
                "Indica un cliente existente o los datos de uno nuevo",
            ));
        }
    };
    create_booking(
        conn,
        ctx.tenant_id,
        NewBookingInput {
            service_id: req.service_id,
            employee_id: req.employee_id,
            customer,
            starts_at: req.starts_at,
            notes: req.notes.as_deref(),
            channel: Channel::Staff { user_id: ctx.user_id },
            series_id: None,
            quiet: false,
        },
    )
    .await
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
    let placement = place(&day, req.starts_at, Channel::Staff { user_id: ctx.user_id })?;
    repo::reschedule(
        conn,
        tenant_id,
        id,
        placement.employee_id,
        placement.branch_id,
        placement.starts_at,
    )
    .await
    .map_err(map_overlap)?;
    if placement.starts_at != current.starts_at {
        notifications::booking_rescheduled(conn, tenant_id, id, Actor::Staff).await?;
    }
    Ok(())
}

/// Reglas de cambios del cliente de la empresa.
pub async fn customer_policy(
    conn: &mut PgConnection,
    tenant_id: Uuid,
) -> AppResult<CustomerPolicy> {
    let (min_hours, max_reschedules): (i32, i32) = sqlx::query_as(
        "SELECT customer_change_min_hours, customer_max_reschedules FROM tenants WHERE id = $1",
    )
    .bind(tenant_id)
    .fetch_one(conn)
    .await?;
    Ok(CustomerPolicy { min_hours, max_reschedules })
}

pub struct CustomerReschedule {
    pub starts_at: NaiveDateTime,
    /// `None` = cualquier empleado libre que realice el servicio.
    pub employee_id: Option<Uuid>,
    pub now: DateTime<Utc>,
}

/// El cliente cambia la hora desde su enlace: mismas reglas que al reservar
/// online (solo horas ofrecidas, dentro de la ventana), más el plazo y el
/// número de cambios de la empresa. Si la empresa aprueba las reservas, la
/// nueva hora vuelve a quedar pendiente.
pub async fn reschedule_by_customer(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
    req: CustomerReschedule,
) -> AppResult<()> {
    let current = repo::lock(conn, tenant_id, id).await?.ok_or(AppError::NotFound)?;
    customer_policy(conn, tenant_id)
        .await?
        .check_reschedule(current.status, current.starts_at, req.now, current.customer_reschedules)
        .map_err(|e| AppError::Conflict { message: e.message(), field: None })?;
    if let Some(employee_id) = req.employee_id {
        ensure_owned(conn, tenant_id, OwnedTable::Employees, &mut vec![employee_id], "employee_id")
            .await?;
    }

    let day = load_day(
        conn,
        tenant_id,
        current.service_id,
        req.starts_at.date(),
        req.employee_id,
        Some(id),
    )
    .await?;
    if !day.service.is_active {
        return Err(field(
            "service_id",
            "El servicio ya no está disponible; contacta con el negocio",
        ));
    }
    let placement = place(&day, req.starts_at, Channel::Public { now: req.now })?;
    if placement.starts_at == current.starts_at && placement.employee_id == current.employee_id {
        return Ok(());
    }
    repo::reschedule(
        conn,
        tenant_id,
        id,
        placement.employee_id,
        placement.branch_id,
        placement.starts_at,
    )
    .await
    .map_err(map_overlap)?;
    let status =
        if day.settings.require_booking_approval { BookingStatus::Pending } else { current.status };
    repo::record_customer_reschedule(conn, tenant_id, id, status).await?;
    notifications::booking_rescheduled(conn, tenant_id, id, Actor::Customer).await?;
    Ok(())
}

pub async fn change_status(
    conn: &mut PgConnection,
    ctx: &TenantCtx,
    id: Uuid,
    req: StatusRequest,
    now: DateTime<Utc>,
) -> AppResult<()> {
    let current = repo::lock(conn, ctx.tenant_id, id).await?.ok_or(AppError::NotFound)?;
    apply_status(conn, ctx.tenant_id, id, current, req, now, Actor::Staff).await
}

/// Aplica una transición de estado a una reserva ya bloqueada (`repo::lock`),
/// validándola con las reglas de `domain`, y encola los avisos que correspondan.
/// Repetir el estado actual no hace nada.
pub async fn apply_status(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    id: Uuid,
    current: repo::Current,
    req: StatusRequest,
    now: DateTime<Utc>,
    actor: Actor,
) -> AppResult<()> {
    if current.status == req.status {
        return Ok(());
    }
    check_transition(current.status, req.status, current.starts_at, now)
        .map_err(|e| AppError::Conflict { message: e.message(), field: Some("status") })?;
    repo::set_status(conn, tenant_id, id, req.status, req.reason.as_deref()).await?;
    notifications::status_changed(conn, tenant_id, id, current.status, req.status, actor).await?;
    Ok(())
}
