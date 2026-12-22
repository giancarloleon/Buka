//! Tarifas por franja (F7.2), puras y testeables sin base de datos.

use chrono::NaiveTime;

use crate::{
    error::FieldError,
    modules::branches::domain::{Interval, validate_week},
};

/// Precio de una franja: `weekday` (1 = lunes … 7 = domingo), de `starts_at` a `ends_at` (hora local).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate {
    pub weekday: i16,
    pub starts_at: NaiveTime,
    pub ends_at: NaiveTime,
    pub price_cents: i64,
}

pub const MAX_RATES: usize = 28;
pub const PRICE_MAX: i64 = 100_000_000;

/// Precio para una reserva que empieza el día `weekday` a la hora local `start`:
/// el de la franja que la contiene (inicio incluido, fin excluido) o, si no hay, el base.
pub fn price_at(base: i64, rates: &[Rate], weekday: i16, start: NaiveTime) -> i64 {
    rates
        .iter()
        .find(|r| r.weekday == weekday && r.starts_at <= start && start < r.ends_at)
        .map_or(base, |r| r.price_cents)
}

/// Mismas reglas que el horario (días válidos, horas en orden, sin solapes) y precio válido.
pub fn validate_rates(rates: &[Rate]) -> Result<(), Vec<FieldError>> {
    if rates.len() > MAX_RATES {
        return Err(vec![FieldError {
            field: "rates".into(),
            message: format!("Como máximo {MAX_RATES} franjas"),
        }]);
    }
    let intervals: Vec<Interval> = rates
        .iter()
        .map(|r| Interval { weekday: r.weekday, opens_at: r.starts_at, closes_at: r.ends_at })
        .collect();
    let mut errors: Vec<FieldError> = validate_week(&intervals)
        .err()
        .unwrap_or_default()
        .into_iter()
        .map(|e| FieldError {
            field: e.field.replacen("intervals", "rates", 1),
            message: e.message.replace("tramo", "franja"),
        })
        .collect();
    for (i, r) in rates.iter().enumerate() {
        if !(0..=PRICE_MAX).contains(&r.price_cents) {
            errors.push(FieldError {
                field: format!("rates[{i}]"),
                message: "Precio no válido".into(),
            });
        }
    }
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }

    fn rate(weekday: i16, from: u32, to: u32, price: i64) -> Rate {
        Rate { weekday, starts_at: t(from, 0), ends_at: t(to, 0), price_cents: price }
    }

    #[test]
    fn night_and_weekend_rates_apply_by_start_time() {
        // Lunes a viernes desde las 18:00 a S/ 90; sábado todo el día a S/ 90; base S/ 60.
        let rates: Vec<Rate> =
            (1..=5).map(|d| rate(d, 18, 23, 9000)).chain([rate(6, 8, 23, 9000)]).collect();
        assert_eq!(price_at(6000, &rates, 1, t(17, 0)), 6000);
        assert_eq!(price_at(6000, &rates, 1, t(17, 59)), 6000);
        assert_eq!(price_at(6000, &rates, 1, t(18, 0)), 9000, "el inicio de la franja cuenta");
        assert_eq!(price_at(6000, &rates, 1, t(23, 0)), 6000, "el fin de la franja no");
        assert_eq!(price_at(6000, &rates, 6, t(10, 0)), 9000);
        assert_eq!(price_at(6000, &rates, 7, t(20, 0)), 6000, "domingo sin franjas: base");
        assert_eq!(price_at(6000, &[], 1, t(20, 0)), 6000);
    }

    #[test]
    fn rates_are_validated_like_opening_hours() {
        assert!(validate_rates(&[rate(1, 8, 18, 6000), rate(1, 18, 23, 9000)]).is_ok());
        let err = validate_rates(&[rate(1, 8, 19, 6000), rate(1, 18, 23, 9000)]).unwrap_err();
        assert_eq!(err[0].field, "rates[1]");
        assert!(err[0].message.contains("franja"), "{}", err[0].message);
        assert_eq!(validate_rates(&[rate(8, 8, 9, 1)]).unwrap_err()[0].field, "rates[0]");
        assert_eq!(validate_rates(&[rate(1, 9, 8, 1)]).unwrap_err()[0].field, "rates[0]");
        assert_eq!(validate_rates(&[rate(1, 8, 9, -1)]).unwrap_err()[0].field, "rates[0]");
        let many: Vec<Rate> = (0..29).map(|i| rate(1, 0, 1, i)).collect();
        assert_eq!(validate_rates(&many).unwrap_err()[0].field, "rates");
    }
}
