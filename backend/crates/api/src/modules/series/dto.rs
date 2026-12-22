use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::modules::customers::dto::CreateCustomerRequest;

pub const MAX_WEEKS: i32 = 26;

/// Qué se repite: servicio, empleado o cancha (obligatorio: siempre el mismo), primera fecha,
/// hora local y número de semanas.
#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SeriesPreviewRequest {
    pub service_id: Uuid,
    pub employee_id: Uuid,
    #[schema(value_type = String, example = "2027-01-05")]
    pub first_date: NaiveDate,
    #[serde(with = "crate::serde_time")]
    #[schema(value_type = String, example = "20:00")]
    pub start_time: NaiveTime,
    #[validate(range(min = 1, max = MAX_WEEKS, message = "Entre 1 y 26 semanas"))]
    pub weeks: i32,
}

/// Igual que la vista previa, con el cliente (existente o nuevo) y notas.
#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateSeriesRequest {
    pub service_id: Uuid,
    pub employee_id: Uuid,
    #[schema(value_type = String, example = "2027-01-05")]
    pub first_date: NaiveDate,
    #[serde(with = "crate::serde_time")]
    #[schema(value_type = String, example = "20:00")]
    pub start_time: NaiveTime,
    #[validate(range(min = 1, max = MAX_WEEKS, message = "Entre 1 y 26 semanas"))]
    pub weeks: i32,
    pub customer_id: Option<Uuid>,
    #[validate(nested)]
    pub customer: Option<CreateCustomerRequest>,
    #[validate(length(max = 1000, message = "Máximo 1000 caracteres"))]
    pub notes: Option<String>,
}

/// Una fecha de la serie y si se puede reservar (si no, por qué).
#[derive(Debug, Serialize, ToSchema)]
pub struct SeriesDate {
    #[schema(value_type = String, example = "2027-01-05")]
    pub date: NaiveDate,
    pub available: bool,
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SeriesPreview {
    pub dates: Vec<SeriesDate>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SeriesCreated {
    pub id: Uuid,
    /// Fechas reservadas.
    #[schema(value_type = Vec<String>)]
    pub created: Vec<NaiveDate>,
    /// Fechas saltadas (ocupadas, bloqueadas, cerrado…), con el motivo.
    pub skipped: Vec<SeriesDate>,
}

/// Reserva fija con su estado.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct SeriesResponse {
    pub id: Uuid,
    pub service_id: Uuid,
    pub service_name: String,
    pub employee_id: Uuid,
    pub employee_name: String,
    pub customer_id: Uuid,
    pub customer_name: String,
    #[schema(value_type = String)]
    pub first_date: NaiveDate,
    #[serde(with = "crate::serde_time")]
    #[schema(value_type = String, example = "20:00")]
    pub start_time: NaiveTime,
    pub weeks: i32,
    pub notes: Option<String>,
    pub cancelled_at: Option<DateTime<Utc>>,
    /// Reservas activas que quedan por delante.
    pub upcoming: i64,
    /// Próxima fecha activa.
    pub next_starts_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CancelSeriesRequest {
    #[validate(length(max = 300, message = "Máximo 300 caracteres"))]
    pub reason: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct SeriesCancelled {
    /// Reservas futuras anuladas.
    pub cancelled: i64,
}
