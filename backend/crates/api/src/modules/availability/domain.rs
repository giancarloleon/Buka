//! Motor de disponibilidad: calcula las horas de inicio libres de un empleado
//! en un día. Función pura (sin base de datos ni reloj): todo entra por
//! parámetro, así que se prueba con precisión, incluidos los cambios de hora.
//!
//! Reglas:
//! 1. Ventanas de trabajo = horario del local ∩ horario del empleado (si tiene).
//! 2. Las horas de inicio siguen una rejilla desde medianoche local
//!    (cada `interval` minutos): 9:00, 9:15, 9:30…
//! 3. El servicio (`duration`) debe caber entero dentro de la ventana. La
//!    limpieza (`buffer`) puede pasar del cierre, pero no pisar otra ocupación.
//! 4. El tramo ocupado `[inicio, inicio + duration + buffer)` no puede solaparse
//!    con bloqueos ni con otras reservas (`busy`).
//! 5. Antelación: inicio ≥ `earliest`.
//!
//! Zonas horarias: las ventanas se definen en hora local de la sucursal y se
//! convierten a instantes UTC para ese día concreto. Las duraciones se miden en
//! tiempo absoluto, de modo que un servicio de 60 min dura 60 min aunque esa
//! noche cambie la hora. Una hora local que no existe (salto de primavera) no
//! se ofrece; una que existe dos veces (otoño) se ofrece una vez, la primera.

use chrono::{DateTime, Duration, LocalResult, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;

/// Tramo local `[desde, hasta)`.
pub type LocalWindow = (NaiveTime, NaiveTime);
/// Tramo absoluto `[desde, hasta)`.
pub type Span = (DateTime<Utc>, DateTime<Utc>);

pub struct DayRequest<'a> {
    pub date: NaiveDate,
    pub tz: Tz,
    /// Horario del local para el día de la semana de `date`.
    pub business: &'a [LocalWindow],
    /// Horario del empleado ese día. `None` = no tiene horario propio (usa el del local).
    pub schedule: Option<&'a [LocalWindow]>,
    /// Bloqueos y reservas existentes (con su limpieza incluida).
    pub busy: &'a [Span],
    pub duration: Duration,
    pub buffer: Duration,
    pub interval_minutes: u32,
    /// Primer instante reservable (ahora + antelación mínima).
    pub earliest: DateTime<Utc>,
}

/// Ventanas de trabajo del día como instantes UTC, junto a sus límites locales
/// (los locales sirven para generar la rejilla).
fn working_windows(req: &DayRequest<'_>) -> Vec<(LocalWindow, Span)> {
    resolve_windows(req.tz, req.date, req.business, req.schedule)
}

fn resolve_windows(
    tz: Tz,
    date: NaiveDate,
    business: &[LocalWindow],
    schedule: Option<&[LocalWindow]>,
) -> Vec<(LocalWindow, Span)> {
    let windows = match schedule {
        Some(schedule) => intersect(business, schedule),
        None => business.to_vec(),
    };
    windows
        .into_iter()
        .filter_map(|(open, close)| {
            let start = resolve_bound(tz, date.and_time(open))?;
            let end = resolve_bound(tz, date.and_time(close))?;
            Some(((open, close), (start, end)))
        })
        .collect()
}

/// Ventanas de trabajo de un día como instantes UTC: horario del local ∩ horario
/// del empleado (si tiene). Las usa también la analítica de ocupación (F8.1).
pub fn working_spans(
    tz: Tz,
    date: NaiveDate,
    business: &[LocalWindow],
    schedule: Option<&[LocalWindow]>,
) -> Vec<Span> {
    resolve_windows(tz, date, business, schedule).into_iter().map(|(_, span)| span).collect()
}

/// Motivo por el que una hora concreta no se puede reservar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    /// Fuera del horario (del local o del empleado) o no cabe antes del cierre.
    OutsideHours,
    /// Se solapa con un bloqueo u otra reserva.
    Conflict,
    /// Antes de la antelación mínima.
    TooSoon,
}

