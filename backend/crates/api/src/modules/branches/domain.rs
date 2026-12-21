//! Reglas del horario comercial, puras y testeables sin base de datos.

use chrono::NaiveTime;

use crate::error::FieldError;

/// Tramo de apertura de un día de la semana (1 = lunes … 7 = domingo).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    pub weekday: i16,
    pub opens_at: NaiveTime,
    pub closes_at: NaiveTime,
}

/// Límite razonable: 4 tramos por día, 7 días.
pub const MAX_INTERVALS: usize = 28;

/// Valida un horario semanal completo. Devuelve un error por tramo inválido,
/// con el índice del tramo para que la interfaz lo señale.
pub fn validate_week(intervals: &[Interval]) -> Result<(), Vec<FieldError>> {
    let mut errors = Vec::new();
    let err = |i: usize, message: &str| FieldError {
        field: format!("intervals[{i}]"),
        message: message.to_string(),
    };

    if intervals.len() > MAX_INTERVALS {
        return Err(vec![FieldError {
            field: "intervals".into(),
            message: format!("Como máximo {MAX_INTERVALS} tramos"),
        }]);
    }

    for (i, it) in intervals.iter().enumerate() {
        if !(1..=7).contains(&it.weekday) {
            errors.push(err(i, "El día debe estar entre 1 (lunes) y 7 (domingo)"));
        } else if it.opens_at >= it.closes_at {
            errors.push(err(i, "La hora de apertura debe ser anterior a la de cierre"));
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }

    // Solapes: se ordena por día y apertura y se compara cada tramo con el anterior.
    let mut order: Vec<usize> = (0..intervals.len()).collect();
    order.sort_by_key(|&i| (intervals[i].weekday, intervals[i].opens_at));
    for pair in order.windows(2) {
        let (prev, cur) = (intervals[pair[0]], intervals[pair[1]]);
        if prev.weekday == cur.weekday && cur.opens_at < prev.closes_at {
            errors.push(err(pair[1], "Se solapa con otro tramo del mismo día"));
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
    fn iv(weekday: i16, from: (u32, u32), to: (u32, u32)) -> Interval {
        Interval { weekday, opens_at: t(from.0, from.1), closes_at: t(to.0, to.1) }
    }

    #[test]
    fn accepts_split_shifts_and_empty_week() {
        assert!(validate_week(&[]).is_ok());
        assert!(
            validate_week(&[
                iv(1, (9, 0), (13, 0)),
                iv(1, (15, 0), (19, 0)),
                iv(2, (9, 0), (19, 0))
            ])
            .is_ok()
        );
    }

    #[test]
    fn touching_intervals_do_not_overlap() {
        assert!(validate_week(&[iv(1, (9, 0), (13, 0)), iv(1, (13, 0), (19, 0))]).is_ok());
    }

    #[test]
    fn rejects_overlaps_on_same_day_only() {
        let errs = validate_week(&[
            iv(3, (15, 0), (19, 0)),
            iv(3, (9, 0), (16, 0)),
            iv(4, (9, 0), (16, 0)),
        ])
        .unwrap_err();
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].field, "intervals[0]");
    }

    #[test]
    fn rejects_inverted_or_empty_intervals_and_bad_weekdays() {
        let errs =
            validate_week(&[iv(1, (13, 0), (9, 0)), iv(2, (9, 0), (9, 0)), iv(8, (9, 0), (10, 0))])
                .unwrap_err();
        let fields: Vec<_> = errs.iter().map(|e| e.field.as_str()).collect();
        assert_eq!(fields, ["intervals[0]", "intervals[1]", "intervals[2]"]);
    }

    #[test]
    fn caps_number_of_intervals() {
        let many: Vec<_> =
            (0..29).map(|i| iv(1 + (i % 7) as i16, (0, i as u32), (0, i as u32 + 1))).collect();
        assert!(validate_week(&many).is_err());
    }
}
