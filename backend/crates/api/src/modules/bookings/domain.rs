//! Reglas de estado de una reserva, puras y testeables.
//!
//! ```text
//! pending ──► confirmed ──► completed
//!    │            │    └──► no_show
//!    └────────────┴───────► cancelled
//! ```
//! `completed` y `no_show` solo cuando la cita ya ha empezado. Los estados
//! finales (`cancelled`, `completed`, `no_show`) no cambian.

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum BookingStatus {
    Pending,
    Confirmed,
    Cancelled,
    Completed,
    NoShow,
}

impl BookingStatus {
    /// Las reservas activas ocupan agenda (y entran en la restricción EXCLUDE).
    pub fn is_active(self) -> bool {
        matches!(self, Self::Pending | Self::Confirmed)
    }

    pub fn initial(require_approval: bool) -> Self {
        if require_approval { Self::Pending } else { Self::Confirmed }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum TransitionError {
    NotAllowed {
        from: BookingStatus,
        to: BookingStatus,
    },
    /// No se puede marcar completada o no presentada una cita que aún no ha empezado.
    NotStarted,
}

impl TransitionError {
    pub fn message(&self) -> String {
        match self {
            Self::NotAllowed { from, to } => {
                format!("No se puede pasar de «{}» a «{}»", label(*from), label(*to))
            }
            Self::NotStarted => "La cita todavía no ha empezado".into(),
        }
    }
}

/// Reglas de la empresa para los cambios que el cliente hace desde su enlace.
#[derive(Clone, Copy, Debug)]
pub struct CustomerPolicy {
    /// Horas antes de la cita a partir de las cuales ya no puede cambiarla online.
    pub min_hours: i32,
    /// Reprogramaciones permitidas por reserva (0 = ninguna).
    pub max_reschedules: i32,
}

impl CustomerPolicy {
    /// Último instante en que el cliente puede cancelar o reprogramar online.
    pub fn deadline(self, starts_at: DateTime<Utc>) -> DateTime<Utc> {
        starts_at - Duration::hours(i64::from(self.min_hours))
    }

    /// ¿Puede el cliente cancelar o reprogramar ahora una reserva activa?
    pub fn check_change(
        self,
        status: BookingStatus,
        starts_at: DateTime<Utc>,
        now: DateTime<Utc>,
    ) -> Result<(), CustomerChangeError> {
        if !status.is_active() {
            return Err(CustomerChangeError::NotActive);
        }
        if starts_at <= now {
            return Err(CustomerChangeError::Started);
        }
        if now >= self.deadline(starts_at) {
            return Err(CustomerChangeError::TooLate { min_hours: self.min_hours });
        }
        Ok(())
    }

    /// Como `check_change`, y además dentro del número de reprogramaciones permitido.
    pub fn check_reschedule(
        self,
        status: BookingStatus,
        starts_at: DateTime<Utc>,
        now: DateTime<Utc>,
        done: i32,
    ) -> Result<(), CustomerChangeError> {
        if self.max_reschedules == 0 {
            return Err(CustomerChangeError::RescheduleDisabled);
        }
        self.check_change(status, starts_at, now)?;
        if done >= self.max_reschedules {
            return Err(CustomerChangeError::LimitReached { max: self.max_reschedules });
        }
        Ok(())
    }

    pub fn reschedules_left(self, done: i32) -> i32 {
        (self.max_reschedules - done).max(0)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum CustomerChangeError {
    NotActive,
    Started,
    TooLate { min_hours: i32 },
    RescheduleDisabled,
    LimitReached { max: i32 },
}

impl CustomerChangeError {
    pub fn message(&self) -> String {
        match self {
            Self::NotActive => "Esta reserva ya no se puede cambiar".into(),
            Self::Started => "La cita ya ha empezado; contacta con el negocio".into(),
            Self::TooLate { min_hours } => format!(
                "Los cambios online se admiten hasta {min_hours} h antes de la cita; contacta con el negocio"
            ),
            Self::RescheduleDisabled => {
                "Este negocio no permite cambiar la hora online; contacta con él".into()
            }
            Self::LimitReached { max } => format!(
                "Ya has cambiado esta cita {max} {}; contacta con el negocio",
                if *max == 1 { "vez" } else { "veces" }
            ),
        }
    }
}

pub fn label(s: BookingStatus) -> &'static str {
    match s {
        BookingStatus::Pending => "pendiente",
        BookingStatus::Confirmed => "confirmada",
        BookingStatus::Cancelled => "cancelada",
        BookingStatus::Completed => "completada",
        BookingStatus::NoShow => "no presentada",
    }
}

pub fn check_transition(
    from: BookingStatus,
    to: BookingStatus,
    starts_at: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Result<(), TransitionError> {
    use BookingStatus::*;
    let allowed = matches!(
        (from, to),
        (Pending, Confirmed)
            | (Pending, Cancelled)
            | (Confirmed, Cancelled)
            | (Confirmed, Completed)
            | (Confirmed, NoShow)
    );
    if !allowed {
        return Err(TransitionError::NotAllowed { from, to });
    }
    if matches!(to, Completed | NoShow) && now < starts_at {
        return Err(TransitionError::NotStarted);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{BookingStatus::*, *};
    use chrono::Duration;

    fn now() -> DateTime<Utc> {
        DateTime::parse_from_rfc3339("2027-01-04T15:00:00Z").unwrap().with_timezone(&Utc)
    }

    #[test]
    fn allowed_transitions() {
        let past = now() - Duration::hours(1);
        for (from, to) in [
            (Pending, Confirmed),
            (Pending, Cancelled),
            (Confirmed, Cancelled),
            (Confirmed, Completed),
            (Confirmed, NoShow),
        ] {
            assert_eq!(check_transition(from, to, past, now()), Ok(()), "{from:?} → {to:?}");
        }
    }

    #[test]
    fn final_states_do_not_change() {
        let past = now() - Duration::hours(1);
        for from in [Cancelled, Completed, NoShow] {
            for to in [Pending, Confirmed, Cancelled, Completed, NoShow] {
                assert!(check_transition(from, to, past, now()).is_err(), "{from:?} → {to:?}");
            }
        }
    }

    #[test]
    fn pending_must_be_confirmed_before_completing() {
        let past = now() - Duration::hours(1);
        assert!(matches!(
            check_transition(Pending, Completed, past, now()),
            Err(TransitionError::NotAllowed { .. })
        ));
    }

    #[test]
    fn cannot_complete_or_no_show_future_bookings() {
        let future = now() + Duration::minutes(5);
        assert_eq!(
            check_transition(Confirmed, Completed, future, now()),
            Err(TransitionError::NotStarted)
        );
        assert_eq!(
            check_transition(Confirmed, NoShow, future, now()),
            Err(TransitionError::NotStarted)
        );
        assert_eq!(check_transition(Confirmed, Cancelled, future, now()), Ok(()));
    }

    #[test]
    fn initial_status_depends_on_approval_setting() {
        assert_eq!(BookingStatus::initial(false), Confirmed);
        assert_eq!(BookingStatus::initial(true), Pending);
        assert!(Pending.is_active() && Confirmed.is_active());
        assert!(!Cancelled.is_active() && !Completed.is_active() && !NoShow.is_active());
    }

    #[test]
    fn customer_changes_respect_the_deadline() {
        let now = now();
        let policy = CustomerPolicy { min_hours: 24, max_reschedules: 2 };
        let soon = now + Duration::hours(23);
        let later = now + Duration::hours(25);
        assert_eq!(policy.check_change(Confirmed, later, now), Ok(()));
        assert_eq!(
            policy.check_change(Confirmed, soon, now),
            Err(CustomerChangeError::TooLate { min_hours: 24 })
        );
        assert_eq!(
            policy.check_change(Confirmed, now - Duration::minutes(1), now),
            Err(CustomerChangeError::Started)
        );
        assert_eq!(policy.check_change(Cancelled, later, now), Err(CustomerChangeError::NotActive));
        // Sin plazo: hasta el inicio.
        let open = CustomerPolicy { min_hours: 0, max_reschedules: 2 };
        assert_eq!(open.check_change(Pending, now + Duration::minutes(1), now), Ok(()));
        assert_eq!(open.deadline(later), later);
    }

    #[test]
    fn customer_reschedules_are_limited() {
        let now = now();
        let later = now + Duration::days(2);
        let policy = CustomerPolicy { min_hours: 0, max_reschedules: 2 };
        assert_eq!(policy.check_reschedule(Confirmed, later, now, 1), Ok(()));
        assert_eq!(
            policy.check_reschedule(Confirmed, later, now, 2),
            Err(CustomerChangeError::LimitReached { max: 2 })
        );
        assert_eq!(policy.reschedules_left(1), 1);
        assert_eq!(policy.reschedules_left(5), 0);
        let disabled = CustomerPolicy { min_hours: 0, max_reschedules: 0 };
        assert_eq!(
            disabled.check_reschedule(Confirmed, later, now, 0),
            Err(CustomerChangeError::RescheduleDisabled)
        );
    }
}
