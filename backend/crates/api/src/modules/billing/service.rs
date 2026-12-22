//! Casos de uso de los planes: la prueba al registrarse, las comprobaciones de
//! límites que llaman otros módulos y los cambios de plan del operador.
//!
//! Los límites se comprueban siempre en el backend, dentro de la transacción de la
//! acción limitada, y solo al **crear** algo: si una empresa baja a Free con más
//! empleados o reservas de las que permite, no se borra ni se desactiva nada.

use chrono::{DateTime, Duration, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    domain::{Plan, Subscription},
    repo::{self, EventKind},
};
use crate::error::{AppError, AppResult};

/// Suscripción guardada; si faltara la fila, la empresa se trata como Free.
pub async fn subscription(conn: &mut PgConnection, tenant_id: Uuid) -> AppResult<Subscription> {
    Ok(repo::find(conn, tenant_id).await?.unwrap_or_else(Subscription::free))
}

pub async fn effective_plan(conn: &mut PgConnection, tenant_id: Uuid) -> AppResult<Plan> {
    Ok(subscription(conn, tenant_id).await?.effective_plan(Utc::now()))
}

/// Alta de una empresa nueva: Pro de prueba durante `trial_days` (Free si es 0).
pub async fn start_trial(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    trial_days: u32,
    now: DateTime<Utc>,
) -> AppResult<()> {
    let sub = if trial_days == 0 {
        Subscription::free()
    } else {
        Subscription {
            plan: Plan::Pro,
            pro_until: Some(now + Duration::days(i64::from(trial_days))),
            trial: true,
        }
    };
    repo::insert(conn, tenant_id, &sub).await?;
    repo::insert_event(conn, tenant_id, EventKind::TrialStarted, &sub, "signup", None).await?;
    Ok(())
}

const UPGRADE_HINT: &str = "Pasa a Pro en «Plan y facturación».";

/// Antes de dar de alta (o reactivar) un empleado.
pub async fn ensure_can_activate_employee(
    conn: &mut PgConnection,
    tenant_id: Uuid,
) -> AppResult<()> {
    let Some(max) = effective_plan(conn, tenant_id).await?.limits().max_active_employees else {
        return Ok(());
    };
    repo::lock_usage(conn, tenant_id).await?;
    if repo::active_employees(conn, tenant_id).await? >= max {
        let kind = repo::business_type(conn, tenant_id).await?;
        return Err(AppError::PlanLimit(format!(
            "El plan Free incluye {}. {UPGRADE_HINT}",
            kind.active_resources(max)
        )));
    }
    Ok(())
}

/// Quién crea la reserva: el mensaje del límite cambia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BookingOrigin {
    Staff,
    /// La página pública no cuenta nada del plan del negocio a sus clientes.
    Public,
}

/// Antes de crear una reserva.
pub async fn ensure_can_book(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    origin: BookingOrigin,
) -> AppResult<()> {
    let Some(max) = effective_plan(conn, tenant_id).await?.limits().max_monthly_bookings else {
        return Ok(());
    };
    repo::lock_usage(conn, tenant_id).await?;
    if repo::bookings_this_month(conn, tenant_id).await? < max {
        return Ok(());
    }
    Err(match origin {
        BookingOrigin::Staff => AppError::PlanLimit(format!(
            "Has llegado a las {max} reservas de este mes del plan Free. {UPGRADE_HINT}"
        )),
        BookingOrigin::Public => AppError::Conflict {
            message: "Este negocio no admite más reservas online este mes. \
                      Ponte en contacto con él directamente."
                .into(),
            field: None,
        },
    })
}

/// Antes de invitar a alguien al equipo.
pub async fn ensure_team_accounts(conn: &mut PgConnection, tenant_id: Uuid) -> AppResult<()> {
    if effective_plan(conn, tenant_id).await?.limits().team_accounts {
        return Ok(());
    }
    Err(AppError::PlanLimit(format!(
        "El plan Free no incluye cuentas para tu equipo. {UPGRADE_HINT}"
    )))
}

/// Antes de calcular la analítica avanzada del panel (F8).
pub async fn ensure_analytics(conn: &mut PgConnection, tenant_id: Uuid) -> AppResult<()> {
    if effective_plan(conn, tenant_id).await?.limits().analytics {
        return Ok(());
    }
    Err(AppError::PlanLimit(format!(
        "El plan Free no incluye la analítica avanzada. {UPGRADE_HINT}"
    )))
}

/// Cambio de plan hecho por el operador o, en el futuro, por la pasarela de pago.
#[derive(Clone, Copy, Debug)]
pub enum Change {
    /// Añade meses de Pro pagado.
    Activate { months: u32 },
    /// Pasa a Free ya.
    Downgrade,
}

/// Aplica `change` y lo registra en el historial. Devuelve la suscripción nueva.
/// Usa el rol propietario de la base (el de las peticiones no puede cambiar el plan).
pub async fn apply_change(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    change: Change,
    source: &str,
    note: Option<&str>,
    now: DateTime<Utc>,
) -> AppResult<Subscription> {
    let current = subscription(conn, tenant_id).await?;
    let (next, kind) = match change {
        Change::Activate { months } => (
            current.activated(now, months).ok_or_else(|| {
                AppError::BadRequest("el periodo resultante no es una fecha válida".into())
            })?,
            EventKind::Activated,
        ),
        Change::Downgrade => (Subscription::free(), EventKind::Downgraded),
    };
    if repo::find(conn, tenant_id).await?.is_some() {
        repo::update(conn, tenant_id, &next).await?;
    } else {
        repo::insert(conn, tenant_id, &next).await?;
    }
    repo::insert_event(conn, tenant_id, kind, &next, source, note).await?;
    tracing::info!(%tenant_id, plan = ?next.plan, pro_until = ?next.pro_until, source, "plan cambiado");
    Ok(next)
}
