//! Casos de uso de las reservas fijas.
//!
//! Cada fecha se intenta crear con el motor normal (`create_booking`) dentro de un
//! *savepoint*: si no cabe (ocupada, bloqueada, fuera de horario, límite del plan) se
//! deshace solo esa fecha y se anota el motivo. La vista previa hace lo mismo y
//! deshace la transacción entera: así nunca se separan las reglas de la vista previa
//! y las de la creación.

use chrono::{DateTime, Duration, NaiveDate, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use sqlx::{Acquire, PgConnection, Postgres, Transaction};
use uuid::Uuid;

use super::dto::SeriesDate;
use crate::{
    error::{AppError, AppResult},
    modules::bookings::service::{Channel, CustomerRef, NewBookingInput, create_booking},
};

/// Lo que se repite cada semana.
pub struct Pattern<'a> {
    pub service_id: Uuid,
    pub employee_id: Uuid,
    pub first_date: NaiveDate,
    pub start_time: NaiveTime,
    pub weeks: i32,
    pub notes: Option<&'a str>,
}

impl Pattern<'_> {
    pub fn dates(&self) -> impl Iterator<Item = NaiveDate> + '_ {
        (0..self.weeks)
            .filter_map(|w| self.first_date.checked_add_signed(Duration::weeks(i64::from(w))))
    }
}

/// Motivo legible si el error significa «esta fecha no se puede»; `None` si es otro
/// error (datos incorrectos, base de datos…), que se propaga.
fn unavailable_reason(e: &AppError) -> Option<String> {
    match e {
        AppError::Conflict { message, .. } | AppError::PlanLimit(message) => Some(message.clone()),
        AppError::Validation(fields) => {
            fields.iter().find(|f| f.field == "starts_at").map(|f| f.message.clone())
        }
        _ => None,
    }
}

/// Zona horaria de la sucursal del empleado o cancha.
async fn employee_tz(conn: &mut PgConnection, tenant_id: Uuid, employee_id: Uuid) -> AppResult<Tz> {
    let tz: String = sqlx::query_scalar(
        "SELECT b.timezone FROM employees e
         JOIN branches b ON b.tenant_id = e.tenant_id AND b.id = e.branch_id
         WHERE e.tenant_id = $1 AND e.id = $2",
    )
    .bind(tenant_id)
    .bind(employee_id)
    .fetch_one(conn)
    .await?;
    Ok(tz.parse().unwrap_or(chrono_tz::UTC))
}

/// Intenta reservar cada fecha. Devuelve las creadas (con su reserva) y las saltadas.
#[allow(clippy::too_many_arguments)]
pub async fn book_dates(
    tx: &mut Transaction<'static, Postgres>,
    tenant_id: Uuid,
    user_id: Uuid,
    pattern: &Pattern<'_>,
    customer_id: Uuid,
    series_id: Option<Uuid>,
    now: DateTime<Utc>,
) -> AppResult<(Vec<(NaiveDate, Uuid)>, Vec<SeriesDate>)> {
    let tz = employee_tz(tx, tenant_id, pattern.employee_id).await?;
    let mut created = Vec::new();
    let mut skipped = Vec::new();
    for date in pattern.dates() {
        let local = date.and_time(pattern.start_time);
        let in_past =
            tz.from_local_datetime(&local).earliest().is_none_or(|t| t.with_timezone(&Utc) <= now);
        if in_past {
            skipped.push(SeriesDate {
                date,
                available: false,
                reason: Some("Fecha ya pasada".into()),
            });
            continue;
        }
        let mut savepoint = tx.begin().await?;
        let conn = savepoint.acquire().await?;
        let result = create_booking(
            conn,
            tenant_id,
            NewBookingInput {
                service_id: pattern.service_id,
                employee_id: Some(pattern.employee_id),
                customer: CustomerRef::Existing(customer_id),
                starts_at: local,
                notes: pattern.notes,
                channel: Channel::Staff { user_id },
                series_id,
                quiet: true,
            },
        )
        .await;
        match result {
            Ok(id) => {
                savepoint.commit().await?;
                created.push((date, id));
            }
            Err(e) => match unavailable_reason(&e) {
                Some(reason) => {
                    savepoint.rollback().await?;
                    skipped.push(SeriesDate { date, available: false, reason: Some(reason) });
                }
                None => return Err(e),
            },
        }
    }
    Ok((created, skipped))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_repeat_every_week() {
        let p = Pattern {
            service_id: Uuid::nil(),
            employee_id: Uuid::nil(),
            first_date: NaiveDate::from_ymd_opt(2027, 1, 26).unwrap(),
            start_time: NaiveTime::from_hms_opt(20, 0, 0).unwrap(),
            weeks: 3,
            notes: None,
        };
        let dates: Vec<String> = p.dates().map(|d| d.to_string()).collect();
        assert_eq!(dates, ["2027-01-26", "2027-02-02", "2027-02-09"]);
    }

    #[test]
    fn only_slot_problems_skip_a_date() {
        assert!(
            unavailable_reason(&AppError::Conflict { message: "ocupada".into(), field: None })
                .is_some()
        );
        assert!(unavailable_reason(&AppError::PlanLimit("límite".into())).is_some());
        let starts = AppError::Validation(vec![crate::error::FieldError {
            field: "starts_at".into(),
            message: "Fuera del horario".into(),
        }]);
        assert_eq!(unavailable_reason(&starts).as_deref(), Some("Fuera del horario"));
        let other = AppError::Validation(vec![crate::error::FieldError {
            field: "service_id".into(),
            message: "El servicio no existe".into(),
        }]);
        assert!(unavailable_reason(&other).is_none());
        assert!(unavailable_reason(&AppError::NotFound).is_none());
    }
}
