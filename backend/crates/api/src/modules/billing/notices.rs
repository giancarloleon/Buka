//! Avisos por email del fin de la prueba o del periodo Pro (F6.3).
//!
//! - `plan_ending`: cuando faltan `ENDING_NOTICE_DAYS` días o menos.
//! - `plan_ended`: cuando ya terminó, si no hace más de `ENDED_NOTICE_MAX_AGE_DAYS`
//!   (no se avisa de periodos muy antiguos, p. ej. al desplegar esta versión).
//!
//! Van al propietario y a los administradores por la cola de `notifications`
//! (reintentos incluidos). Cada aviso se encola una vez por periodo: la marca
//! `subscriptions.*_notice_for` guarda el `pro_until` avisado. El texto se redacta
//! al enviarlo y, si el aviso ya no procede (Pro renovado o bajado a Free a mano),
//! se descarta.

use chrono::{DateTime, Duration, Utc};
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::{
    domain::{Limits, Plan, Status, Subscription},
    service,
};
use crate::{
    config::{BillingConfig, Config},
    db,
    error::AppResult,
    mail::Email,
    modules::{
        notifications::{Kind, repo as notifications_repo, templates::local_time},
        tenants::domain::BusinessType,
    },
};

/// Antelación del aviso de fin de periodo.
pub const ENDING_NOTICE_DAYS: i32 = 3;
/// Un periodo que terminó hace más de esto ya no se avisa.
pub const ENDED_NOTICE_MAX_AGE_DAYS: i32 = 7;

// --- Encolar -----------------------------------------------------------------------

/// Empresas (de todas) con algún aviso del plan pendiente de encolar.
async fn due_tenants(pool: &PgPool, limit: i64) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT tenant_id FROM subscriptions
         WHERE plan = 'pro' AND pro_until IS NOT NULL AND (
             (pro_until > now() AND pro_until <= now() + make_interval(days => $1)
              AND ending_notice_for IS DISTINCT FROM pro_until)
          OR (pro_until <= now() AND pro_until > now() - make_interval(days => $2)
              AND ended_notice_for IS DISTINCT FROM pro_until))
         LIMIT $3",
    )
    .bind(ENDING_NOTICE_DAYS)
    .bind(ENDED_NOTICE_MAX_AGE_DAYS)
    .bind(limit)
    .fetch_all(pool)
    .await
}

/// Marca el aviso de este periodo como encolado. `false` si no toca o ya se hizo
/// (otra réplica, o el plan cambió entre medias). Corre en la transacción con RLS.
async fn claim(conn: &mut PgConnection, tenant_id: Uuid, kind: Kind) -> sqlx::Result<bool> {
    let sql = match kind {
        Kind::PlanEnding => {
            "UPDATE subscriptions SET ending_notice_for = pro_until
             WHERE tenant_id = $1 AND plan = 'pro' AND pro_until > now()
               AND pro_until <= now() + make_interval(days => $2)
               AND ending_notice_for IS DISTINCT FROM pro_until"
        }
        _ => {
            "UPDATE subscriptions SET ended_notice_for = pro_until
             WHERE tenant_id = $1 AND plan = 'pro' AND pro_until <= now()
               AND pro_until > now() - make_interval(days => $3)
               AND ended_notice_for IS DISTINCT FROM pro_until"
        }
    };
    let r = sqlx::query(sql)
        .bind(tenant_id)
        .bind(ENDING_NOTICE_DAYS)
        .bind(ENDED_NOTICE_MAX_AGE_DAYS)
        .execute(conn)
        .await?;
    Ok(r.rows_affected() == 1)
}

/// Un aviso por cada propietario o administrador actual.
async fn enqueue_managers(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    kind: Kind,
) -> sqlx::Result<u64> {
    let r = sqlx::query(
        "INSERT INTO notifications (tenant_id, kind, recipient_user_id)
         SELECT tenant_id, $2, user_id FROM memberships
         WHERE tenant_id = $1 AND role IN ('owner', 'admin')",
    )
    .bind(tenant_id)
    .bind(kind)
    .execute(conn)
    .await?;
    Ok(r.rows_affected())
}

/// Encola los avisos del plan que tocan. Devuelve cuántos correos quedan en cola.
pub async fn enqueue_due(pool: &PgPool) -> AppResult<usize> {
    let mut count = 0;
    for tenant_id in due_tenants(pool, 100).await? {
        let mut tx = db::begin_tenant_tx(pool, tenant_id).await?;
        for kind in [Kind::PlanEnding, Kind::PlanEnded] {
            if claim(&mut tx, tenant_id, kind).await? {
                count += usize::try_from(enqueue_managers(&mut tx, tenant_id, kind).await?)
                    .unwrap_or(usize::MAX);
            }
        }
        tx.commit().await?;
    }
    Ok(count)
}

