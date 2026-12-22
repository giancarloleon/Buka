//! Analítica avanzada del panel (F8, solo plan Pro).
//!
//! F8.1 — Ocupación: qué parte del horario abierto de cada recurso (empleado o
//! cancha) está reservada en un rango de fechas locales, en total, por recurso y
//! por día de la semana × hora local. El cálculo está en [`domain`].

pub mod domain;

use std::collections::{HashMap, HashSet};

use axum::{Json, Router, extract::State, routing::get};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, Utc};
use chrono_tz::Tz;
use serde::Serialize;
use sqlx::PgConnection;
use utoipa::ToSchema;
use uuid::Uuid;

use self::domain::{Usage, day_usage, hour_spans, local_midnight, merge, subtract, touching};
use crate::{
    authz::{Permission, TenantCtx},
    error::{AppError, AppResult},
    extract::ApiQuery,
    modules::{
        availability::domain::{LocalWindow, Span, working_spans},
        billing,
        dashboard::SummaryQuery,
    },
    state::AppState,
};

/// Minutos abiertos y reservados.
#[derive(Debug, Serialize, ToSchema)]
pub struct Minutes {
    /// Horario abierto (local ∩ empleado), sin los bloqueos.
    pub open_minutes: i64,
    /// Parte del horario abierto ocupada por reservas pendientes, confirmadas o completadas.
    pub booked_minutes: i64,
}

