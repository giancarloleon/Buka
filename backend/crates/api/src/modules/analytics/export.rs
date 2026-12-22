//! F8.3 — Exportación a CSV de las reservas de un periodo (fecha de inicio en fechas
//! locales de la sucursal principal, como el resto del panel).
//!
//! - Una fila por reserva, en cualquier estado, con la fecha y las horas en la zona
//!   de su sucursal.
//! - RFC 4180: separador `,`, comillas dobles cuando hace falta y fin de línea CRLF.
//!   Empieza con BOM UTF-8 para que las hojas de cálculo lean bien los acentos.
//! - Contra la inyección de fórmulas, una celda que empieza por `=`, `+`, `-`, `@`,
//!   tabulador o retorno de carro lleva delante un apóstrofo (recomendación de OWASP).
//! - Incluye el contacto del cliente: solo lo descargan propietario y administradores,
//!   que ya lo ven en el panel. No se registra nada del contenido en los logs.
//!
//! Se escribe a mano (unas pocas líneas) para no añadir una dependencia.

use axum::{
    extract::State,
    http::header,
    response::{IntoResponse, Response},
};
use chrono::NaiveDate;
use uuid::Uuid;

use crate::{
    authz::{Permission, TenantCtx},
    error::AppResult,
    extract::ApiQuery,
    modules::{
        billing,
        dashboard::{SummaryQuery, in_local_range, timezone_and_currency},
    },
    state::AppState,
};

#[derive(sqlx::FromRow)]
struct Row {
    date: String,
    start_time: String,
    end_time: String,
    status: String,
    channel: String,
    service: String,
    resource: String,
    customer: String,
    phone: Option<String>,
    email: Option<String>,
    price_cents: i64,
    currency: String,
}

#[utoipa::path(get, path = "/api/v1/analytics/bookings.csv", tag = "analytics", params(SummaryQuery),
    responses((status = 200, content_type = "text/csv", body = String), (status = 400), (status = 402),
              (status = 403)))]
pub async fn bookings_csv(
    State(s): State<AppState>,
    ctx: TenantCtx,
    ApiQuery(q): ApiQuery<SummaryQuery>,
) -> AppResult<Response> {
    ctx.require(Permission::ReportsRead)?;
    q.validate()?;
    let mut tx = ctx.begin(&s.db).await?;
    billing::service::ensure_analytics(&mut tx, ctx.tenant_id).await?;
    let body = build(&mut tx, ctx.tenant_id, q.from_date, q.to_date).await?;
    tx.commit().await?;

    let filename = format!("reservas-{}-{}.csv", q.from_date, q.to_date);
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{filename}\"")),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        body,
    )
        .into_response())
}

async fn build(
    conn: &mut sqlx::PgConnection,
    tenant_id: Uuid,
    from: NaiveDate,
    to: NaiveDate,
) -> AppResult<String> {
    let (timezone, _) = timezone_and_currency(conn, tenant_id).await?;
    let business_type: String =
        sqlx::query_scalar("SELECT business_type FROM tenants WHERE id = $1")
            .bind(tenant_id)
            .fetch_one(&mut *conn)
            .await?;
    let (service_label, resource_label) = if business_type == "sports_court" {
        ("Modalidad", "Cancha")
    } else {
        ("Servicio", "Empleado")
    };

    let rows: Vec<Row> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "SELECT to_char(b.starts_at AT TIME ZONE br.timezone, 'YYYY-MM-DD') AS date,
                to_char(b.starts_at AT TIME ZONE br.timezone, 'HH24:MI') AS start_time,
                to_char(b.ends_at AT TIME ZONE br.timezone, 'HH24:MI') AS end_time,
                b.status,
                CASE WHEN b.series_id IS NOT NULL THEN 'recurring'
                     WHEN b.created_by IS NULL THEN 'online'
                     ELSE 'panel' END AS channel,
                s.name AS service, e.display_name AS resource,
                c.full_name AS customer, c.phone, c.email::text AS email,
                b.price_cents, b.currency
         FROM bookings b
         JOIN branches br ON br.tenant_id = b.tenant_id AND br.id = b.branch_id
         JOIN services s ON s.tenant_id = b.tenant_id AND s.id = b.service_id
         JOIN employees e ON e.tenant_id = b.tenant_id AND e.id = b.employee_id
         JOIN customers c ON c.tenant_id = b.tenant_id AND c.id = b.customer_id
         WHERE b.tenant_id = $1 AND {range}
         ORDER BY b.starts_at, b.id",
        range = in_local_range("b.starts_at"),
    )))
    .bind(tenant_id)
    .bind(from)
    .bind(to)
    .bind(&timezone)
    .fetch_all(&mut *conn)
    .await?;

    let mut out = String::from("\u{feff}");
    push_line(
        &mut out,
        &[
            "Fecha",
            "Inicio",
            "Fin",
            "Estado",
            "Canal",
            service_label,
            resource_label,
            "Cliente",
            "Teléfono",
            "Email",
            "Precio",
            "Moneda",
        ],
    );
    for r in rows {
        let price = format_price(r.price_cents);
        push_line(
            &mut out,
            &[
                &r.date,
                &r.start_time,
                &r.end_time,
                status_label(&r.status),
                channel_label(&r.channel),
                &r.service,
                &r.resource,
                &r.customer,
                r.phone.as_deref().unwrap_or(""),
                r.email.as_deref().unwrap_or(""),
                &price,
                &r.currency,
            ],
        );
    }
    Ok(out)
}

fn status_label(status: &str) -> &'static str {
    match status {
        "pending" => "Pendiente",
        "confirmed" => "Confirmada",
        "completed" => "Completada",
        "cancelled" => "Cancelada",
        "no_show" => "No se presentó",
        _ => "Otro",
    }
}

fn channel_label(channel: &str) -> &'static str {
    match channel {
        "online" => "Online",
        "recurring" => "Fija",
        _ => "Panel",
    }
}

/// Céntimos → «80.00» (punto decimal: lo entienden todas las hojas de cálculo al importar).
fn format_price(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let abs = cents.unsigned_abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

fn push_line(out: &mut String, cells: &[&str]) {
    for (i, value) in cells.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&cell(value));
    }
    out.push_str("\r\n");
}

/// Una celda CSV, protegida contra fórmulas y entre comillas si hace falta.
fn cell(value: &str) -> String {
    let guarded = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        format!("'{value}")
    } else {
        value.to_string()
    };
    if guarded.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_are_quoted_and_guarded_against_formulas() {
        assert_eq!(cell("Fútbol 7"), "Fútbol 7");
        assert_eq!(cell("Ruiz, Carlos"), "\"Ruiz, Carlos\"");
        assert_eq!(cell("El \"Tigre\""), "\"El \"\"Tigre\"\"\"");
        assert_eq!(cell("línea\nnueva"), "\"línea\nnueva\"");
        assert_eq!(cell("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
        assert_eq!(cell("+51 999 111 222"), "'+51 999 111 222");
        assert_eq!(cell("@SUM(A1)"), "'@SUM(A1)");
        assert_eq!(cell("-2"), "'-2");
    }

    #[test]
    fn prices_use_a_decimal_point() {
        assert_eq!(format_price(8000), "80.00");
        assert_eq!(format_price(5), "0.05");
        assert_eq!(format_price(-150), "-1.50");
    }
}