// --- Redactar ------------------------------------------------------------------------

/// Datos del negocio para el texto.
pub struct NoticeContext<'a> {
    pub business_name: &'a str,
    pub business_type: BusinessType,
    pub timezone: &'a str,
    pub billing_url: &'a str,
    pub billing: &'a BillingConfig,
}

/// Correo para `user_id`, o `None` si ya no procede (dejó el equipo, o el plan cambió).
pub async fn prepare(
    conn: &mut PgConnection,
    config: &Config,
    kind: Kind,
    tenant_id: Uuid,
    user_id: Uuid,
) -> AppResult<Option<Email>> {
    let Some(to) = notifications_repo::member_email(conn, tenant_id, user_id).await? else {
        return Ok(None);
    };
    let sub = service::subscription(conn, tenant_id).await?;
    let (business_name, timezone, business_type): (String, String, BusinessType) =
        sqlx::query_as("SELECT name, timezone, business_type FROM tenants WHERE id = $1")
            .bind(tenant_id)
            .fetch_one(&mut *conn)
            .await?;
    let billing_url = format!("{}/app/billing", config.app_public_url);
    let ctx = NoticeContext {
        business_name: &business_name,
        business_type,
        timezone: &timezone,
        billing_url: &billing_url,
        billing: &config.billing,
    };
    let message = match kind {
        Kind::PlanEnding => ending(&sub, Utc::now(), &ctx),
        Kind::PlanEnded => ended(&sub, Utc::now(), &ctx),
        _ => None,
    };
    Ok(message.map(|(subject, text)| Email { to, subject, text }))
}

/// Importe en la unidad principal: 4900 PEN → "S/ 49,00".
pub fn format_price(cents: i64, currency: &str) -> String {
    let amount = format!("{},{:02}", cents / 100, cents % 100);
    match currency {
        "PEN" => format!("S/ {amount}"),
        "USD" => format!("US$ {amount}"),
        other => format!("{amount} {other}"),
    }
}

/// Lo que cambia en Free, generado a partir de los límites (una sola fuente).
fn free_summary(l: &Limits, kind: BusinessType) -> String {
    let mut parts = Vec::new();
    if let Some(n) = l.max_active_employees {
        parts.push(kind.active_resources(n));
    }
    if let Some(n) = l.max_monthly_bookings {
        parts.push(format!("{n} reservas al mes"));
    }
    if !l.team_accounts {
        parts.push("sin cuentas para el equipo".into());
    }
    if !l.reminders {
        parts.push("sin recordatorios a los clientes".into());
    }
    parts.join(", ")
}

fn how_to_pay(ctx: &NoticeContext<'_>) -> String {
    let price = format_price(ctx.billing.pro_price_cents, &ctx.billing.currency);
    let instructions =
        ctx.billing.payment_instructions.as_deref().map(|i| format!("\n{i}")).unwrap_or_default();
    format!("Pro cuesta {price} al mes.{instructions}\n\nPlan y facturación: {}", ctx.billing_url)
}

/// Aviso de que el periodo Pro termina pronto. `None` si ya no procede.
pub fn ending(
    sub: &Subscription,
    now: DateTime<Utc>,
    ctx: &NoticeContext<'_>,
) -> Option<(String, String)> {
    let days = sub.pro_days_left(now)?;
    let until = sub.pro_until?;
    if !matches!(sub.status(now), Status::Trialing | Status::Active)
        || until - now > Duration::days(i64::from(ENDING_NOTICE_DAYS))
    {
        return None;
    }
    let when = local_time(until, ctx.timezone);
    let in_days = if days == 1 { "mañana".to_string() } else { format!("en {days} días") };
    let (subject, intro) = if sub.trial {
        (
            format!("{}: tu prueba de Pro termina {in_days}", ctx.business_name),
            format!("La prueba gratuita de Pro de {} termina el {when}.", ctx.business_name),
        )
    } else {
        (
            format!("{}: tu plan Pro vence {in_days}", ctx.business_name),
            format!("El periodo pagado de Pro de {} termina el {when}.", ctx.business_name),
        )
    };
    let text = format!(
        "Hola,\n\n{intro} Después pasará al plan Free ({free}). No se borra ningún dato.\n\n\
         Para seguir con Pro, paga antes de esa fecha; el periodo nuevo empezará cuando termine \
         el actual.\n\n{pay}\n\nReservaPro",
        free = free_summary(&Plan::Free.limits(), ctx.business_type),
        pay = how_to_pay(ctx),
    );
    Some((subject, text))
}

