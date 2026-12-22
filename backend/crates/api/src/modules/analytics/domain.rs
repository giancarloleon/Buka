//! Cálculo puro de la ocupación (F8.1): qué parte del horario abierto de cada
//! recurso está reservada, en total y por hora local. Sin base de datos ni reloj.
//!
//! - **Horario abierto** = ventanas de trabajo del motor de disponibilidad
//!   (local ∩ empleado) menos los bloqueos.
//! - **Reservado** = la parte de las reservas (sin la limpieza) que cae dentro
//!   del horario abierto. Una reserva fuera de horario no cuenta, así que la
//!   ocupación nunca pasa del 100 %.
//! - Se mide en tiempo absoluto: el día del cambio de hora tiene 23 o 25 horas, y
//!   la hora local que se repite en otoño suma las dos (la que no existe en
//!   primavera, ninguna).

use chrono::{DateTime, Duration, NaiveDate, Utc};
use chrono_tz::Tz;

use crate::modules::availability::domain::{Span, resolve_bound};

/// Segundos abiertos y reservados.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub open_seconds: i64,
    pub booked_seconds: i64,
}

impl Usage {
    pub fn add(&mut self, other: Usage) {
        self.open_seconds += other.open_seconds;
        self.booked_seconds += other.booked_seconds;
    }
}

/// Ordena y une los tramos que se solapan o se tocan.
pub fn merge(mut spans: Vec<Span>) -> Vec<Span> {
    spans.retain(|(s, e)| s < e);
    spans.sort_unstable();
    let mut out: Vec<Span> = Vec::with_capacity(spans.len());
    for (s, e) in spans {
        match out.last_mut() {
            Some(last) if s <= last.1 => last.1 = last.1.max(e),
            _ => out.push((s, e)),
        }
    }
    out
}

/// `spans` sin la parte cubierta por `holes`.
pub fn subtract(spans: &[Span], holes: &[Span]) -> Vec<Span> {
    let mut out = Vec::new();
    for &span in spans {
        let mut pieces = vec![span];
        for &(hs, he) in holes {
            pieces = pieces
                .into_iter()
                .flat_map(|(s, e)| {
                    if he <= s || hs >= e {
                        return vec![(s, e)];
                    }
                    let mut kept = Vec::with_capacity(2);
                    if s < hs {
                        kept.push((s, hs));
                    }
                    if he < e {
                        kept.push((he, e));
                    }
                    kept
                })
                .collect();
        }
        out.extend(pieces);
    }
    out
}

/// Parte común de dos tramos, si la hay.
fn intersection(a: Span, b: Span) -> Option<Span> {
    let (s, e) = (a.0.max(b.0), a.1.min(b.1));
    (s < e).then_some((s, e))
}

fn seconds(span: Option<Span>) -> i64 {
    span.map_or(0, |(s, e)| (e - s).num_seconds())
}

/// Tramo UTC de cada hora local del día (índice = hora 0–23). `None` si esa hora
/// no existe (salto de primavera). La hora que se repite en otoño dura dos.
pub fn hour_spans(tz: Tz, date: NaiveDate) -> [Option<Span>; 24] {
    let midnight = date.and_hms_opt(0, 0, 0);
    let bound = |h: i64| midnight.and_then(|m| resolve_bound(tz, m + Duration::hours(h)));
    std::array::from_fn(|h| {
        let h = h as i64;
        let (start, end) = (bound(h)?, bound(h + 1)?);
        (start < end).then_some((start, end))
    })
}

/// Suma a `cells` (por hora local) el horario abierto y lo reservado de un recurso
/// en un día, y devuelve el total del día. `open` y `bookings` deben venir de
/// [`merge`] (ordenados y sin solaparse), para no contar dos veces.
pub fn day_usage(
    open: &[Span],
    bookings: &[Span],
    hours: &[Option<Span>; 24],
    cells: &mut [Usage; 24],
) -> Usage {
    let mut total = Usage::default();
    for &window in open {
        let booked: Vec<Span> = bookings.iter().filter_map(|&b| intersection(b, window)).collect();
        for (cell, hour) in cells.iter_mut().zip(hours) {
            let Some(hour) = *hour else { continue };
            let open_s = seconds(intersection(window, hour));
            if open_s == 0 {
                continue;
            }
            let booked_s: i64 = booked.iter().map(|&b| seconds(intersection(b, hour))).sum();
            let usage = Usage { open_seconds: open_s, booked_seconds: booked_s };
            cell.add(usage);
            total.add(usage);
        }
    }
    total
}

/// Reservas (ordenadas y sin solaparse) que tocan `window`.
pub fn touching(bookings: &[Span], window: Span) -> &[Span] {
    let from = bookings.partition_point(|b| b.1 <= window.0);
    let to = bookings.partition_point(|b| b.0 < window.1);
    &bookings[from..to.max(from)]
}

