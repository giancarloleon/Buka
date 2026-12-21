//! Reglas de estado de una reserva, puras y testeables.
//!
//! ```text
//! pending ──► confirmed ──► completed
//!    │            │    └──► no_show
//!    └────────────┴───────► cancelled
//! ```
//! `completed` y `no_show` solo cuando la cita ya ha empezado. Los estados
//! finales (`cancelled`, `completed`, `no_show`) no cambian.

use chrono::{DateTime, Utc};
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
}
