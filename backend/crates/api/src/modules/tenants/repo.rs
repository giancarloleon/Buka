//! Acceso a datos de empresas. Todas las funciones exigen el `tenant_id` y se
//! ejecutan sobre una transacción con RLS (`TenantCtx::begin`).

use sqlx::PgConnection;
use uuid::Uuid;

use super::dto::{TenantResponse, UpdateTenantRequest};

pub async fn find(conn: &mut PgConnection, tenant_id: Uuid) -> sqlx::Result<TenantResponse> {
    sqlx::query_as::<_, TenantResponse>(
        "SELECT id, slug, name, business_type, timezone, currency, slot_interval_minutes,
                min_advance_minutes, max_advance_days, require_booking_approval,
                reminders_enabled, reminder_hours_before, notify_team, customer_change_min_hours,
                customer_max_reschedules, max_public_slots, created_at, updated_at
         FROM tenants WHERE id = $1",
    )
    .bind(tenant_id)
    .fetch_one(conn)
    .await
}

pub async fn update(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    changes: &UpdateTenantRequest,
) -> sqlx::Result<TenantResponse> {
    sqlx::query_as::<_, TenantResponse>(
        "UPDATE tenants SET
             name = COALESCE($2, name),
             timezone = COALESCE($3, timezone),
             currency = COALESCE($4, currency),
             slot_interval_minutes = COALESCE($5, slot_interval_minutes),
             min_advance_minutes = COALESCE($6, min_advance_minutes),
             max_advance_days = COALESCE($7, max_advance_days),
             require_booking_approval = COALESCE($8, require_booking_approval),
             reminders_enabled = COALESCE($9, reminders_enabled),
             reminder_hours_before = COALESCE($10, reminder_hours_before),
             notify_team = COALESCE($11, notify_team),
             customer_change_min_hours = COALESCE($12, customer_change_min_hours),
             customer_max_reschedules = COALESCE($13, customer_max_reschedules),
             max_public_slots = COALESCE($14, max_public_slots)
         WHERE id = $1
         RETURNING id, slug, name, business_type, timezone, currency, slot_interval_minutes,
                   min_advance_minutes, max_advance_days, require_booking_approval,
                reminders_enabled, reminder_hours_before, notify_team, customer_change_min_hours,
                customer_max_reschedules, max_public_slots, created_at, updated_at",
    )
    .bind(tenant_id)
    .bind(changes.name.as_deref().map(str::trim))
    .bind(changes.timezone.as_deref())
    .bind(changes.currency.as_deref())
    .bind(changes.slot_interval_minutes)
    .bind(changes.min_advance_minutes)
    .bind(changes.max_advance_days)
    .bind(changes.require_booking_approval)
    .bind(changes.reminders_enabled)
    .bind(changes.reminder_hours_before)
    .bind(changes.notify_team)
    .bind(changes.customer_change_min_hours)
    .bind(changes.customer_max_reschedules)
    .bind(changes.max_public_slots)
    .fetch_one(conn)
    .await
}
