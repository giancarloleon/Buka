use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AvailabilityQuery {
    pub service_id: Uuid,
    /// Día en hora local de la sucursal (`AAAA-MM-DD`).
    #[param(value_type = String, example = "2027-01-04")]
    pub date: NaiveDate,
    /// Limitar a un empleado. Si se omite, se combinan todos los que realizan el servicio.
    pub employee_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Slot {
    pub starts_at: DateTime<Utc>,
    /// Fin del servicio (sin la limpieza, que no ve el cliente).
    pub ends_at: DateTime<Utc>,
    /// Precio de empezar a esta hora: tarifa de la franja o precio base (F7.2).
    pub price_cents: i64,
    /// Empleados libres a esa hora.
    pub employee_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AvailabilityResponse {
    #[schema(value_type = String, example = "2027-01-04")]
    pub date: NaiveDate,
    /// Zona horaria en la que mostrar las horas.
    pub timezone: String,
    pub slots: Vec<Slot>,
}
