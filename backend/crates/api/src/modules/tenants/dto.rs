use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use super::domain::{BusinessType, validate_currency, validate_timezone};
use crate::validation::validate_display_name;

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct TenantResponse {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub business_type: BusinessType,
    pub timezone: String,
    pub currency: String,
    /// Cada cuántos minutos se ofrecen horas de inicio.
    pub slot_interval_minutes: i32,
    /// Antelación mínima para reservar, en minutos.
    pub min_advance_minutes: i32,
    /// Hasta cuántos días vista se puede reservar.
    pub max_advance_days: i32,
    /// Si es `true`, las reservas nuevas quedan pendientes hasta confirmarlas.
    pub require_booking_approval: bool,
    /// Enviar al cliente un recordatorio antes de la cita.
    pub reminders_enabled: bool,
    /// Cuántas horas antes se envía el recordatorio.
    pub reminder_hours_before: i32,
    /// Avisar al equipo de las reservas y cancelaciones de la página pública.
    pub notify_team: bool,
    /// Hasta cuántas horas antes de la cita puede el cliente cancelarla o cambiarla online (0 = hasta que empiece).
    pub customer_change_min_hours: i32,
    /// Cuántas veces puede el cliente cambiar la hora de una reserva (0 = no puede).
    pub customer_max_reschedules: i32,
    /// Cuántas horas puede elegir el cliente en una misma reserva online (1 a 4).
    pub max_public_slots: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Actualización parcial del perfil. El slug y el tipo de negocio no se cambian aquí.
#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateTenantRequest {
    #[validate(custom(function = "validate_display_name"))]
    pub name: Option<String>,
    #[validate(custom(function = "validate_timezone"))]
    pub timezone: Option<String>,
    #[validate(custom(function = "validate_currency"))]
    pub currency: Option<String>,
    #[validate(custom(function = "validate_slot_interval"))]
    pub slot_interval_minutes: Option<i32>,
    #[validate(range(min = 0, max = 10080, message = "Entre 0 minutos y 7 días"))]
    pub min_advance_minutes: Option<i32>,
    #[validate(range(min = 1, max = 365, message = "Entre 1 y 365 días"))]
    pub max_advance_days: Option<i32>,
    pub require_booking_approval: Option<bool>,
    pub reminders_enabled: Option<bool>,
    #[validate(range(min = 1, max = 72, message = "Entre 1 y 72 horas"))]
    pub reminder_hours_before: Option<i32>,
    pub notify_team: Option<bool>,
    #[validate(range(min = 0, max = 168, message = "Entre 0 y 168 horas"))]
    pub customer_change_min_hours: Option<i32>,
    #[validate(range(min = 0, max = 10, message = "Entre 0 y 10 veces"))]
    pub customer_max_reschedules: Option<i32>,
    #[validate(range(min = 1, max = 4, message = "Entre 1 y 4 horas"))]
    pub max_public_slots: Option<i32>,
}

/// Intervalos permitidos (deben coincidir con el CHECK de la base de datos).
pub const SLOT_INTERVALS: [i32; 6] = [5, 10, 15, 20, 30, 60];

fn validate_slot_interval(value: i32) -> Result<(), validator::ValidationError> {
    if SLOT_INTERVALS.contains(&value) {
        Ok(())
    } else {
        Err(validator::ValidationError::new("slot_interval")
            .with_message("Usa 5, 10, 15, 20, 30 o 60 minutos".into()))
    }
}
