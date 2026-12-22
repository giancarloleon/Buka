//! Reúne de la base de datos lo que necesita el motor (`domain`): horarios,
//! bloqueos y reservas de un día. Lo usan el listado de horas libres y la
//! validación de reservas (crear y reprogramar).

use std::collections::BTreeMap;

use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use sqlx::PgConnection;
use uuid::Uuid;

use super::{
    domain::{DayRequest, LocalWindow, Span, available_starts},
    dto::{AvailabilityResponse, Slot},
};
use crate::{
    error::{AppError, AppResult, FieldError},
    modules::services::domain::{Rate, price_at},
};

#[derive(sqlx::FromRow)]
pub struct Settings {
    pub timezone: String,
    pub currency: String,
    pub slot_interval_minutes: i32,
    pub min_advance_minutes: i32,
    pub max_advance_days: i32,
    pub require_booking_approval: bool,
}

#[derive(sqlx::FromRow)]
pub struct ServiceInfo {
    pub name: String,
    pub duration_minutes: i32,
    pub buffer_minutes: i32,
    pub price_cents: i64,
    pub is_active: bool,
}

impl ServiceInfo {
    pub fn duration(&self) -> Duration {
        Duration::minutes(i64::from(self.duration_minutes))
    }
    pub fn buffer(&self) -> Duration {
        Duration::minutes(i64::from(self.buffer_minutes))
    }
}

/// Todo lo necesario para evaluar a un empleado un día concreto.
pub struct EmployeeDay {
    pub id: Uuid,
    pub branch_id: Uuid,
    pub tz: Tz,
    business: Vec<LocalWindow>,
    /// `None` = usa el horario del local.
    schedule: Option<Vec<LocalWindow>>,
    busy: Vec<Span>,
}

pub struct DayContext {
    pub date: NaiveDate,
    pub settings: Settings,
    pub service: ServiceInfo,
    pub employees: Vec<EmployeeDay>,
    /// Tarifas por franja del servicio para el día de la semana de `date` (F7.2).
    pub rates: Vec<Rate>,
}

impl DayContext {
    /// Petición para el motor. `earliest` = primer instante reservable.
    pub fn request<'a>(&'a self, e: &'a EmployeeDay, earliest: DateTime<Utc>) -> DayRequest<'a> {
        DayRequest {
            date: self.date,
            tz: e.tz,
            business: &e.business,
            schedule: e.schedule.as_deref(),
            busy: &e.busy,
            duration: self.service.duration(),
            buffer: self.service.buffer(),
            interval_minutes: u32::try_from(self.settings.slot_interval_minutes).unwrap_or(15),
            earliest,
        }
    }

    /// `true` si `date` está dentro de la ventana de reserva para clientes en la zona `tz`.
    pub fn within_booking_window(&self, tz: Tz, now: DateTime<Utc>) -> bool {
        let today = now.with_timezone(&tz).date_naive();
        self.date >= today
            && self.date <= today + Duration::days(i64::from(self.settings.max_advance_days))
    }

    pub fn earliest_for_customers(&self, now: DateTime<Utc>) -> DateTime<Utc> {
        now + Duration::minutes(i64::from(self.settings.min_advance_minutes))
    }

    /// Precio de una reserva que empieza en `start` (hora local de `tz`): la franja que
    /// la contiene o el precio base del servicio.
    pub fn price_at(&self, start: DateTime<Utc>, tz: Tz) -> i64 {
        let local = start.with_timezone(&tz);
        let weekday = i16::try_from(local.weekday().number_from_monday()).unwrap_or(1);
        price_at(self.service.price_cents, &self.rates, weekday, local.time())
    }