/// Primer instante UTC del día local `date` (o, si no se puede calcular, la medianoche UTC).
pub fn local_midnight(tz: Tz, date: NaiveDate) -> DateTime<Utc> {
    date.and_hms_opt(0, 0, 0)
        .and_then(|m| resolve_bound(tz, m))
        .unwrap_or_else(|| date.and_time(chrono::NaiveTime::MIN).and_utc())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    const LIMA: Tz = chrono_tz::America::Lima;
    const MADRID: Tz = chrono_tz::Europe::Madrid;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }
    fn at(tz: Tz, date: NaiveDate, h: u32, m: u32) -> DateTime<Utc> {
        tz.from_local_datetime(&date.and_hms_opt(h, m, 0).unwrap())
            .earliest()
            .unwrap()
            .with_timezone(&Utc)
    }
    fn span(tz: Tz, date: NaiveDate, from: (u32, u32), to: (u32, u32)) -> Span {
        (at(tz, date, from.0, from.1), at(tz, date, to.0, to.1))
    }

    #[test]
    fn merge_joins_overlapping_and_touching_spans() {
        let day = d(2027, 3, 1);
        let merged = merge(vec![
            span(LIMA, day, (10, 0), (11, 0)),
            span(LIMA, day, (9, 0), (10, 0)),
            span(LIMA, day, (10, 30), (12, 0)),
            span(LIMA, day, (14, 0), (15, 0)),
        ]);
        assert_eq!(
            merged,
            vec![span(LIMA, day, (9, 0), (12, 0)), span(LIMA, day, (14, 0), (15, 0))]
        );
    }

    #[test]
    fn subtract_cuts_holes_out_of_spans() {
        let day = d(2027, 3, 1);
        let open = [span(LIMA, day, (9, 0), (13, 0))];
        let holes = [span(LIMA, day, (10, 0), (11, 0)), span(LIMA, day, (12, 30), (14, 0))];
        assert_eq!(
            subtract(&open, &holes),
            vec![span(LIMA, day, (9, 0), (10, 0)), span(LIMA, day, (11, 0), (12, 30))]
        );
        // Un bloqueo que cubre todo deja el día cerrado.
        assert!(subtract(&open, &[span(LIMA, day, (0, 0), (23, 0))]).is_empty());
    }

    #[test]
    fn usage_counts_only_bookings_inside_open_hours() {
        let day = d(2027, 3, 1);
        let open = [span(LIMA, day, (9, 0), (12, 0))];
        // 8:30–9:30 (solo cuenta media hora) y 10:00–11:00.
        let bookings = [span(LIMA, day, (8, 30), (9, 30)), span(LIMA, day, (10, 0), (11, 0))];
        let mut cells = [Usage::default(); 24];
        let total = day_usage(&open, &bookings, &hour_spans(LIMA, day), &mut cells);
        assert_eq!(total, Usage { open_seconds: 3 * 3600, booked_seconds: 90 * 60 });
        assert_eq!(cells[8], Usage::default());
        assert_eq!(cells[9], Usage { open_seconds: 3600, booked_seconds: 1800 });
        assert_eq!(cells[10], Usage { open_seconds: 3600, booked_seconds: 3600 });
        assert_eq!(cells[11], Usage { open_seconds: 3600, booked_seconds: 0 });
    }

    #[test]
    fn hours_follow_daylight_saving_changes() {
        // Primavera en Madrid (28-03-2027): de 2:00 se pasa a 3:00.
        let spring = hour_spans(MADRID, d(2027, 3, 28));
        assert_eq!(spring[2], None);
        assert_eq!(spring.iter().flatten().map(|&s| seconds(Some(s))).sum::<i64>(), 23 * 3600);
        // Otoño (31-10-2027): las 2:00 se repiten y esa hora local dura dos.
        let autumn = hour_spans(MADRID, d(2027, 10, 31));
        assert_eq!(seconds(autumn[2]), 2 * 3600);
        assert_eq!(autumn.iter().flatten().map(|&s| seconds(Some(s))).sum::<i64>(), 25 * 3600);
        // Lima no cambia de hora.
        assert!(hour_spans(LIMA, d(2027, 3, 28)).iter().all(|h| seconds(*h) == 3600));
    }

    #[test]
    fn touching_finds_bookings_that_overlap_a_window() {
        let day = d(2027, 3, 1);
        let bookings = merge(vec![
            span(LIMA, day, (8, 0), (9, 0)),
            span(LIMA, day, (10, 0), (11, 0)),
            span(LIMA, day, (13, 0), (14, 0)),
        ]);
        let found = touching(&bookings, span(LIMA, day, (9, 0), (13, 0)));
        assert_eq!(found, &[span(LIMA, day, (10, 0), (11, 0))]);
        assert!(touching(&bookings, span(LIMA, day, (15, 0), (16, 0))).is_empty());
    }
}
