//! Reglas puras de los planes: qué plan se aplica en un instante dado, qué
//! límites tiene cada uno y cómo se alarga un periodo Pro. Sin base de datos,
//! para poder probarlas con fechas fijas.

use chrono::{DateTime, Months, Utc};
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Plan {
    Free,
    Pro,
}

/// Estado visible de la suscripción.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Prueba gratuita de Pro en curso.
    Trialing,
    /// Pro pagado (o sin caducidad) en curso.
    Active,
    /// El periodo Pro (prueba o pagado) terminó: funciona como Free.
    Expired,
    /// Plan Free elegido o asignado.
    Free,
}

/// Fila de `subscriptions`.
#[derive(Clone, Debug, PartialEq, Eq, sqlx::FromRow)]
pub struct Subscription {
    pub plan: Plan,
    pub pro_until: Option<DateTime<Utc>>,
    pub trial: bool,
}

impl Subscription {
    pub fn free() -> Self {
        Self { plan: Plan::Free, pro_until: None, trial: false }
    }

    /// `true` si el periodo Pro guardado sigue vigente en `now`.
    fn pro_in_force(&self, now: DateTime<Utc>) -> bool {
        self.plan == Plan::Pro && self.pro_until.is_none_or(|until| now < until)
    }

    /// Plan que se aplica en `now`: un Pro caducado funciona como Free.
    pub fn effective_plan(&self, now: DateTime<Utc>) -> Plan {
        if self.pro_in_force(now) { Plan::Pro } else { Plan::Free }
    }

    pub fn status(&self, now: DateTime<Utc>) -> Status {
        match (self.plan, self.pro_in_force(now)) {
            (Plan::Free, _) => Status::Free,
            (Plan::Pro, false) => Status::Expired,
            (Plan::Pro, true) if self.trial => Status::Trialing,
            (Plan::Pro, true) => Status::Active,
        }
    }

    /// Días que quedan de prueba, redondeando hacia arriba (las últimas horas cuentan
    /// como «1 día»). `None` si no hay una prueba en curso.
    pub fn trial_days_left(&self, now: DateTime<Utc>) -> Option<i64> {
        if self.status(now) != Status::Trialing {
            return None;
        }
        self.pro_days_left(now)
    }

    /// Días que quedan del periodo Pro vigente (prueba o pagado), redondeando hacia
    /// arriba. `None` si no hay un Pro con fecha de fin en curso.
    pub fn pro_days_left(&self, now: DateTime<Utc>) -> Option<i64> {
        if !self.pro_in_force(now) {
            return None;
        }
        let seconds = (self.pro_until? - now).num_seconds();
        Some((seconds + 86_399) / 86_400)
    }

    /// Suscripción tras pagar `months` meses de Pro. El periodo nuevo empieza al
    /// final del vigente (prueba incluida): pagar antes de tiempo no hace perder días.
    pub fn activated(&self, now: DateTime<Utc>, months: u32) -> Option<Self> {
        let start = match self.pro_until {
            Some(until) if self.pro_in_force(now) => until,
            _ => now,
        };
        let until = start.checked_add_months(Months::new(months))?;
        Some(Self { plan: Plan::Pro, pro_until: Some(until), trial: false })
    }
}

/// Límites de un plan. `None` = sin límite.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, ToSchema)]
pub struct Limits {
    /// Empleados activos a la vez.
    pub max_active_employees: Option<i64>,
    /// Reservas creadas por mes natural (zona horaria de la empresa), desde el panel o la web.
    pub max_monthly_bookings: Option<i64>,
    /// Puede invitar a otras personas a su equipo.
    pub team_accounts: bool,
    /// Envía recordatorios antes de las citas.
    pub reminders: bool,
    /// Analítica avanzada del panel: ocupación, clientes y canales (F8).
    pub analytics: bool,
}

