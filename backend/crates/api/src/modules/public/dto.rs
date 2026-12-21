//! Contrato de la página pública. Solo lo imprescindible: nada de emails o
//! teléfonos de empleados, ni datos de otros clientes.

use chrono::{DateTime, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

use crate::{
    modules::{bookings::domain::BookingStatus, tenants::domain::BusinessType},
    validation::{validate_display_name, validate_email_or_empty},
};

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct PublicBusiness {
    pub name: String,
    pub slug: String,
    pub business_type: BusinessType,
    pub timezone: String,
    pub currency: String,
    /// Hasta cuántos días vista se puede reservar (para el selector de fecha).
    pub max_advance_days: i32,
    pub address: Option<String>,
    pub phone: Option<String>,
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct PublicService {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub price_cents: i64,
    pub duration_minutes: i32,
    /// Empleados que lo realizan (solo activos).
    pub employee_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct PublicEmployee {
    pub id: Uuid,
    pub display_name: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PublicProfile {
    pub business: PublicBusiness,
    /// Servicios activos con al menos un empleado activo.
    pub services: Vec<PublicService>,
    pub employees: Vec<PublicEmployee>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PublicCustomer {
    #[validate(custom(function = "validate_display_name"))]
    pub full_name: String,
    /// Obligatorio: el negocio necesita poder contactar al cliente.
    #[validate(length(min = 6, max = 40, message = "Indica un teléfono válido"))]
    pub phone: String,
    /// Opcional: si se indica, se envía la confirmación por email.
    #[validate(custom(function = "validate_email_or_empty"))]
    pub email: Option<String>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PublicBookingRequest {
    pub service_id: Uuid,
    /// Sin empleado: el primero libre.
    pub employee_id: Option<Uuid>,
    /// Una de las horas ofrecidas, en hora local del negocio.
    #[serde(deserialize_with = "crate::serde_time::local_datetime::deserialize")]
    #[schema(value_type = String, example = "2027-01-04T09:30")]
    pub starts_at: NaiveDateTime,
    #[validate(nested)]
    pub customer: PublicCustomer,
    #[validate(length(max = 500, message = "Máximo 500 caracteres"))]
    pub notes: Option<String>,
}

/// Resumen de una reserva para el cliente.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct PublicBookingView {
    pub id: Uuid,
    pub status: BookingStatus,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub timezone: String,
    pub business_name: String,
    pub service_name: String,
    pub employee_name: String,
    pub customer_name: String,
    pub price_cents: i64,
    pub currency: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PublicBookingCreated {
    #[serde(flatten)]
    pub booking: PublicBookingView,
    /// Token secreto del enlace "gestionar mi reserva". Solo se devuelve aquí y en el email.
    pub manage_token: String,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ManageQuery {
    pub token: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PublicCancelRequest {
    #[validate(length(min = 1, max = 128, message = "Token no válido"))]
    pub token: String,
}
