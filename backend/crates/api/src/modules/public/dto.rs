//! Contrato de la página pública. Solo lo imprescindible: nada de emails o
//! teléfonos de empleados, ni datos de otros clientes.

use chrono::{DateTime, NaiveDate, NaiveDateTime, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

use crate::{
    modules::{
        bookings::domain::{BookingStatus, CustomerPolicy},
        tenants::domain::BusinessType,
    },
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
    /// Cuántas horas puede elegir el cliente en una misma reserva (F7.3).
    pub max_public_slots: i32,
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct PublicService {
    pub id: Uuid,
    pub name: String,
    pub description: Option<String>,
    pub price_cents: i64,
    /// Precio mínimo y máximo contando las tarifas por franja (iguales a `price_cents` si no hay).
    pub min_price_cents: i64,
    pub max_price_cents: i64,
    pub duration_minutes: i32,
    /// Empleados que lo realizan (solo activos).
    pub employee_ids: Vec<Uuid>,
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct PublicEmployee {
    pub id: Uuid,
    pub display_name: String,
}

/// Tramo del horario semanal del local (para «Abierto hoy de 9:00 a 19:00»).
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct OpeningWindow {
    /// 1 = lunes … 7 = domingo.
    pub weekday: i16,
    #[serde(with = "crate::serde_time")]
    #[schema(value_type = String, example = "09:00")]
    pub opens_at: NaiveTime,
    #[serde(with = "crate::serde_time")]
    #[schema(value_type = String, example = "19:00")]
    pub closes_at: NaiveTime,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PublicProfile {
    pub business: PublicBusiness,
    /// Horario semanal de la sucursal principal, ordenado por día y hora.
    pub opening_hours: Vec<OpeningWindow>,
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
    /// Horas adicionales (mismo servicio), hasta `max_public_slots` en total. Se crean como
    /// reservas separadas en la misma operación: o todas o ninguna.
    #[serde(default, deserialize_with = "crate::serde_time::local_datetime::deserialize_vec")]
    #[schema(value_type = Vec<String>, example = json!(["2027-01-04T10:30"]))]
    pub extra_starts_at: Vec<NaiveDateTime>,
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
    /// Para pedir horas libres al reprogramar.
    pub service_id: Uuid,
    pub employee_id: Uuid,
    pub starts_at: DateTime<Utc>,
    pub ends_at: DateTime<Utc>,
    pub timezone: String,
    pub business_name: String,
    pub service_name: String,
    pub employee_name: String,
    pub customer_name: String,
    pub price_cents: i64,
    pub currency: String,
    /// Si el cliente puede cancelarla ahora desde su enlace.
    #[sqlx(default)]
    pub can_cancel: bool,
    /// Si el cliente puede cambiar la hora ahora desde su enlace.
    #[sqlx(default)]
    pub can_reschedule: bool,
    /// Último momento para cancelar o cambiar online.
    #[sqlx(default)]
    pub changes_until: Option<DateTime<Utc>>,
    /// Cambios de hora que le quedan.
    #[sqlx(default)]
    pub reschedules_left: i32,
    // Datos para calcular lo anterior; no se envían.
    #[serde(skip)]
    pub customer_reschedules: i32,
    #[serde(skip)]
    pub customer_change_min_hours: i32,
    #[serde(skip)]
    pub customer_max_reschedules: i32,
}

impl PublicBookingView {
    /// Rellena lo que el cliente puede hacer ahora, según las reglas de la empresa.
    pub fn with_permissions(mut self, now: DateTime<Utc>) -> Self {
        let policy = CustomerPolicy {
            min_hours: self.customer_change_min_hours,
            max_reschedules: self.customer_max_reschedules,
        };
        self.can_cancel = policy.check_change(self.status, self.starts_at, now).is_ok();
        self.can_reschedule = policy
            .check_reschedule(self.status, self.starts_at, now, self.customer_reschedules)
            .is_ok();
        self.changes_until = Some(policy.deadline(self.starts_at));
        self.reschedules_left = policy.reschedules_left(self.customer_reschedules);
        self
    }
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PublicBookingCreated {
    #[serde(flatten)]
    pub booking: PublicBookingView,
    /// Token secreto del enlace "gestionar mi reserva". Solo se devuelve aquí y en el email.
    pub manage_token: String,
    /// Las demás horas reservadas en la misma operación, cada una con su enlace.
    pub also: Vec<PublicBookingLink>,
}

/// Una reserva con su enlace de gestión.
#[derive(Debug, Serialize, ToSchema)]
pub struct PublicBookingLink {
    #[serde(flatten)]
    pub booking: PublicBookingView,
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

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PublicRescheduleRequest {
    #[validate(length(min = 1, max = 128, message = "Token no válido"))]
    pub token: String,
    /// Una de las horas ofrecidas, en hora local del negocio.
    #[serde(deserialize_with = "crate::serde_time::local_datetime::deserialize")]
    #[schema(value_type = String, example = "2027-01-04T11:00")]
    pub starts_at: NaiveDateTime,
    /// Sin empleado: el primero libre.
    pub employee_id: Option<Uuid>,
}

/// Días con horas libres, para marcar en el selector los que no tienen ninguna.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AvailableDaysQuery {
    pub service_id: Uuid,
    /// Primer día (local, `AAAA-MM-DD`).
    #[param(value_type = String, example = "2027-01-04")]
    pub from: NaiveDate,
    /// Cuántos días mirar desde `from` (1 a 14; por defecto 14).
    pub days: Option<u8>,
    /// Limitar a un empleado. Si se omite, cualquiera que realice el servicio.
    pub employee_id: Option<Uuid>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct AvailableDays {
    /// Días del rango (locales) con al menos una hora libre para clientes.
    #[schema(value_type = Vec<String>, example = json!(["2027-01-04", "2027-01-06"]))]
    pub available: Vec<NaiveDate>,
}