/// Comprueba si una hora de inicio concreta es reservable. No exige que esté
/// en la rejilla: el personal puede reservar a las 9:10.
pub fn check_start(req: &DayRequest<'_>, start: DateTime<Utc>) -> Result<(), Unavailable> {
    if start < req.earliest {
        return Err(Unavailable::TooSoon);
    }
    let service_end = start + req.duration;
    let fits = working_windows(req).iter().any(|(_, (ws, we))| start >= *ws && service_end <= *we);
    if !fits {
        return Err(Unavailable::OutsideHours);
    }
    let occupied = (start, service_end + req.buffer);
    if req.busy.iter().any(|b| overlaps(occupied, *b)) {
        return Err(Unavailable::Conflict);
    }
    Ok(())
}

/// Horas de inicio disponibles, ordenadas y sin duplicados.
pub fn available_starts(req: &DayRequest<'_>) -> Vec<DateTime<Utc>> {
    let step = i64::from(req.interval_minutes.max(1));
    let mut starts = Vec::new();
    for ((open, close), _) in working_windows(req) {
        // Primera hora de la rejilla ≥ apertura (minutos desde medianoche local).
        let open_min = i64::from(minutes_of_day(open));
        let mut minute = (open_min + step - 1) / step * step;
        while minute < i64::from(minutes_of_day(close)) {
            let local = req.date.and_hms_opt(0, 0, 0).map(|m| m + Duration::minutes(minute));
            minute += step;
            // Hora local inexistente (salto de primavera): no se ofrece.
            let Some(start) = local.and_then(|l| resolve_exact(req.tz, l)) else {
                continue;
            };
            if check_start(req, start).is_ok() {
                starts.push(start);
            }
        }
    }
    starts.sort_unstable();
    starts.dedup();
    starts
}

/// Intersección de dos listas de tramos locales.
pub fn intersect(a: &[LocalWindow], b: &[LocalWindow]) -> Vec<LocalWindow> {
    let mut out = Vec::new();
    for &(a0, a1) in a {
        for &(b0, b1) in b {
            let (from, to) = (a0.max(b0), a1.min(b1));
            if from < to {
                out.push((from, to));
            }
        }
    }
    out.sort_unstable();
    out
}

/// `[a0, a1)` y `[b0, b1)` se solapan (tocarse en un extremo no cuenta).
pub fn overlaps(a: Span, b: Span) -> bool {
    a.0 < b.1 && b.0 < a.1
}

/// Instante UTC de los límites del día local `date` (para cargar bloqueos).
pub fn day_bounds(tz: Tz, date: NaiveDate) -> Option<Span> {
    let start = resolve_bound(tz, date.and_hms_opt(0, 0, 0)?)?;
    let end = resolve_bound(tz, date.succ_opt()?.and_hms_opt(0, 0, 0)?)?;
    Some((start, end))
}

fn minutes_of_day(t: NaiveTime) -> u32 {
    use chrono::Timelike;
    t.hour() * 60 + t.minute()
}

/// Hora local exacta → UTC. `None` si no existe ese día.
fn resolve_exact(tz: Tz, local: NaiveDateTime) -> Option<DateTime<Utc>> {
    match tz.from_local_datetime(&local) {
        LocalResult::Single(t) => Some(t.with_timezone(&Utc)),
        LocalResult::Ambiguous(first, _) => Some(first.with_timezone(&Utc)),
        LocalResult::None => None,
    }
}

