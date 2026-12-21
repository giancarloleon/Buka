//! Reúne de la base de datos lo que necesita el motor (`domain`) y combina el
//! resultado de cada empleado. Lo usarán el panel y la página pública (F3.5).

use std::collections::BTreeMap;

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    domain::{DayRequest, LocalWindow, Span, available_starts, day_bounds},
    dto::{AvailabilityResponse, Slot},
};
use crate::error::{AppError, AppResult, FieldError};

#[derive(sqlx::FromRow)]
struct Settings {
    timezone: String,
    slot_interval_minutes: i32,
    min_advance_minutes: i32,
    max_advance_days: i32,
}

#[derive(sqlx::FromRow)]
struct ServiceRow {
    duration_minutes: i32,
    buffer_minutes: i32,
    is_active: bool,
}

#[derive(sqlx::FromRow)]
struct EmployeeRow {
    id: Uuid,
    branch_id: Uuid,
    timezone: String,
}

#[derive(sqlx::FromRow)]
struct WindowRow {
    owner_id: Uuid,
    opens_at: NaiveTime,
    closes_at: NaiveTime,
}

#[derive(sqlx::FromRow)]
struct BlockRow {
    branch_id: Uuid,
    employee_id: Option<Uuid>,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
}

pub struct Query {
    pub service_id: Uuid,
    pub date: NaiveDate,
    pub employee_id: Option<Uuid>,
    pub now: DateTime<Utc>,
}

