use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

use crate::validation::{validate_display_name, validate_email_or_empty};

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct CustomerResponse {
    pub id: Uuid,
    pub full_name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub notes: Option<String>,
    /// Reservas totales (cualquier estado).
    pub bookings_count: i64,
    /// Inicio de la última reserva, si la hay.
    pub last_booking_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateCustomerRequest {
    #[validate(custom(function = "validate_display_name"))]
    pub full_name: String,
    #[validate(custom(function = "validate_email_or_empty"))]
    pub email: Option<String>,
    #[validate(length(max = 40, message = "Máximo 40 caracteres"))]
    pub phone: Option<String>,
    #[validate(length(max = 1000, message = "Máximo 1000 caracteres"))]
    pub notes: Option<String>,
}

/// Actualización parcial. En los campos opcionales, `""` borra el valor.
#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct UpdateCustomerRequest {
    #[validate(custom(function = "validate_display_name"))]
    pub full_name: Option<String>,
    #[validate(custom(function = "validate_email_or_empty"))]
    pub email: Option<String>,
    #[validate(length(max = 40, message = "Máximo 40 caracteres"))]
    pub phone: Option<String>,
    #[validate(length(max = 1000, message = "Máximo 1000 caracteres"))]
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListCustomersQuery {
    /// Busca en nombre, email o teléfono.
    pub q: Option<String>,
}