/// Aviso de que el periodo Pro terminó. `None` si ya no procede (renovado o bajado a mano).
pub fn ended(
    sub: &Subscription,
    now: DateTime<Utc>,
    ctx: &NoticeContext<'_>,
) -> Option<(String, String)> {
    if sub.status(now) != Status::Expired {
        return None;
    }
    let when = local_time(sub.pro_until?, ctx.timezone);
    let what = if sub.trial { "La prueba gratuita de Pro" } else { "El periodo pagado de Pro" };
    let text = format!(
        "Hola,\n\n{what} de {business} terminó el {when}. Ahora tiene los límites del plan Free \
         ({free}). Tus datos siguen intactos: empleados, clientes y reservas.\n\n\
         Para volver a Pro:\n{pay}\n\nReservaPro",
        business = ctx.business_name,
        free = free_summary(&Plan::Free.limits(), ctx.business_type),
        pay = how_to_pay(ctx),
    );
    Some((format!("{} ha pasado al plan Free", ctx.business_name), text))
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    fn at(d: u32, h: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2027, 1, d, h, 0, 0).unwrap()
    }

    fn billing(instructions: Option<&str>) -> BillingConfig {
        BillingConfig {
            trial_days: 14,
            pro_price_cents: 4900,
            currency: "PEN".into(),
            payment_instructions: instructions.map(String::from),
        }
    }

    fn ctx(b: &BillingConfig) -> NoticeContext<'_> {
        NoticeContext {
            business_name: "Barbería Centro",
            business_type: BusinessType::Barbershop,
            timezone: "America/Lima",
            billing_url: "http://app.test/app/billing",
            billing: b,
        }
    }

    fn pro(until: DateTime<Utc>, trial: bool) -> Subscription {
        Subscription { plan: Plan::Pro, pro_until: Some(until), trial }
    }

    #[test]
    fn prices_use_the_local_symbol() {
        assert_eq!(format_price(4900, "PEN"), "S/ 49,00");
        assert_eq!(format_price(1505, "USD"), "US$ 15,05");
        assert_eq!(format_price(100_000, "MXN"), "1000,00 MXN");
    }

    #[test]
    fn trial_ending_explains_free_and_how_to_pay() {
        let b = billing(Some("Yape al 999 999 999"));
        // Fin el 15 a las 17:00 UTC = 12:00 en Lima.
        let (subject, text) = ending(&pro(at(15, 17), true), at(12, 17), &ctx(&b)).unwrap();
        assert_eq!(subject, "Barbería Centro: tu prueba de Pro termina en 3 días");
        assert!(text.contains("termina el 15/01/2027 a las 12:00"), "{text}");
        assert!(text.contains("1 empleado activo, 50 reservas al mes, sin cuentas para el equipo"));
        let courts = NoticeContext { business_type: BusinessType::SportsCourt, ..ctx(&b) };
        let (_, text) = ending(&pro(at(15, 17), true), at(12, 17), &courts).unwrap();
        assert!(text.contains("(1 cancha activa, 50 reservas al mes"), "{text}");
        assert!(text.contains("S/ 49,00 al mes.\nYape al 999 999 999"), "{text}");
        assert!(text.contains("http://app.test/app/billing"));

        let (subject, _) = ending(&pro(at(15, 17), true), at(15, 1), &ctx(&b)).unwrap();
        assert!(subject.ends_with("termina mañana"), "{subject}");
    }

    #[test]
    fn paid_ending_and_ended_wording() {
        let b = billing(None);
        let (subject, text) = ending(&pro(at(15, 17), false), at(13, 17), &ctx(&b)).unwrap();
        assert_eq!(subject, "Barbería Centro: tu plan Pro vence en 2 días");
        assert!(text.contains("periodo pagado") && !text.contains("Yape"));

        let (subject, text) = ended(&pro(at(15, 17), true), at(16, 0), &ctx(&b)).unwrap();
        assert_eq!(subject, "Barbería Centro ha pasado al plan Free");
        assert!(
            text.contains("La prueba gratuita de Pro de Barbería Centro terminó el 15/01/2027")
        );
        assert!(text.contains("Tus datos siguen intactos"));
    }

    #[test]
    fn notices_that_no_longer_apply_are_dropped() {
        let b = billing(None);
        // Renovado: faltan más de 3 días.
        assert!(ending(&pro(at(25, 0), false), at(12, 0), &ctx(&b)).is_none());
        // Ya terminó: el aviso de «termina pronto» sobra; y al revés.
        assert!(ending(&pro(at(10, 0), true), at(12, 0), &ctx(&b)).is_none());
        assert!(ended(&pro(at(20, 0), false), at(12, 0), &ctx(&b)).is_none());
        // Bajado a Free a mano o Pro sin fin: nada.
        assert!(ended(&Subscription::free(), at(12, 0), &ctx(&b)).is_none());
        let forever = Subscription { plan: Plan::Pro, pro_until: None, trial: false };
        assert!(ending(&forever, at(12, 0), &ctx(&b)).is_none());
    }
}