/// Como `resolve_exact`, pero si la hora cae en el salto de primavera se usa
/// el primer instante válido posterior (los saltos duran como mucho una hora).
pub fn resolve_bound(tz: Tz, local: NaiveDateTime) -> Option<DateTime<Utc>> {
    resolve_exact(tz, local)
        .or_else(|| (1..=60).find_map(|m| resolve_exact(tz, local + Duration::minutes(m))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(h: u32, m: u32) -> NaiveTime {
        NaiveTime::from_hms_opt(h, m, 0).unwrap()
    }
    fn d(y: i32, mo: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, mo, day).unwrap()
    }
    fn at(tz: Tz, date: NaiveDate, h: u32, m: u32) -> DateTime<Utc> {
        tz.from_local_datetime(&date.and_time(t(h, m))).earliest().unwrap().with_timezone(&Utc)
    }
    /// Horas locales "HH:MM" de los resultados, para leer los tests con facilidad.
    fn hhmm(tz: Tz, starts: &[DateTime<Utc>]) -> Vec<String> {
        starts.iter().map(|s| s.with_timezone(&tz).format("%H:%M").to_string()).collect()
    }

    const LIMA: Tz = chrono_tz::America::Lima;
    const MADRID: Tz = chrono_tz::Europe::Madrid;

    fn base<'a>(business: &'a [LocalWindow], date: NaiveDate) -> DayRequest<'a> {
        DayRequest {
            date,
            tz: LIMA,
            business,
            schedule: None,
            busy: &[],
            duration: Duration::minutes(30),
            buffer: Duration::zero(),
            interval_minutes: 30,
            earliest: DateTime::<Utc>::MIN_UTC,
        }
    }

    #[test]
    fn simple_day_on_the_grid() {
        let business = [(t(9, 0), t(11, 0))];
        let req = base(&business, d(2027, 1, 4));
        assert_eq!(hhmm(LIMA, &available_starts(&req)), ["09:00", "09:30", "10:00", "10:30"]);
    }

    #[test]
    fn service_must_fit_before_closing_but_buffer_may_not() {
        let business = [(t(9, 0), t(10, 0))];
        let mut req = base(&business, d(2027, 1, 4));
        req.duration = Duration::minutes(45);
        req.buffer = Duration::minutes(15);
        req.interval_minutes = 15;
        // 9:00 y 9:15 caben (terminan 9:45 y 10:00); 9:30 terminaría 10:15.
        assert_eq!(hhmm(LIMA, &available_starts(&req)), ["09:00", "09:15"]);
    }

    #[test]
    fn grid_is_aligned_to_midnight_not_to_opening() {
        let business = [(t(9, 10), t(10, 0))];
        let mut req = base(&business, d(2027, 1, 4));
        req.interval_minutes = 15;
        req.duration = Duration::minutes(15);
        assert_eq!(hhmm(LIMA, &available_starts(&req)), ["09:15", "09:30", "09:45"]);
    }

    #[test]
    fn employee_schedule_is_intersected_and_gaps_are_breaks() {
        let business = [(t(9, 0), t(19, 0))];
        let schedule = [(t(8, 0), t(10, 0)), (t(11, 0), t(12, 0))]; // descanso 10–11
        let mut req = base(&business, d(2027, 1, 4));
        req.schedule = Some(&schedule);
        req.duration = Duration::minutes(60);
        req.interval_minutes = 30;
        assert_eq!(hhmm(LIMA, &available_starts(&req)), ["09:00", "11:00"]);
    }

    #[test]
    fn empty_schedule_means_day_off() {
        let business = [(t(9, 0), t(19, 0))];
        let mut req = base(&business, d(2027, 1, 4));
        req.schedule = Some(&[]);
        assert!(available_starts(&req).is_empty());
    }

    #[test]
    fn busy_spans_and_buffer_block_slots() {
        let business = [(t(9, 0), t(12, 0))];
        let date = d(2027, 1, 4);
        let busy = [(at(LIMA, date, 10, 0), at(LIMA, date, 10, 30))];
        let mut req = base(&business, date);
        req.busy = &busy;
        req.buffer = Duration::minutes(10);
        // 9:30 + 30 min + 10 de limpieza = 10:10 → pisa la ocupación de las 10:00.
        assert_eq!(hhmm(LIMA, &available_starts(&req)), ["09:00", "10:30", "11:00", "11:30"]);
    }

    #[test]
    fn touching_spans_do_not_conflict() {
        let business = [(t(9, 0), t(11, 0))];
        let date = d(2027, 1, 4);
        let busy = [(at(LIMA, date, 9, 30), at(LIMA, date, 10, 0))];
        let mut req = base(&business, date);
        req.busy = &busy;
        assert_eq!(hhmm(LIMA, &available_starts(&req)), ["09:00", "10:00", "10:30"]);
    }

    #[test]
    fn earliest_applies_minimum_advance() {
        let business = [(t(9, 0), t(12, 0))];
        let date = d(2027, 1, 4);
        let mut req = base(&business, date);
        req.earliest = at(LIMA, date, 10, 5);
        assert_eq!(hhmm(LIMA, &available_starts(&req)), ["10:30", "11:00", "11:30"]);
    }

    #[test]
    fn split_business_hours() {
        let business = [(t(9, 0), t(10, 0)), (t(15, 0), t(16, 0))];
        let req = base(&business, d(2027, 1, 4));
        assert_eq!(hhmm(LIMA, &available_starts(&req)), ["09:00", "09:30", "15:00", "15:30"]);
    }

    /// Madrid, 28 de marzo de 2027: a las 02:00 los relojes saltan a las 03:00.
    #[test]
    fn spring_forward_skips_nonexistent_times_and_uses_real_durations() {
        let date = d(2027, 3, 28);
        let business = [(t(1, 0), t(4, 0))];
        let mut req = base(&business, date);
        req.tz = MADRID;
        req.duration = Duration::minutes(60);
        // 02:00 y 02:30 no existen. 01:30 + 60 min reales = 03:30 local (cabe).
        // El tramo real es 01:00–04:00 local = solo 2 horas absolutas.
        assert_eq!(hhmm(MADRID, &available_starts(&req)), ["01:00", "01:30", "03:00"]);
        let starts = available_starts(&req);
        assert_eq!(starts[1] + Duration::minutes(60), at(MADRID, date, 3, 30));
    }

    /// Madrid, 31 de octubre de 2027: a las 03:00 los relojes vuelven a las 02:00.
    #[test]
    fn fall_back_offers_repeated_times_once() {
        let date = d(2027, 10, 31);
        let business = [(t(1, 0), t(4, 0))];
        let mut req = base(&business, date);
        req.tz = MADRID;
        let local = hhmm(MADRID, &available_starts(&req));
        let mut unique = local.clone();
        unique.dedup();
        assert_eq!(local, unique, "sin horas duplicadas");
        assert!(local.contains(&"02:30".to_string()));
        assert_eq!(local.last().map(String::as_str), Some("03:30"));
    }

    #[test]
    fn day_bounds_cover_25_hours_on_fall_back_day() {
        let (start, end) = day_bounds(MADRID, d(2027, 10, 31)).unwrap();
        assert_eq!(end - start, Duration::hours(25));
        let (start, end) = day_bounds(MADRID, d(2027, 3, 28)).unwrap();
        assert_eq!(end - start, Duration::hours(23));
    }

    #[test]
    fn check_start_reports_the_reason() {
        let business = [(t(9, 0), t(12, 0))];
        let date = d(2027, 1, 4);
        let busy = [(at(LIMA, date, 10, 0), at(LIMA, date, 10, 30))];
        let mut req = base(&business, date);
        req.busy = &busy;
        req.earliest = at(LIMA, date, 9, 0);

        assert_eq!(
            check_start(&req, at(LIMA, date, 9, 10)),
            Ok(()),
            "fuera de rejilla está permitido"
        );
        assert_eq!(check_start(&req, at(LIMA, date, 8, 30)), Err(Unavailable::TooSoon));
        assert_eq!(check_start(&req, at(LIMA, date, 11, 45)), Err(Unavailable::OutsideHours));
        assert_eq!(check_start(&req, at(LIMA, date, 9, 45)), Err(Unavailable::Conflict));
    }

    #[test]
    fn intersect_windows() {
        let a = [(t(9, 0), t(13, 0)), (t(15, 0), t(19, 0))];
        let b = [(t(12, 0), t(16, 0))];
        assert_eq!(intersect(&a, &b), vec![(t(12, 0), t(13, 0)), (t(15, 0), t(16, 0))]);
        assert!(intersect(&a, &[]).is_empty());
    }
}
