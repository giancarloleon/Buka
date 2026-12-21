use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::validation::validate_display_name;

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct ServiceResponse {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    /// Precio en la unidad mínima de la moneda de la empresa (p. ej. céntimos).
    pub price_cents: i64,
    pub duration_minutes: i32,
    /// Preparación o limpieza tras el servicio: ocupa agenda, no se cobra.
    pub buffer_minutes: i32,
    pub is_active: bool,
    /// Empleados que pueden realizar el servicio.
    pub employee_ids: Vec<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

const PRICE_MAX: i64 = 100_000_000;

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateServiceRequest {
    #[validate(custom(function = "validate_display_name"))]
    pub name: String,
    #[validate(length(max = 1000, message = "Máximo 1000 caracteres"))]
    pub description: Option<String>,
    #[validate(range(min = 0, max = PRICE_MAX, message = "Precio no válido"))]
    pub price_cents: i64,
    #[validate(range(min = 5, max = 720, message = "Entre 5 y 720 minutos"))]
    pub duration_minutes: i32,
    #[validate(range(min = 0, max = 240, message = "Entre 0 y 240 minutos"))]
    #[serde(default)]
    pub buffer_minutes: i32,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn default_true() -> bool {
    true
}

/// Actualización parcial. `description: ""` borra la descripción.
#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateServiceRequest {
    #[validate(custom(function = "validate_display_name"))]
    pub name: Option<String>,
    #[validate(length(max = 1000, message = "Máximo 1000 caracteres"))]
    pub description: Option<String>,
    #[validate(range(min = 0, max = PRICE_MAX, message = "Precio no válido"))]
    pub price_cents: Option<i64>,
    #[validate(range(min = 5, max = 720, message = "Entre 5 y 720 minutos"))]
    pub duration_minutes: Option<i32>,
    #[validate(range(min = 0, max = 240, message = "Entre 0 y 240 minutos"))]
    pub buffer_minutes: Option<i32>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ServiceEmployeesRequest {
    #[validate(length(max = 500, message = "Demasiados empleados"))]
    pub employee_ids: Vec<Uuid>,
}
