use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::validation::{validate_display_name, validate_email_or_empty};

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct EmployeeResponse {
    pub id: Uuid,
    pub branch_id: Uuid,
    /// Cuenta de usuario vinculada (si el empleado entra al panel).
    pub user_id: Option<Uuid>,
    pub display_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub is_active: bool,
    /// Servicios que realiza.
    pub service_ids: Vec<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateEmployeeRequest {
    pub branch_id: Uuid,
    #[validate(custom(function = "validate_display_name"))]
    pub display_name: String,
    #[validate(custom(function = "validate_email_or_empty"))]
    pub email: Option<String>,
    #[validate(length(max = 40, message = "Máximo 40 caracteres"))]
    pub phone: Option<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
    /// Servicios que realizará (opcional; se pueden asignar después).
    #[serde(default)]
    #[validate(length(max = 500, message = "Demasiados servicios"))]
    pub service_ids: Vec<Uuid>,
}

fn default_true() -> bool {
    true
}

/// Actualización parcial. En `email` y `phone`, `""` borra el valor.
#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateEmployeeRequest {
    pub branch_id: Option<Uuid>,
    #[validate(custom(function = "validate_display_name"))]
    pub display_name: Option<String>,
    #[validate(custom(function = "validate_email_or_empty"))]
    pub email: Option<String>,
    #[validate(length(max = 40, message = "Máximo 40 caracteres"))]
    pub phone: Option<String>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct EmployeeServicesRequest {
    #[validate(length(max = 500, message = "Demasiados servicios"))]
    pub service_ids: Vec<Uuid>,
}

/// Horario semanal propio del empleado (mismo formato que el del local).
/// Lista vacía = trabaja en el horario del local. Si tiene tramos, los días sin
/// tramos libra, y los huecos entre tramos de un día son sus descansos.
#[derive(Debug, Serialize, ToSchema)]
pub struct EmployeeScheduleResponse {
    pub intervals: Vec<crate::modules::branches::dto::HoursInterval>,
    /// `true` si usa el horario del local (no tiene horario propio).
    pub uses_business_hours: bool,
}
