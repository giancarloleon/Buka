//! Textos de los correos. Funciones puras: se prueban sin base de datos.

use chrono::{DateTime, Utc};

use super::{Kind, repo::BookingInfo};
use crate::modules::{bookings::domain::BookingStatus, tenants::domain::BusinessType};

/// Fecha y hora de la cita en la zona del local, p. ej. "05/01/2027 a las 10:00".
pub fn local_time(starts_at: DateTime<Utc>, timezone: &str) -> String {
    timezone
        .parse::<chrono_tz::Tz>()
        .map(|tz| starts_at.with_timezone(&tz).format("%d/%m/%Y a las %H:%M").to_string())
        .unwrap_or_else(|_| starts_at.to_rfc3339())
}

/// «Corte con Luis» / «Fútbol 5 en Cancha 1».
fn what(b: &BookingInfo) -> String {
    let joiner = if b.business_type.uses_courts() { "en" } else { "con" };
    format!("{} {joiner} {}", b.service_name, b.employee_name)
}

/// Reserva fija: fechas y datos comunes, leídos al enviar el correo.
#[derive(Debug)]
pub struct SeriesInfo {
    pub business_name: String,
    pub business_type: BusinessType,
    pub customer_name: String,
    pub service_name: String,
    pub employee_name: String,
    pub timezone: String,
    pub dates: Vec<DateTime<Utc>>,
}

/// Correo único al cliente de una reserva fija creada o cancelada.
pub fn series(kind: Kind, s: &SeriesInfo) -> Message {
    let joiner = if s.business_type.uses_courts() { "en" } else { "con" };
    let what = format!("{} {joiner} {}", s.service_name, s.employee_name);
    let list = s
        .dates
        .iter()
        .map(|d| format!("- {}", local_time(*d, &s.timezone)))
        .collect::<Vec<_>>()
        .join("\n");
    let n = s.dates.len();
    let (subject, intro) = if kind == Kind::BookingSeriesCancelled {
        (
            format!("Reserva fija cancelada en {}", s.business_name),
            format!("El negocio ha cancelado tu reserva fija. Estas {n} fechas quedan anuladas:"),
        )
    } else {
        (
            format!("Tu reserva fija en {}: {n} fechas", s.business_name),
            format!("El negocio te ha reservado {what} estas {n} fechas:"),
        )
    };
    let footer = if kind == Kind::BookingSeriesCancelled {
        ""
    } else {
        "\n\nEl pago se hace en el local. Antes de cada cita te llegará un recordatorio con un \
         enlace para cancelarla si ese día no puedes ir."
    };
    Message {
        subject,
        text: format!(
            "Hola {name},\n\n{intro}\n{list}{footer}\n\n{business}",
            name = s.customer_name,
            business = s.business_name
        ),
    }
}

pub struct Message {
    pub subject: String,
    pub text: String,
}

