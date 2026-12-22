//! `api billing …`: herramienta del operador para consultar y cambiar el plan de
//! una empresa mientras no haya pasarela de pago.
//!
//! ```text
//! api billing status    --tenant <slug>
//! api billing activate  --tenant <slug> --months <1-36> [--note "<texto>"]
//! api billing downgrade --tenant <slug> [--note "<texto>"]
//! ```
//!
//! En producción: `docker compose -f compose.prod.yml exec api api billing status --tenant <slug>`.
//! Trabaja con el rol propietario de la base (no con el de las peticiones, que no
//! puede cambiar planes) y filtra siempre por el `tenant_id` del slug indicado.

use chrono::{DateTime, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use super::{
    domain::{Plan, Status, Subscription},
    repo,
    service::{self, Change},
};

pub const USAGE: &str = "uso:
  api billing status    --tenant <slug>
  api billing activate  --tenant <slug> --months <1-36> [--note \"<texto>\"]
  api billing downgrade --tenant <slug> [--note \"<texto>\"]";

const MAX_MONTHS: u32 = 36;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Status { tenant: String },
    Change { tenant: String, change: ChangeArg, note: Option<String> },
}

#[derive(Debug, PartialEq, Eq)]
pub enum ChangeArg {
    Activate { months: u32 },
    Downgrade,
}

/// Interpreta los argumentos que siguen a `billing`.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let (action, rest) = args.split_first().ok_or_else(|| USAGE.to_string())?;
    let (mut tenant, mut months, mut note) = (None, None, None);
    let mut it = rest.iter();
    while let Some(flag) = it.next() {
        let value = it.next().ok_or_else(|| format!("falta el valor de {flag}\n{USAGE}"))?;
        match flag.as_str() {
            "--tenant" => tenant = Some(value.trim().to_lowercase()),
            "--months" => {
                let n: u32 = value
                    .parse()
                    .map_err(|_| format!("--months debe ser un número entre 1 y {MAX_MONTHS}"))?;
                if !(1..=MAX_MONTHS).contains(&n) {
                    return Err(format!("--months debe estar entre 1 y {MAX_MONTHS}"));
                }
                months = Some(n);
            }
            "--note" => {
                let text = value.trim();
                if text.chars().count() > 300 {
                    return Err("--note admite hasta 300 caracteres".into());
                }
                note = Some(text.to_string()).filter(|t| !t.is_empty());
            }
            other => return Err(format!("opción desconocida: {other}\n{USAGE}")),
        }
    }
    let tenant = tenant.ok_or_else(|| format!("falta --tenant <slug>\n{USAGE}"))?;
    let reject = |what: &str| Err(format!("{what} no se usa con «{action}»\n{USAGE}"));
    match action.as_str() {
        "status" if months.is_some() => reject("--months"),
        "status" if note.is_some() => reject("--note"),
        "status" => Ok(Command::Status { tenant }),
        "activate" => {
            let months = months.ok_or_else(|| format!("falta --months <1-{MAX_MONTHS}>"))?;
            Ok(Command::Change { tenant, change: ChangeArg::Activate { months }, note })
        }
        "downgrade" if months.is_some() => reject("--months"),
        "downgrade" => Ok(Command::Change { tenant, change: ChangeArg::Downgrade, note }),
        other => Err(format!("acción desconocida: {other}\n{USAGE}")),
    }
}

/// Ejecuta la orden y devuelve el texto para la terminal.
pub async fn run(pool: &PgPool, command: Command, now: DateTime<Utc>) -> Result<String, String> {
    let slug = match &command {
        Command::Status { tenant } | Command::Change { tenant, .. } => tenant.clone(),
    };
    let mut tx = pool.begin().await.map_err(db)?;
    let (tenant_id, name): (Uuid, String) =
        sqlx::query_as("SELECT id, name FROM tenants WHERE slug = $1")
            .bind(&slug)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db)?
            .ok_or_else(|| format!("no existe ninguna empresa con el slug «{slug}»"))?;

    let mut out = String::new();
    if let Command::Change { change, note, .. } = command {
        let change = match change {
            ChangeArg::Activate { months } => Change::Activate { months },
            ChangeArg::Downgrade => Change::Downgrade,
        };
        service::apply_change(&mut tx, tenant_id, change, "cli", note.as_deref(), now)
            .await
            .map_err(db)?;
        out.push_str("Cambio aplicado.\n\n");
    }

    let sub = service::subscription(&mut tx, tenant_id).await.map_err(db)?;
    let employees = repo::active_employees(&mut tx, tenant_id).await.map_err(db)?;
    let bookings = repo::bookings_this_month(&mut tx, tenant_id).await.map_err(db)?;
    let events = repo::recent_events(&mut tx, tenant_id, 5).await.map_err(db)?;
    tx.commit().await.map_err(db)?;

    out.push_str(&format!("Empresa: {name} ({slug})\n"));
    out.push_str(&format!("Plan: {}\n", describe(&sub, now)));
    out.push_str(&format!("Empleados activos: {employees} · Reservas este mes: {bookings}\n"));
    out.push_str("Últimos cambios:\n");
    for e in events {
        out.push_str(&format!(
            "  {}  {:<13}  {:<4}  {:<19}  {}{}\n",
            fmt_time(e.created_at),
            e.kind,
            plan_name(e.plan),
            e.pro_until.map(|t| format!("hasta {}", fmt_time(t))).unwrap_or_default(),
            e.source,
            e.note.map(|n| format!(" — {n}")).unwrap_or_default(),
        ));
    }
    Ok(out)
}