    /// Zona horaria del empleado (o de la empresa si no está en la lista).
    pub fn tz_of(&self, employee_id: Uuid) -> Tz {
        self.employees
            .iter()
            .find(|e| e.id == employee_id)
            .map(|e| e.tz)
            .or_else(|| self.settings.timezone.parse().ok())
            .unwrap_or(chrono_tz::UTC)
    }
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
struct BusyRow {
    branch_id: Uuid,
    employee_id: Option<Uuid>,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
}

pub fn service_not_found() -> AppError {
    AppError::Validation(vec![FieldError {
        field: "service_id".into(),
        message: "El servicio no existe".into(),
    }])
}

/// Carga el día `date` para los empleados activos que realizan `service_id`
/// (o solo `employee_id`). `exclude_booking` se ignora como ocupación (al
/// reprogramar, la reserva no debe chocar consigo misma).
pub async fn load_day(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    service_id: Uuid,
    date: NaiveDate,
    employee_id: Option<Uuid>,
    exclude_booking: Option<Uuid>,
) -> AppResult<DayContext> {
    let settings: Settings = sqlx::query_as(
        "SELECT timezone, currency, slot_interval_minutes, min_advance_minutes, max_advance_days,
                require_booking_approval
         FROM tenants WHERE id = $1",
    )
    .bind(tenant_id)
    .fetch_one(&mut *conn)
    .await?;

    let service: ServiceInfo = sqlx::query_as(
        "SELECT name, duration_minutes, buffer_minutes, price_cents, is_active
         FROM services WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(service_id)
    .fetch_optional(&mut *conn)
    .await?
    .ok_or_else(service_not_found)?;

    let rows: Vec<EmployeeRow> = sqlx::query_as(
        "SELECT e.id, e.branch_id, b.timezone
         FROM employees e
         JOIN employee_services es ON es.tenant_id = e.tenant_id AND es.employee_id = e.id
         JOIN branches b ON b.tenant_id = e.tenant_id AND b.id = e.branch_id
         WHERE e.tenant_id = $1 AND es.service_id = $2 AND e.is_active
           AND ($3::uuid IS NULL OR e.id = $3)
         ORDER BY lower(e.display_name), e.id",
    )
    .bind(tenant_id)
    .bind(service_id)
    .bind(employee_id)
    .fetch_all(&mut *conn)
    .await?;

    let weekday = i16::try_from(date.weekday().number_from_monday()).unwrap_or(1);
    let rates: Vec<Rate> = sqlx::query_as::<_, (i16, NaiveTime, NaiveTime, i64)>(
        "SELECT weekday, starts_at, ends_at, price_cents FROM service_rates
         WHERE tenant_id = $1 AND service_id = $2 AND weekday = $3",
    )
    .bind(tenant_id)
    .bind(service_id)
    .bind(weekday)
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(|(weekday, starts_at, ends_at, price_cents)| Rate {
        weekday,
        starts_at,
        ends_at,
        price_cents,
    })
    .collect();

    if rows.is_empty() {
        return Ok(DayContext { date, settings, service, employees: Vec::new(), rates });
    }

    let branch_ids: Vec<Uuid> = rows.iter().map(|e| e.branch_id).collect();
    let employee_ids: Vec<Uuid> = rows.iter().map(|e| e.id).collect();

    let business: Vec<WindowRow> = sqlx::query_as(
        "SELECT branch_id AS owner_id, opens_at, closes_at FROM business_hours
         WHERE tenant_id = $1 AND branch_id = ANY($2) AND weekday = $3",
    )
    .bind(tenant_id)
    .bind(&branch_ids)
    .bind(weekday)
    .fetch_all(&mut *conn)
    .await?;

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

    // Ocupaciones del día (con margen: las sucursales pueden tener zonas distintas):
    // bloqueos y reservas activas, estas con su limpieza incluida.
    let margin = Duration::days(1);
    let from =
        date.and_hms_opt(0, 0, 0).map(|d| d.and_utc() - margin).unwrap_or(DateTime::<Utc>::MIN_UTC);
    let to = from + Duration::days(1) + margin * 2;
    let busy: Vec<BusyRow> = sqlx::query_as(
        "SELECT branch_id, employee_id, starts_at, ends_at FROM time_blocks
         WHERE tenant_id = $1 AND branch_id = ANY($2) AND starts_at < $4 AND ends_at > $3
           AND (employee_id IS NULL OR employee_id = ANY($5))
         UNION ALL
         SELECT branch_id, employee_id, starts_at, occupied_until FROM bookings
         WHERE tenant_id = $1 AND employee_id = ANY($5) AND status IN ('pending', 'confirmed')
           AND starts_at < $4 AND occupied_until > $3
           AND ($6::uuid IS NULL OR id <> $6)",
    )
    .bind(tenant_id)
    .bind(&branch_ids)
    .bind(from)
    .bind(to)
    .bind(&employee_ids)
    .bind(exclude_booking)
    .fetch_all(&mut *conn)
    .await?;

    let mut employees = Vec::with_capacity(rows.len());
    for row in rows {
        let tz: Tz = row
            .timezone
            .parse()
            .map_err(|_| AppError::Internal("zona horaria inválida en BD".into()))?;
        let windows = |src: &[WindowRow], owner: Uuid| -> Vec<LocalWindow> {
            src.iter().filter(|w| w.owner_id == owner).map(|w| (w.opens_at, w.closes_at)).collect()
        };
        employees.push(EmployeeDay {
            id: row.id,
            branch_id: row.branch_id,
            tz,
            business: windows(&business, row.branch_id),
            schedule: with_schedule.contains(&row.id).then(|| windows(&schedules, row.id)),
            busy: busy
                .iter()
                .filter(|b| {
                    b.employee_id == Some(row.id)
                        || (b.employee_id.is_none() && b.branch_id == row.branch_id)
                })
                .map(|b| (b.starts_at, b.ends_at))
                .collect(),
        });
    }
    Ok(DayContext { date, settings, service, employees, rates })
}

pub struct Query {
    pub service_id: Uuid,
    pub date: NaiveDate,
    pub employee_id: Option<Uuid>,
    pub now: DateTime<Utc>,
}

/// Horas libres para clientes: respeta la antelación mínima y máxima.
pub async fn compute(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    q: Query,
) -> AppResult<AvailabilityResponse> {
    let day = load_day(conn, tenant_id, q.service_id, q.date, q.employee_id, None).await?;
    let timezone =
        day.employees.first().map_or(day.settings.timezone.clone(), |e| e.tz.name().to_string());
    if !day.service.is_active {
        return Ok(AvailabilityResponse { date: q.date, timezone, slots: Vec::new() });
    }

    let earliest = day.earliest_for_customers(q.now);
    let mut by_start: BTreeMap<DateTime<Utc>, Vec<Uuid>> = BTreeMap::new();
    for employee in &day.employees {
        if !day.within_booking_window(employee.tz, q.now) {
            continue;
        }
        for start in available_starts(&day.request(employee, earliest)) {
            by_start.entry(start).or_default().push(employee.id);
        }
    }

    let duration = day.service.duration();
    let slots = by_start
        .into_iter()
        .map(|(starts_at, employee_ids)| Slot {
            starts_at,
            ends_at: starts_at + duration,
            price_cents: day.price_at(starts_at, day.tz_of(employee_ids[0])),
            employee_ids,
        })
        .collect();
    Ok(AvailabilityResponse { date: q.date, timezone, slots })
}