impl From<Usage> for Minutes {
    fn from(u: Usage) -> Self {
        Self { open_minutes: u.open_seconds / 60, booked_minutes: u.booked_seconds / 60 }
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct ResourceOccupancy {
    pub id: Uuid,
    pub name: String,
    #[serde(flatten)]
    pub minutes: Minutes,
}

/// Una celda del mapa de calor: día de la semana × hora local.
#[derive(Debug, Serialize, ToSchema)]
pub struct HeatCell {
    /// 1 = lunes … 7 = domingo.
    pub weekday: i16,
    /// Hora local de inicio, 0–23.
    pub hour: i16,
    #[serde(flatten)]
    pub minutes: Minutes,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Occupancy {
    pub timezone: String,
    #[schema(value_type = String)]
    pub from_date: NaiveDate,
    #[schema(value_type = String)]
    pub to_date: NaiveDate,
    pub totals: Minutes,
    /// Recursos activos, por nombre.
    pub by_resource: Vec<ResourceOccupancy>,
    /// Solo las celdas con horario abierto, ordenadas por día y hora.
    pub heatmap: Vec<HeatCell>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/analytics/occupancy", get(occupancy))
}

#[utoipa::path(get, path = "/api/v1/analytics/occupancy", tag = "analytics", params(SummaryQuery),
    responses((status = 200, body = Occupancy), (status = 400), (status = 402), (status = 403)))]
pub async fn occupancy(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ApiQuery(q): ApiQuery<SummaryQuery>,
) -> AppResult<Json<Occupancy>> {
    ctx.require(Permission::ReportsRead)?;
    q.validate()?;
    let mut tx = ctx.begin(&s.db).await?;
    billing::service::ensure_analytics(&mut tx, ctx.tenant_id).await?;
    let result = load(&mut tx, ctx.tenant_id, q.from_date, q.to_date).await?;
    tx.commit().await?;
    Ok(Json(result))
}

#[derive(sqlx::FromRow)]
struct EmployeeRow {
    id: Uuid,
    display_name: String,
    branch_id: Uuid,
    timezone: String,
}

#[derive(sqlx::FromRow)]
struct WindowRow {
    owner_id: Uuid,
    weekday: i16,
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

#[derive(sqlx::FromRow)]
struct BookingRow {
    employee_id: Uuid,
    starts_at: DateTime<Utc>,
    ends_at: DateTime<Utc>,
}

/// Ventanas locales de `owner` el día de la semana `weekday`.
fn windows_of(rows: &[WindowRow], owner: Uuid, weekday: i16) -> Vec<LocalWindow> {
    rows.iter()
        .filter(|w| w.owner_id == owner && w.weekday == weekday)
        .map(|w| (w.opens_at, w.closes_at))
        .collect()
}

async fn load(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
) -> AppResult<Occupancy> {
    let timezone: String = sqlx::query_scalar(
        "SELECT timezone FROM branches WHERE tenant_id = $1 ORDER BY created_at, id LIMIT 1",
    )
    .bind(tenant_id)
    .fetch_one(&mut *conn)
    .await?;

    let employees: Vec<EmployeeRow> = sqlx::query_as(
        "SELECT e.id, e.display_name, e.branch_id, b.timezone
         FROM employees e JOIN branches b ON b.tenant_id = e.tenant_id AND b.id = e.branch_id
         WHERE e.tenant_id = $1 AND e.is_active
         ORDER BY lower(e.display_name), e.id",
    )
    .bind(tenant_id)
    .fetch_all(&mut *conn)
    .await?;

    let business: Vec<WindowRow> = sqlx::query_as(
        "SELECT branch_id AS owner_id, weekday, opens_at, closes_at FROM business_hours WHERE tenant_id = $1",
    )
    .bind(tenant_id)
    .fetch_all(&mut *conn)
    .await?;
    let schedules: Vec<WindowRow> = sqlx::query_as(
        "SELECT employee_id AS owner_id, weekday, opens_at, closes_at FROM employee_schedules
         WHERE tenant_id = $1",
    )
    .bind(tenant_id)
    .fetch_all(&mut *conn)
    .await?;
    let with_schedule: HashSet<Uuid> = schedules.iter().map(|w| w.owner_id).collect();

    // Margen de dos días: cubre cualquier zona horaria de las sucursales.
    let margin = Duration::days(2);
    let lower = from.and_time(NaiveTime::MIN).and_utc() - margin;
    let upper = to.and_time(NaiveTime::MIN).and_utc() + Duration::days(1) + margin;
    let blocks: Vec<BlockRow> = sqlx::query_as(
        "SELECT branch_id, employee_id, starts_at, ends_at FROM time_blocks
         WHERE tenant_id = $1 AND starts_at < $3 AND ends_at > $2",
    )
    .bind(tenant_id)
    .bind(lower)
    .bind(upper)
    .fetch_all(&mut *conn)
    .await?;
    let bookings: Vec<BookingRow> = sqlx::query_as(
        "SELECT employee_id, starts_at, ends_at FROM bookings
         WHERE tenant_id = $1 AND status IN ('pending', 'confirmed', 'completed')
           AND starts_at < $3 AND ends_at > $2",
    )
    .bind(tenant_id)
    .bind(lower)
    .bind(upper)
    .fetch_all(&mut *conn)
    .await?;
    let mut bookings_of: HashMap<Uuid, Vec<Span>> = HashMap::new();
    for b in bookings {
        bookings_of.entry(b.employee_id).or_default().push((b.starts_at, b.ends_at));
    }

    let mut totals = Usage::default();
    let mut heat = [[Usage::default(); 24]; 7];
    let mut by_resource = Vec::with_capacity(employees.len());
    for e in employees {
        let tz: Tz = e
            .timezone
            .parse()
            .map_err(|_| AppError::Internal("zona horaria inválida en BD".into()))?;
        let own_blocks: Vec<Span> = merge(
            blocks
                .iter()
                .filter(|b| {
                    b.employee_id == Some(e.id)
                        || (b.employee_id.is_none() && b.branch_id == e.branch_id)
                })
                .map(|b| (b.starts_at, b.ends_at))
                .collect(),
        );
        let own_bookings = merge(bookings_of.remove(&e.id).unwrap_or_default());

        let mut usage = Usage::default();
        for date in from.iter_days().take_while(|d| *d <= to) {
            let weekday = i16::try_from(date.weekday().number_from_monday()).unwrap_or(1);
            let schedule =
                with_schedule.contains(&e.id).then(|| windows_of(&schedules, e.id, weekday));
            let open = working_spans(
                tz,
                date,
                &windows_of(&business, e.branch_id, weekday),
                schedule.as_deref(),
            );
            if open.is_empty() {
                continue;
            }
            let open = subtract(&merge(open), &own_blocks);
            let day = (local_midnight(tz, date), local_midnight(tz, date + Duration::days(1)));
            let cells = &mut heat[usize::try_from(weekday - 1).unwrap_or(0)];
            usage.add(day_usage(&open, touching(&own_bookings, day), &hour_spans(tz, date), cells));
        }
        totals.add(usage);
        by_resource.push(ResourceOccupancy {
            id: e.id,
            name: e.display_name,
            minutes: usage.into(),
        });
    }

    let heatmap = heat
        .iter()
        .zip(1i16..)
        .flat_map(|(hours, weekday)| {
            hours
                .iter()
                .zip(0i16..)
                .filter(|(u, _)| u.open_seconds > 0)
                .map(move |(u, hour)| HeatCell { weekday, hour, minutes: (*u).into() })
        })
        .collect();

    Ok(Occupancy {
        timezone,
        from_date: from,
        to_date: to,
        totals: totals.into(),
        by_resource,
        heatmap,
    })
}
