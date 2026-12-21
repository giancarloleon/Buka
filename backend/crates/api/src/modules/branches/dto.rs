use chrono::{DateTime, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use super::domain::Interval;
use crate::{modules::tenants::domain::validate_timezone, validation::validate_display_name};

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct BranchResponse {
    pub id: Uuid,
    pub name: String,
    pub address: Option<String>,
    pub phone: Option<String>,
    pub timezone: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateBranchRequest {
    #[validate(custom(function = "validate_display_name"))]
    pub name: String,
    #[validate(length(max = 300, message = "Máximo 300 caracteres"))]
    pub address: Option<String>,
    #[validate(length(max = 40, message = "Máximo 40 caracteres"))]
    pub phone: Option<String>,
    /// Si se omite, se usa la zona horaria de la empresa.
    #[validate(custom(function = "validate_timezone"))]
    pub timezone: Option<String>,
}

/// Actualización parcial. En los campos opcionales, `""` borra el valor.
#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateBranchRequest {
    #[validate(custom(function = "validate_display_name"))]
    pub name: Option<String>,
    #[validate(length(max = 300, message = "Máximo 300 caracteres"))]
    pub address: Option<String>,
    #[validate(length(max = 40, message = "Máximo 40 caracteres"))]
    pub phone: Option<String>,
    #[validate(custom(function = "validate_timezone"))]
    pub timezone: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema, sqlx::FromRow)]
#[serde(deny_unknown_fields)]
pub struct HoursInterval {
    /// 1 = lunes … 7 = domingo.
    pub weekday: i16,
    #[serde(with = "crate::serde_time")]
    #[schema(value_type = String, example = "09:00")]
    pub opens_at: NaiveTime,
    #[serde(with = "crate::serde_time")]
    #[schema(value_type = String, example = "19:00")]
    pub closes_at: NaiveTime,
}

impl From<HoursInterval> for Interval {
    fn from(h: HoursInterval) -> Self {
        Interval { weekday: h.weekday, opens_at: h.opens_at, closes_at: h.closes_at }
    }
}

/// Horario semanal completo: sustituye al anterior. Un día sin tramos está cerrado.
/// Las reglas (solapes, orden de horas) se validan en `domain::validate_week`.
#[derive(Debug, Deserialize, Serialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct BusinessHours {
    pub intervals: Vec<HoursInterval>,
}