pub async fn compute(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    q: Query,
) -> AppResult<AvailabilityResponse> {
    let settings: Settings = sqlx::query_as(
        "SELECT timezone, slot_interval_minutes, min_advance_minutes, max_advance_days FROM tenants WHERE id = $1",
    )
    .bind(tenant_id)
    .fetch_one(&mut *conn)
    .await?;

    let service: ServiceRow = sqlx::query_as(
        "SELECT duration_minutes, buffer_minutes, is_active FROM services WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(q.service_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(|| {
        AppError::Validation(vec![FieldError { field: "service_id".into(), message: "El servicio no existe".into() }])
    })?;

    // Empleados activos que realizan el servicio, con la zona horaria de su sucursal.
    let employees: Vec<EmployeeRow> = sqlx::query_as(
        "SELECT e.id, e.branch_id, b.timezone
         FROM employees e
         JOIN employee_services es ON es.tenant_id = e.tenant_id AND es.employee_id = e.id
         JOIN branches b ON b.tenant_id = e.tenant_id AND b.id = e.branch_id
         WHERE e.tenant_id = $1 AND es.service_id = $2 AND e.is_active
           AND ($3::uuid IS NULL OR e.id = $3)
         ORDER BY e.id",
    )
    .bind(tenant_id)
    .bind(q.service_id)
    .bind(q.employee_id)
    .fetch_all(&mut *conn)
    .await?;

    let display_tz = employees.first().map_or(settings.timezone.clone(), |e| e.timezone.clone());
    let empty =
        |timezone: String| AvailabilityResponse { date: q.date, timezone, slots: Vec::new() };
    if !service.is_active || employees.is_empty() {
        return Ok(empty(display_tz));
    }

    let weekday = i16::try_from(q.date.weekday().number_from_monday()).unwrap_or(1);
    let branch_ids: Vec<Uuid> = employees.iter().map(|e| e.branch_id).collect();
    let employee_ids: Vec<Uuid> = employees.iter().map(|e| e.id).collect();

    let business: Vec<WindowRow> = sqlx::query_as(
        "SELECT branch_id AS owner_id, opens_at, closes_at FROM business_hours
         WHERE tenant_id = $1 AND branch_id = ANY($2) AND weekday = $3",
    )
    .bind(tenant_id)
    .bind(&branch_ids)
    .bind(weekday)
    .fetch_all(&mut *conn)
    .await?;

    // Quién tiene horario propio (cualquier día) y sus tramos de este día.
    let with_schedule: Vec<Uuid> = sqlx::query_scalar(
        "SELECT DISTINCT employee_id FROM employee_schedules WHERE tenant_id = $1 AND employee_id = ANY($2)",
    )
    .bind(tenant_id)
    .bind(&employee_ids)
    .fetch_all(&mut *conn)
    .await?;
    let schedules: Vec<WindowRow> = sqlx::query_as(
        "SELECT employee_id AS owner_id, opens_at, closes_at FROM employee_schedules
         WHERE tenant_id = $1 AND employee_id = ANY($2) AND weekday = $3",
    )
    .bind(tenant_id)
    .bind(&employee_ids)
    .bind(weekday)
    .fetch_all(&mut *conn)
    .await?;

    // Bloqueos del día (con margen: las sucursales pueden tener zonas distintas).
    let margin = Duration::days(1);
    let day_start = q.date.and_hms_opt(0, 0, 0).map(|d| d.and_utc() - margin).unwrap_or(q.now);
    let day_end = day_start + Duration::days(1) + margin * 2;
    let blocks: Vec<BlockRow> = sqlx::query_as(
        "SELECT branch_id, employee_id, starts_at, ends_at FROM time_blocks
         WHERE tenant_id = $1 AND branch_id = ANY($2) AND starts_at < $4 AND ends_at > $3
           AND (employee_id IS NULL OR employee_id = ANY($5))",
    )
    .bind(tenant_id)
    .bind(&branch_ids)
    .bind(day_start)
    .bind(day_end)
    .bind(&employee_ids)
    .fetch_all(&mut *conn)
    .await?;

    // TODO(F3.4): añadir aquí las reservas pending/confirmed de cada empleado
    // (con su limpieza) a `busy`. Hasta entonces no existen reservas.

    let duration = Duration::minutes(i64::from(service.duration_minutes));
    let buffer = Duration::minutes(i64::from(service.buffer_minutes));
    let earliest = q.now + Duration::minutes(i64::from(settings.min_advance_minutes));
    let interval = u32::try_from(settings.slot_interval_minutes).unwrap_or(15);

    let mut by_start: BTreeMap<DateTime<Utc>, Vec<Uuid>> = BTreeMap::new();
    for employee in &employees {
        let tz: Tz = employee
            .timezone
            .parse()
            .map_err(|_| AppError::Internal("zona horaria inválida en BD".into()))?;

        // Ventana de reserva: desde hoy (local) hasta hoy + max_advance_days.
        let today = q.now.with_timezone(&tz).date_naive();
        if q.date < today || q.date > today + Duration::days(i64::from(settings.max_advance_days)) {
            continue;
        }
        if day_bounds(tz, q.date).is_none() {
            continue;
        }

        let business_windows: Vec<LocalWindow> = business
            .iter()
            .filter(|w| w.owner_id == employee.branch_id)
            .map(|w| (w.opens_at, w.closes_at))
            .collect();
        let schedule_windows: Vec<LocalWindow> = schedules
            .iter()
            .filter(|w| w.owner_id == employee.id)
            .map(|w| (w.opens_at, w.closes_at))
            .collect();
        let busy: Vec<Span> = blocks
            .iter()
            .filter(|b| {
                b.employee_id == Some(employee.id)
                    || (b.employee_id.is_none() && b.branch_id == employee.branch_id)
            })
            .map(|b| (b.starts_at, b.ends_at))
            .collect();

        let starts = available_starts(&DayRequest {
            date: q.date,
            tz,
            business: &business_windows,
            schedule: with_schedule.contains(&employee.id).then_some(schedule_windows.as_slice()),
            busy: &busy,
            duration,
            buffer,
            interval_minutes: interval,
            earliest,
        });
        for start in starts {
            by_start.entry(start).or_default().push(employee.id);
        }
    }

    let slots = by_start
        .into_iter()
        .map(|(starts_at, employee_ids)| Slot {
            starts_at,
            ends_at: starts_at + duration,
            employee_ids,
        })
        .collect();
    Ok(AvailabilityResponse { date: q.date, timezone: display_tz, slots })
}
