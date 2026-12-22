//! Notificaciones por email: de las reservas y, desde la F6.3, del plan del negocio
//! (`billing::notices`).
//!
//! Los avisos se guardan en la tabla `notifications` **en la misma transacción**
//! que el cambio de la reserva ("transactional outbox"): si la reserva se guarda,
//! el aviso también, y no se pierde aunque el servidor se reinicie. `worker` los
//! envía en segundo plano, con reintentos, y redacta cada correo al enviarlo con
//! los datos de ese momento.

pub mod repo;
pub mod templates;
pub mod worker;

use serde::Serialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    error::AppResult,
    modules::{auth::session::new_token, bookings::domain::BookingStatus},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Kind {
    BookingCreated,
    BookingConfirmed,
    BookingRescheduled,
    BookingCancelled,
    BookingReminder,
    /// Confirmación al cliente del cambio de hora que ha hecho él mismo.
    BookingRescheduledByCustomer,
    TeamBookingCreated,
    TeamBookingCancelled,
    TeamBookingRescheduled,
    /// Al cliente: reserva fija creada, con todas sus fechas (F7.4). Va ligada a la primera.
    BookingSeriesCreated,
    /// Al cliente: reserva fija cancelada (las fechas futuras).
    BookingSeriesCancelled,
    /// Al equipo gestor: la prueba o el periodo Pro terminan pronto (sin reserva).
    PlanEnding,
    /// Al equipo gestor: la prueba o el periodo Pro han terminado (sin reserva).
    PlanEnded,
}

impl Kind {
    /// Avisos del plan del negocio: no van ligados a una reserva.
    pub fn is_plan(self) -> bool {
        matches!(self, Kind::PlanEnding | Kind::PlanEnded)
    }
}

/// Quién hizo el cambio: decide a quién se avisa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Actor {
    /// Personal del negocio en el panel.
    Staff,
    /// El cliente desde la página pública o su enlace.
    Customer,
}

/// Crea un enlace nuevo para ver, cambiar o cancelar la reserva y devuelve el token en claro.
pub async fn new_booking_link(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    booking_id: Uuid,
) -> AppResult<String> {
    let (token, hash) = new_token()?;
    repo::insert_link(conn, tenant_id, booking_id, &hash).await?;
    Ok(token)
}

/// Si la cita empieza antes de que tocara el recordatorio, se da por gestionado.
pub async fn skip_reminder_if_due(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    booking_id: Uuid,
) -> AppResult<()> {
    repo::skip_reminder_if_due(conn, tenant_id, booking_id).await?;
    Ok(())
}

/// Un único aviso al cliente para toda la reserva fija, ligado a una de sus reservas.
pub async fn series_notice(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    booking_id: Uuid,
    kind: Kind,
) -> AppResult<()> {
    repo::enqueue_customer(conn, tenant_id, booking_id, kind).await?;
    Ok(())
}

/// Reserva nueva: confirmación al cliente y, si la hizo él, aviso al equipo.
pub async fn booking_created(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    booking_id: Uuid,
    actor: Actor,
) -> AppResult<()> {
    repo::enqueue_customer(conn, tenant_id, booking_id, Kind::BookingCreated).await?;
    if actor == Actor::Customer {
        repo::enqueue_team(conn, tenant_id, booking_id, Kind::TeamBookingCreated).await?;
    }
    repo::skip_reminder_if_due(conn, tenant_id, booking_id).await?;
    Ok(())
}

/// Cambio de hora: aviso al cliente y, si lo hizo él, también al equipo.
pub async fn booking_rescheduled(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    booking_id: Uuid,
    actor: Actor,
) -> AppResult<()> {
    match actor {
        Actor::Staff => {
            repo::enqueue_customer(conn, tenant_id, booking_id, Kind::BookingRescheduled).await?;
        }
        Actor::Customer => {
            repo::enqueue_customer(conn, tenant_id, booking_id, Kind::BookingRescheduledByCustomer)
                .await?;
            repo::enqueue_team(conn, tenant_id, booking_id, Kind::TeamBookingRescheduled).await?;
        }
    }
    repo::skip_reminder_if_due(conn, tenant_id, booking_id).await?;
    Ok(())
}

/// Cambio de estado. Solo avisan la confirmación de una solicitud pendiente y las cancelaciones.
pub async fn status_changed(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    booking_id: Uuid,
    from: BookingStatus,
    to: BookingStatus,
    actor: Actor,
) -> AppResult<()> {
    match (from, to, actor) {
        (BookingStatus::Pending, BookingStatus::Confirmed, _) => {
            repo::enqueue_customer(conn, tenant_id, booking_id, Kind::BookingConfirmed).await?;
        }
        (_, BookingStatus::Cancelled, Actor::Staff) => {
            repo::enqueue_customer(conn, tenant_id, booking_id, Kind::BookingCancelled).await?;
        }
        (_, BookingStatus::Cancelled, Actor::Customer) => {
            repo::enqueue_team(conn, tenant_id, booking_id, Kind::TeamBookingCancelled).await?;
        }
        _ => {}
    }
    Ok(())
}
