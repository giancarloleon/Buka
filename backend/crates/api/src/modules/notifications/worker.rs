//! Proceso en segundo plano que genera los recordatorios y entrega la cola.
//!
//! Corre dentro de la API (`main.rs`). Cada vuelta:
//! 1. encola los recordatorios que ya tocan y los avisos del fin del plan;
//! 2. reclama notificaciones pendientes, redacta cada correo con los datos del
//!    momento y lo envía. Si falla, lo reintenta más tarde (hasta `MAX_ATTEMPTS`).
//!
//! Es seguro con varias réplicas: reclamar usa `FOR UPDATE SKIP LOCKED` y marcar
//! un recordatorio es una actualización condicional.

use std::time::Duration;

use chrono::Utc;
use sqlx::PgPool;

use super::{
    Kind, new_booking_link,
    repo::{self, Claimed},
    templates,
};
use crate::{
    config::Config,
    db,
    error::AppResult,
    mail::{Email, Mailer},
    modules::billing,
    state::AppState,
};

const POLL_INTERVAL: Duration = Duration::from_secs(15);
const BATCH: i64 = 20;
/// Vueltas de entrega como mucho por ciclo (para no acaparar el pool).
const MAX_BATCHES: usize = 10;
pub const MAX_ATTEMPTS: i32 = 5;
/// Espera antes de cada reintento, según los intentos ya hechos.
const RETRY_MINUTES: [i32; 4] = [1, 5, 30, 120];