/// Correo al cliente. `manage_url` es su enlace para ver, cambiar o cancelar la reserva.
pub fn customer(kind: Kind, b: &BookingInfo, manage_url: Option<&str>) -> Message {
    let when = local_time(b.starts_at, &b.timezone);
    let (subject, intro) = match kind {
        Kind::BookingCreated if b.status == BookingStatus::Pending => (
            format!("Solicitud de reserva en {}: {when}", b.business_name),
            "Tu solicitud está pendiente: el negocio la confirmará en breve.",
        ),
        Kind::BookingCreated => {
            (format!("Reserva en {}: {when}", b.business_name), "Tu reserva está confirmada.")
        }
        Kind::BookingConfirmed => (
            format!("Reserva confirmada en {}: {when}", b.business_name),
            "El negocio ha confirmado tu reserva.",
        ),
        Kind::BookingRescheduled => (
            format!("Tu reserva en {} ha cambiado: {when}", b.business_name),
            "El negocio ha cambiado la hora de tu reserva. Esta es la nueva:",
        ),
        Kind::BookingRescheduledByCustomer if b.status == BookingStatus::Pending => (
            format!("Solicitud de cambio en {}: {when}", b.business_name),
            "Hemos recibido tu cambio de hora. Está pendiente de que el negocio lo confirme:",
        ),
        Kind::BookingRescheduledByCustomer => (
            format!("Has cambiado tu reserva en {}: {when}", b.business_name),
            "Tu cambio de hora está confirmado. Esta es tu nueva cita:",
        ),
        Kind::BookingCancelled => (
            format!("Reserva cancelada en {}", b.business_name),
            "El negocio ha cancelado tu reserva. Si quieres, puedes reservar otra hora.",
        ),
        Kind::BookingReminder => (
            format!("Recordatorio: tu cita en {} el {when}", b.business_name),
            "Te recordamos tu próxima cita.",
        ),
        // No son correos al cliente; `worker` nunca llega aquí con ellos.
        Kind::TeamBookingCreated
        | Kind::TeamBookingCancelled
        | Kind::TeamBookingRescheduled
        | Kind::PlanEnding
        | Kind::PlanEnded
        | Kind::BookingSeriesCreated
        | Kind::BookingSeriesCancelled => (b.business_name.clone(), "Aviso de reserva."),
    };
    let link = match manage_url {
        Some(url) => format!("\n\nPara ver, cambiar o cancelar tu reserva:\n{url}"),
        None => String::new(),
    };
    // No hay pagos online: se paga en el local.
    let payment =
        if kind == Kind::BookingCancelled { "" } else { "\nEl pago se hace en el local." };
    Message {
        subject,
        text: format!(
            "Hola {name},\n\n{intro}\n\n{what}\n{when}{payment}{link}\n\n{business}",
            name = b.customer_name,
            what = what(b),
            business = b.business_name,
        ),
    }
}

