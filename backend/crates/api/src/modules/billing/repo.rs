//! Acceso a datos de planes. Todas las funciones exigen el `tenant_id`.
//!
//! Las de lectura y el alta de la prueba corren en la transacción con RLS de la
//! petición; `update` solo la usa el operador (`api billing`), que trabaja con el
//! rol propietario de la base: el rol de las peticiones no puede cambiar el plan.

use chrono::{DateTime, Utc};
use sqlx::PgConnection;
use uuid::Uuid;

use super::domain::{Plan, Subscription};
use crate::modules::tenants::domain::BusinessType;

pub async fn find(conn: &mut PgConnection, tenant_id: Uuid) -> sqlx::Result<Option<Subscription>> {
    sqlx::query_as::<_, Subscription>(
        "SELECT plan, pro_until, trial FROM subscriptions WHERE tenant_id = $1",
    )
    .bind(tenant_id)
    .fetch_optional(conn)
    .await
}

pub async fn insert(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    sub: &Subscription,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO subscriptions (tenant_id, plan, pro_until, trial) VALUES ($1, $2, $3, $4)",
    )
    .bind(tenant_id)
    .bind(sub.plan)
    .bind(sub.pro_until)
    .bind(sub.trial)
    .execute(conn)
    .await?;
    Ok(())
}

pub async fn update(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    sub: &Subscription,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE subscriptions SET plan = $2, pro_until = $3, trial = $4 WHERE tenant_id = $1",
    )
    .bind(tenant_id)
    .bind(sub.plan)
    .bind(sub.pro_until)
    .bind(sub.trial)
    .execute(conn)
    .await?;
    Ok(())
}

/// Tipo de cambio registrado en `subscription_events`.
#[derive(Clone, Copy, Debug)]
pub enum EventKind {
    TrialStarted,
    Activated,
    Downgraded,
}

impl EventKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::TrialStarted => "trial_started",
            Self::Activated => "activated",
            Self::Downgraded => "downgraded",
        }
    }
}

pub async fn insert_event(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    kind: EventKind,
    sub: &Subscription,
    source: &str,
    note: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO subscription_events (tenant_id, kind, plan, pro_until, source, note)
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(tenant_id)
    .bind(kind.as_str())
    .bind(sub.plan)
    .bind(sub.pro_until)
    .bind(source)
    .bind(note)
    .execute(conn)
    .await?;
    Ok(())
}

#[derive(Debug, sqlx::FromRow)]
pub struct EventRow {
    pub kind: String,
    pub plan: Plan,
    pub pro_until: Option<DateTime<Utc>>,
    pub source: String,
    pub note: Option<String>,
    pub created_at: DateTime<Utc>,
}

pub async fn recent_events(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    limit: i64,
) -> sqlx::Result<Vec<EventRow>> {
    sqlx::query_as::<_, EventRow>(
        "SELECT kind, plan, pro_until, source, note, created_at FROM subscription_events
         WHERE tenant_id = $1 ORDER BY created_at DESC, id DESC LIMIT $2",
    )
    .bind(tenant_id)
    .bind(limit)
    .fetch_all(conn)
    .await
}

pub async fn business_type(conn: &mut PgConnection, tenant_id: Uuid) -> sqlx::Result<BusinessType> {
    sqlx::query_scalar("SELECT business_type FROM tenants WHERE id = $1")
        .bind(tenant_id)
        .fetch_one(conn)
        .await
}

pub async fn active_employees(conn: &mut PgConnection, tenant_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM employees WHERE tenant_id = $1 AND is_active")
        .bind(tenant_id)
        .fetch_one(conn)
        .await
}

/// Reservas creadas (en cualquier estado) desde el día 1 del mes en curso, según la
/// zona horaria de la empresa. PostgreSQL hace la conversión, cambios de hora incluidos.
pub async fn bookings_this_month(conn: &mut PgConnection, tenant_id: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM bookings b, tenants t
         WHERE t.id = $1 AND b.tenant_id = $1
           AND b.created_at >= date_trunc('month', now() AT TIME ZONE t.timezone) AT TIME ZONE t.timezone",
    )
    .bind(tenant_id)
    .fetch_one(conn)
    .await
}

/// Serializa, hasta el final de la transacción, las altas de una misma empresa que
/// cuentan para un límite: dos peticiones simultáneas no pueden pasarse a la vez.
pub async fn lock_usage(conn: &mut PgConnection, tenant_id: Uuid) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('billing:' || $1::text, 0))")
        .bind(tenant_id)
        .execute(conn)
        .await?;
    Ok(())
}