/// Bucle infinito; se lanza con `tokio::spawn` al arrancar.
pub async fn run(state: AppState) {
    let mut interval = tokio::time::interval(POLL_INTERVAL);
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        interval.tick().await;
        if let Err(e) = tick(&state.db, &state.mailer, &state.config).await {
            tracing::error!(error = %e, "notificaciones: fallo en el ciclo");
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct TickReport {
    pub reminders: usize,
    /// Avisos del fin de la prueba o del periodo Pro encolados (uno por destinatario).
    pub plan_notices: usize,
    pub sent: usize,
    pub skipped: usize,
    pub failed: usize,
}

/// Un ciclo completo. Público para que los tests lo ejecuten a demanda.
pub async fn tick(pool: &PgPool, mailer: &Mailer, config: &Config) -> AppResult<TickReport> {
    let mut report = TickReport {
        reminders: enqueue_reminders(pool).await?,
        plan_notices: billing::notices::enqueue_due(pool).await?,
        ..Default::default()
    };
    for _ in 0..MAX_BATCHES {
        let claimed = repo::claim_due(pool, BATCH).await?;
        let done = (claimed.len() as i64) < BATCH;
        for n in claimed {
            match deliver(pool, mailer, config, &n).await {
                Ok(Outcome::Sent) => report.sent += 1,
                Ok(Outcome::Skipped) => report.skipped += 1,
                Ok(Outcome::Failed) => report.failed += 1,
                // Error de base de datos: la notificación sigue reclamada y se
                // reintentará cuando venza el plazo.
                Err(e) => {
                    tracing::error!(notification_id = %n.id, error = %e, "notificaciones: no se pudo procesar");
                    report.failed += 1;
                }
            }
        }
        if done {
            break;
        }
    }
    if report != TickReport::default() {
        tracing::info!(?report, "notificaciones procesadas");
    }
    Ok(report)
}

async fn enqueue_reminders(pool: &PgPool) -> AppResult<usize> {
    let mut count = 0;
    for (tenant_id, booking_id) in repo::due_reminders(pool, 100).await? {
        let mut tx = db::begin_tenant_tx(pool, tenant_id).await?;
        if repo::claim_reminder(&mut tx, tenant_id, booking_id).await? {
            repo::enqueue_customer(&mut tx, tenant_id, booking_id, Kind::BookingReminder).await?;
            count += 1;
        }
        tx.commit().await?;
    }
    Ok(count)
}

enum Outcome {
    Sent,
    Skipped,
    Failed,
}

async fn deliver(
    pool: &PgPool,
    mailer: &Mailer,
    config: &Config,
    n: &Claimed,
) -> AppResult<Outcome> {
    let mut tx = db::begin_tenant_tx(pool, n.tenant_id).await?;
    let email = match (n.kind.is_plan(), n.recipient_user_id) {
        (true, Some(user_id)) => {
            billing::notices::prepare(&mut tx, config, n.kind, n.tenant_id, user_id).await?
        }
        _ => prepare(&mut tx, &config.app_public_url, n).await?,
    };
    let Some(email) = email else {
        repo::mark_skipped(&mut tx, n.tenant_id, n.id).await?;
        tx.commit().await?;
        return Ok(Outcome::Skipped);
    };
    // Se confirma antes de enviar: no se retiene una conexión mientras responde el
    // servidor SMTP. Si el envío falla, el enlace creado queda sin usar (inofensivo).
    tx.commit().await?;

    let result = mailer.send(email).await;
    let mut tx = db::begin_tenant_tx(pool, n.tenant_id).await?;
    let outcome = match result {
        Ok(()) => {
            repo::mark_sent(&mut tx, n.tenant_id, n.id).await?;
            Outcome::Sent
        }
        Err(e) => {
            let retry = retry_in_minutes(n.attempts);
            tracing::warn!(
                notification_id = %n.id, attempts = n.attempts, will_retry = retry.is_some(),
                error = %e, "notificaciones: fallo al enviar"
            );
            repo::mark_failed(&mut tx, n.tenant_id, n.id, &e.to_string(), retry).await?;
            Outcome::Failed
        }
    };
    tx.commit().await?;
    Ok(outcome)
}

/// Minutos hasta el siguiente intento, o `None` si ya no quedan.
pub fn retry_in_minutes(attempts_made: i32) -> Option<i32> {
    if attempts_made >= MAX_ATTEMPTS {
        return None;
    }
    let idx = usize::try_from(attempts_made.max(1) - 1).unwrap_or(0);
    Some(RETRY_MINUTES[idx.min(RETRY_MINUTES.len() - 1)])
}

/// Redacta el correo. `None` = ya no procede enviarlo.
async fn prepare(
    conn: &mut sqlx::PgConnection,
    public_url: &str,
    n: &Claimed,
) -> AppResult<Option<Email>> {
    let Some(booking_id) = n.booking_id else {
        return Ok(None);
    };
    let Some(info) = repo::booking_info(conn, n.tenant_id, booking_id).await? else {
        return Ok(None);
    };

    if let Some(user_id) = n.recipient_user_id {
        // Si dejó el equipo desde que se encoló, ya no se le avisa.
        let Some(to) = repo::member_email(conn, n.tenant_id, user_id).await? else {
            return Ok(None);
        };
        let m = templates::team(n.kind, &info, &format!("{public_url}/app/agenda"));
        return Ok(Some(Email { to, subject: m.subject, text: m.text }));
    }

    let Some(to) = info.customer_email.clone() else {
        return Ok(None);
    };
    if matches!(n.kind, Kind::BookingSeriesCreated | Kind::BookingSeriesCancelled) {
        let cancelled = n.kind == Kind::BookingSeriesCancelled;
        let Some(series) = repo::series_info(conn, n.tenant_id, booking_id, cancelled).await?
        else {
            return Ok(None);
        };
        if series.dates.is_empty() {
            return Ok(None);
        }
        let m = templates::series(n.kind, &series);
        return Ok(Some(Email { to, subject: m.subject, text: m.text }));
    }
    // Un recordatorio de una cita cancelada o ya empezada no tiene sentido.
    if n.kind == Kind::BookingReminder && (!info.status.is_active() || info.starts_at <= Utc::now())
    {
        return Ok(None);
    }
    let manage_url = match n.kind {
        Kind::BookingCancelled => None,
        _ => {
            let token = new_booking_link(conn, n.tenant_id, booking_id).await?;
            Some(format!(
                "{public_url}/b/{slug}/reserva/{booking_id}?token={token}",
                slug = info.slug,
            ))
        }
    };
    let m = templates::customer(n.kind, &info, manage_url.as_deref());
    Ok(Some(Email { to, subject: m.subject, text: m.text }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_back_off_and_stop() {
        assert_eq!(retry_in_minutes(1), Some(1));
        assert_eq!(retry_in_minutes(2), Some(5));
        assert_eq!(retry_in_minutes(4), Some(120));
        assert_eq!(retry_in_minutes(MAX_ATTEMPTS), None);
    }
}