fn db(e: impl std::fmt::Display) -> String {
    format!("error de base de datos: {e}")
}

fn plan_name(plan: Plan) -> &'static str {
    match plan {
        Plan::Free => "free",
        Plan::Pro => "pro",
    }
}

fn fmt_time(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%d %H:%M UTC").to_string()
}

fn describe(sub: &Subscription, now: DateTime<Utc>) -> String {
    let until = sub.pro_until.map(fmt_time).unwrap_or_default();
    match sub.status(now) {
        Status::Trialing => format!(
            "Pro (prueba, quedan {} días) hasta {until}",
            sub.trial_days_left(now).unwrap_or(0)
        ),
        Status::Active if sub.pro_until.is_none() => "Pro sin caducidad".into(),
        Status::Active => format!("Pro pagado hasta {until}"),
        Status::Expired => format!("Free (el periodo Pro terminó el {until})"),
        Status::Free => "Free".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn parses_the_three_actions() {
        assert_eq!(
            parse(&args("status --tenant Centro")),
            Ok(Command::Status { tenant: "centro".into() })
        );
        assert_eq!(
            parse(&args("activate --tenant centro --months 3 --note Yape")),
            Ok(Command::Change {
                tenant: "centro".into(),
                change: ChangeArg::Activate { months: 3 },
                note: Some("Yape".into()),
            })
        );
        assert_eq!(
            parse(&args("downgrade --tenant centro")),
            Ok(Command::Change {
                tenant: "centro".into(),
                change: ChangeArg::Downgrade,
                note: None
            })
        );
    }

    #[test]
    fn rejects_bad_arguments() {
        for bad in [
            "",
            "status",
            "activate --tenant centro",
            "activate --tenant centro --months 0",
            "activate --tenant centro --months 37",
            "activate --tenant centro --months tres",
            "downgrade --tenant centro --months 1",
            "status --tenant centro --note hola",
            "status --tenant",
            "status --tenant centro --force yes",
            "cancel --tenant centro",
        ] {
            assert!(parse(&args(bad)).is_err(), "debería fallar: «{bad}»");
        }
        let long = vec![
            "downgrade".to_string(),
            "--tenant".into(),
            "centro".into(),
            "--note".into(),
            "x".repeat(301),
        ];
        assert!(parse(&long).is_err());
    }
}
