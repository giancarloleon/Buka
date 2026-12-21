use chrono::{DateTime, NaiveDateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct TimeBlockResponse {
    pub id: Uuid,
    pub branch_id: Uuid,
    /// `null` = bloqueo de toda la sucursal (p. ej. festivo).
    pub employee_id: Option<Uuid>,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Las horas se indican en **hora local de la sucursal** (`2027-01-04T09:00`);
/// el servidor las convierte con su zona horaria.
#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateTimeBlockRequest {
    /// Empleado bloqueado. Si se omite, se bloquea toda la sucursal `branch_id`.
    pub employee_id: Option<Uuid>,
    /// Obligatorio si no se indica `employee_id` (si se indica, se usa su sucursal).
    pub branch_id: Option<Uuid>,
    #[serde(deserialize_with = "crate::serde_time::local_datetime::deserialize")]
    #[schema(value_type = String, example = "2027-01-04T09:00")]
    pub starts_at: NaiveDateTime,
    #[serde(deserialize_with = "crate::serde_time::local_datetime::deserialize")]
    #[schema(value_type = String, example = "2027-01-04T13:00")]
    pub ends_at: NaiveDateTime,
    #[validate(length(max = 200, message = "Máximo 200 caracteres"))]
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListTimeBlocksQuery {
    /// Desde (UTC, ISO 8601). Por defecto, ahora.
    pub from: Option<DateTime<Utc>>,
    /// Hasta (UTC, ISO 8601). Por defecto, `from` + 90 días.
    pub to: Option<DateTime<Utc>>,
    pub employee_id: Option<Uuid>,
}