impl Plan {
    pub const fn limits(self) -> Limits {
        match self {
            Plan::Free => Limits {
                max_active_employees: Some(1),
                max_monthly_bookings: Some(50),
                team_accounts: false,
                reminders: false,
                analytics: false,
            },
            Plan::Pro => Limits {
                max_active_employees: None,
                max_monthly_bookings: None,
                team_accounts: true,
                reminders: true,
                analytics: true,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(y: i32, m: u32, d: u32, h: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(y, m, d, h, 0, 0).unwrap()
    }

    fn pro(until: Option<DateTime<Utc>>, trial: bool) -> Subscription {
        Subscription { plan: Plan::Pro, pro_until: until, trial }
    }

    #[test]
    fn trial_is_pro_until_it_ends_then_free() {
        let sub = pro(Some(at(2027, 1, 15, 12)), true);
        assert_eq!(sub.effective_plan(at(2027, 1, 15, 11)), Plan::Pro);
        assert_eq!(sub.status(at(2027, 1, 15, 11)), Status::Trialing);
        // El instante final ya no es Pro.
        assert_eq!(sub.effective_plan(at(2027, 1, 15, 12)), Plan::Free);
        assert_eq!(sub.status(at(2027, 1, 15, 12)), Status::Expired);
    }

    #[test]
    fn paid_period_expires_and_open_ended_pro_does_not() {
        let paid = pro(Some(at(2027, 2, 1, 0)), false);
        assert_eq!(paid.status(at(2027, 1, 31, 23)), Status::Active);
        assert_eq!(paid.status(at(2027, 2, 1, 0)), Status::Expired);
        assert_eq!(paid.effective_plan(at(2027, 2, 1, 0)), Plan::Free);

        let forever = pro(None, false);
        assert_eq!(forever.status(at(2099, 1, 1, 0)), Status::Active);
        assert_eq!(Subscription::free().status(at(2027, 1, 1, 0)), Status::Free);
        assert_eq!(Subscription::free().effective_plan(at(2027, 1, 1, 0)), Plan::Free);
    }

    #[test]
    fn trial_days_left_rounds_up() {
        let sub = pro(Some(at(2027, 1, 15, 12)), true);
        assert_eq!(sub.trial_days_left(at(2027, 1, 1, 12)), Some(14));
        assert_eq!(sub.trial_days_left(at(2027, 1, 15, 11)), Some(1));
        assert_eq!(sub.trial_days_left(at(2027, 1, 15, 12)), None);
        assert_eq!(pro(Some(at(2027, 1, 15, 12)), false).trial_days_left(at(2027, 1, 1, 0)), None);
        // Fuera de la prueba también se cuentan los días del periodo pagado.
        assert_eq!(
            pro(Some(at(2027, 1, 15, 12)), false).pro_days_left(at(2027, 1, 13, 12)),
            Some(2)
        );
        assert_eq!(pro(None, false).pro_days_left(at(2027, 1, 1, 0)), None);
        assert_eq!(Subscription::free().pro_days_left(at(2027, 1, 1, 0)), None);
    }

    #[test]
    fn activation_extends_from_the_end_of_the_current_period() {
        let now = at(2027, 1, 10, 0);
        // En prueba: los días que quedan no se pierden.
        let trial = pro(Some(at(2027, 1, 20, 0)), true);
        assert_eq!(trial.activated(now, 1), Some(pro(Some(at(2027, 2, 20, 0)), false)));
        // Caducado o Free: empieza ahora.
        let expired = pro(Some(at(2027, 1, 5, 0)), false);
        assert_eq!(expired.activated(now, 2), Some(pro(Some(at(2027, 3, 10, 0)), false)));
        assert_eq!(
            Subscription::free().activated(now, 1),
            Some(pro(Some(at(2027, 2, 10, 0)), false))
        );
        // Fin de mes: 31 de enero + 1 mes = último día de febrero.
        let jan31 = at(2027, 1, 31, 0);
        assert_eq!(
            Subscription::free().activated(jan31, 1).and_then(|s| s.pro_until),
            Some(at(2027, 2, 28, 0))
        );
    }

    #[test]
    fn free_is_limited_and_pro_is_not() {
        let free = Plan::Free.limits();
        assert_eq!(free.max_active_employees, Some(1));
        assert_eq!(free.max_monthly_bookings, Some(50));
        assert!(!free.team_accounts && !free.reminders);
        let pro = Plan::Pro.limits();
        assert_eq!((pro.max_active_employees, pro.max_monthly_bookings), (None, None));
        assert!(pro.team_accounts && pro.reminders);
    }
}