/// Aviso al equipo de una reserva o cancelación hecha por el cliente en la página pública.
pub fn team(kind: Kind, b: &BookingInfo, agenda_url: &str) -> Message {
    let when = local_time(b.starts_at, &b.timezone);
    let (subject, intro) = match kind {
        Kind::TeamBookingCancelled => (
            format!("Cancelación: {} el {when}", b.customer_name),
            "Un cliente ha cancelado su reserva desde la página pública.",
        ),
        Kind::TeamBookingRescheduled if b.status == BookingStatus::Pending => (
            format!("Cambio de hora por confirmar: {} el {when}", b.customer_name),
            "Un cliente ha cambiado la hora de su reserva desde su enlace. Está pendiente de que la confirméis.",
        ),
        Kind::TeamBookingRescheduled => (
            format!("Cambio de hora: {} el {when}", b.customer_name),
            "Un cliente ha cambiado la hora de su reserva desde su enlace. Esta es la nueva:",
        ),
        _ if b.status == BookingStatus::Pending => (
            format!("Solicitud de reserva: {} el {when}", b.customer_name),
            "Nueva solicitud desde la página pública. Está pendiente de que la confirméis.",
        ),
        _ => (
            format!("Nueva reserva: {} el {when}", b.customer_name),
            "Nueva reserva desde la página pública.",
        ),
    };
    let contact = [b.customer_phone.as_deref(), b.customer_email.as_deref()]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    Message {
        subject,
        text: format!(
            "{intro}\n\n{what}\n{when}\nCliente: {customer}{contact}\n\n\
             Agenda: {agenda_url}",
            what = what(b),
            customer = b.customer_name,
            contact = if contact.is_empty() { String::new() } else { format!(" ({contact})") },
        ),
    }
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    fn info(status: BookingStatus) -> BookingInfo {
        BookingInfo {
            status,
            business_type: BusinessType::Barbershop,
            starts_at: Utc.with_ymd_and_hms(2027, 1, 5, 15, 0, 0).unwrap(),
            timezone: "America/Lima".into(),
            business_name: "Barbería Centro".into(),
            slug: "centro".into(),
            service_name: "Corte".into(),
            employee_name: "Luis".into(),
            customer_name: "Carlos".into(),
            customer_email: Some("c@example.com".into()),
            customer_phone: Some("+51 999".into()),
        }
    }

    #[test]
    fn times_are_shown_in_the_branch_timezone() {
        let b = info(BookingStatus::Confirmed);
        assert_eq!(local_time(b.starts_at, "America/Lima"), "05/01/2027 a las 10:00");
    }

    #[test]
    fn customer_emails_depend_on_kind_and_status() {
        let url = "http://app.test/b/centro/reserva/1?token=t";
        let created = customer(Kind::BookingCreated, &info(BookingStatus::Confirmed), Some(url));
        assert!(created.text.contains("confirmada") && created.text.contains(url));
        assert!(
            created
                .text
                .contains("Corte con Luis\n05/01/2027 a las 10:00\nEl pago se hace en el local.")
        );
        let pending = customer(Kind::BookingCreated, &info(BookingStatus::Pending), Some(url));
        assert!(pending.subject.starts_with("Solicitud") && pending.text.contains("pendiente"));
        let reminder = customer(Kind::BookingReminder, &info(BookingStatus::Confirmed), Some(url));
        assert!(reminder.subject.contains("Recordatorio") && reminder.text.contains("10:00"));
        let moved = customer(
            Kind::BookingRescheduledByCustomer,
            &info(BookingStatus::Confirmed),
            Some(url),
        );
        assert!(moved.subject.starts_with("Has cambiado tu reserva") && moved.text.contains(url));
        let cancelled = customer(Kind::BookingCancelled, &info(BookingStatus::Cancelled), None);
        assert!(cancelled.text.contains("cancelado") && !cancelled.text.contains("http"));
        assert!(!cancelled.text.contains("El pago"));
        let court = BookingInfo {
            business_type: BusinessType::SportsCourt,
            service_name: "Fútbol 5".into(),
            employee_name: "Cancha 1".into(),
            ..info(BookingStatus::Confirmed)
        };
        assert!(customer(Kind::BookingCreated, &court, None).text.contains("Fútbol 5 en Cancha 1"));
        assert!(team(Kind::TeamBookingCreated, &court, "u").text.contains("Fútbol 5 en Cancha 1"));
    }

    #[test]
    fn series_emails_list_every_date() {
        let s = SeriesInfo {
            business_name: "Canchas El Golazo".into(),
            business_type: BusinessType::SportsCourt,
            customer_name: "Los Tigres".into(),
            service_name: "Fútbol 5".into(),
            employee_name: "Cancha 1".into(),
            timezone: "America/Lima".into(),
            dates: vec![
                Utc.with_ymd_and_hms(2027, 1, 5, 1, 0, 0).unwrap(),
                Utc.with_ymd_and_hms(2027, 1, 12, 1, 0, 0).unwrap(),
            ],
        };
        let m = series(Kind::BookingSeriesCreated, &s);
        assert_eq!(m.subject, "Tu reserva fija en Canchas El Golazo: 2 fechas");
        assert!(
            m.text.contains("Fútbol 5 en Cancha 1 estas 2 fechas:\n- 04/01/2027 a las 20:00\n- 11/01/2027 a las 20:00"),
            "{}",
            m.text
        );
        assert!(m.text.contains("El pago se hace en el local"));
        let m = series(Kind::BookingSeriesCancelled, &s);
        assert!(m.subject.starts_with("Reserva fija cancelada"));
        assert!(m.text.contains("2 fechas quedan anuladas"));
    }

    #[test]
    fn team_alerts_include_customer_contact_and_agenda() {
        let m =
            team(Kind::TeamBookingCreated, &info(BookingStatus::Confirmed), "http://app.test/app");
        assert!(m.subject.starts_with("Nueva reserva: Carlos"));
        assert!(
            m.text.contains("+51 999 · c@example.com") && m.text.contains("http://app.test/app")
        );
        let m = team(Kind::TeamBookingCancelled, &info(BookingStatus::Cancelled), "u");
        assert!(m.subject.starts_with("Cancelación"));
        let m = team(Kind::TeamBookingRescheduled, &info(BookingStatus::Pending), "u");
        assert!(m.subject.starts_with("Cambio de hora por confirmar"));
    }
}
