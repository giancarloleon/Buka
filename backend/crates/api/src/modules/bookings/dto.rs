use chrono::{DateTime, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

use super::domain::BookingStatus;
use crate::modules::customers::dto::CreateCustomerRequest;

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct BookingResponse {
    pub id: Uuid,
    pub status: BookingStatus,
    pub starts_at: DateTime<Utc>,
    /// Fin del servicio (sin la limpieza).
    pub ends_at: DateTime<Utc>,
    pub branch_id: Uuid,
    pub timezone: String,
    pub service_id: Uuid,
    pub service_name: String,
    pub employee_id: Uuid,
    pub employee_name: String,
    pub customer_id: Uuid,
    pub customer_name: String,
    pub customer_phone: Option<String>,
    pub customer_email: Option<String>,
    /// Precio congelado al reservar, en unidad mínima.
    pub price_cents: i64,
    pub currency: String,
    pub notes: Option<String>,
    pub cancellation_reason: Option<String>,
    pub cancelled_at: Option<DateTime<Utc>>,
    /// Reserva fija a la que pertenece, si la hay (F7.4).
    pub series_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// Reserva hecha desde el panel. Indica un cliente existente (`customer_id`) o
/// uno nuevo (`customer`). Sin `employee_id`, se asigna el primero libre.
#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateBookingRequest {
    pub service_id: Uuid,
    pub employee_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    #[validate(nested)]
    pub customer: Option<CreateCustomerRequest>,
    /// Hora local de la sucursal: `2027-01-04T09:30`.
    #[serde(deserialize_with = "crate::serde_time::local_datetime::deserialize")]
    #[schema(value_type = String, example = "2027-01-04T09:30")]
    pub starts_at: NaiveDateTime,
    #[validate(length(max = 1000, message = "Máximo 1000 caracteres"))]
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RescheduleRequest {
    /// Nueva hora local de la sucursal.
    #[serde(deserialize_with = "crate::serde_time::local_datetime::deserialize")]
    #[schema(value_type = String, example = "2027-01-05T10:00")]
    pub starts_at: NaiveDateTime,
    /// Cambiar de empleado (opcional; por defecto, el mismo).
    pub employee_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct StatusRequest {
    pub status: BookingStatus,
    /// Motivo (solo para cancelar).
    #[validate(length(max = 300, message = "Máximo 300 caracteres"))]
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListBookingsQuery {
    /// Desde (UTC). Por defecto, hace 1 día.
    pub from: Option<DateTime<Utc>>,
    /// Hasta (UTC). Por defecto, `from` + 31 días.
    pub to: Option<DateTime<Utc>>,
    pub employee_id: Option<Uuid>,
    pub customer_id: Option<Uuid>,
    pub status: Option<BookingStatus>,
}
