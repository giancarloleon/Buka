use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;

use super::domain::{Limits, Plan, Status};

/// Plan de la empresa, su uso del mes y cómo pasar a Pro.
#[derive(Debug, Serialize, ToSchema)]
pub struct BillingResponse {
    /// Plan que se aplica ahora (un Pro caducado es Free).
    pub plan: Plan,
    pub status: Status,
    /// Fin del periodo Pro (prueba o pagado); `null` si no caduca o es Free.
    pub pro_until: Option<DateTime<Utc>>,
    /// Días que quedan de prueba (redondeo hacia arriba), solo durante la prueba.
    pub trial_days_left: Option<i64>,
    /// Límites del plan actual.
    pub limits: Limits,
    /// Límites de Free: lo que pasará al terminar la prueba o el periodo pagado.
    pub free_limits: Limits,
    /// Límites de Pro, para comparar.
    pub pro_limits: Limits,
    pub usage: Usage,
    pub pro_price: Price,
    /// Instrucciones de pago manual (texto plano, puede tener saltos de línea).
    pub payment_instructions: Option<String>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct Usage {
    pub active_employees: i64,
    /// Reservas creadas desde el día 1 del mes (zona horaria de la empresa).
    pub bookings_this_month: i64,
}

/// Precio mensual de Pro.
#[derive(Debug, Serialize, ToSchema)]
pub struct Price {
    /// En la unidad mínima de la moneda (céntimos).
    pub amount_cents: i64,
    /// ISO 4217 (p. ej. PEN).
    pub currency: String,
}
