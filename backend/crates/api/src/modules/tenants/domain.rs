//! Reglas de dominio de las empresas, sin dependencias de HTTP ni de la base de datos.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use validator::ValidationError;

/// Tipo de negocio. Determina los módulos del vertical que se activan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, ToSchema, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum BusinessType {
    Barbershop,
    HairSalon,
    /// Canchas deportivas: cada cancha es un recurso (`employees`) y cada modalidad un servicio.
    SportsCourt,
}

impl BusinessType {
    /// Los recursos son canchas, no personas: sin cuentas vinculadas ni «su agenda».
    pub fn uses_courts(self) -> bool {
        self == BusinessType::SportsCourt
    }

    /// «1 empleado activo» / «1 cancha activa».
    pub fn active_resources(self, n: i64) -> String {
        match (self.uses_courts(), n == 1) {
            (true, true) => format!("{n} cancha activa"),
            (true, false) => format!("{n} canchas activas"),
            (false, true) => format!("{n} empleado activo"),
            (false, false) => format!("{n} empleados activos"),
        }
    }
}

fn invalid(code: &'static str, message: &'static str) -> ValidationError {
    ValidationError::new(code).with_message(Cow::Borrowed(message))
}

/// Slug de la URL pública: 3–63 caracteres `[a-z0-9-]`, sin guion al inicio ni al final.
/// Debe coincidir con el CHECK de `tenants.slug`.
pub fn validate_slug(slug: &str) -> Result<(), ValidationError> {
    let ok = (3..=63).contains(&slug.len())
        && slug.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !slug.starts_with('-')
        && !slug.ends_with('-');
    if ok {
        Ok(())
    } else {
        Err(invalid(
            "slug",
            "Usa de 3 a 63 letras minúsculas, números o guiones (sin guion al inicio ni al final)",
        ))
    }
}

/// Zona horaria IANA conocida (p. ej. `America/Lima`).
pub fn validate_timezone(tz: &str) -> Result<(), ValidationError> {
    tz.parse::<chrono_tz::Tz>()
        .map(|_| ())
        .map_err(|_| invalid("timezone", "Zona horaria no válida"))
}

/// Código de moneda ISO 4217 (tres letras mayúsculas).
pub fn validate_currency(code: &str) -> Result<(), ValidationError> {
    if code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase()) {
        Ok(())
    } else {
        Err(invalid("currency", "Código de moneda no válido (p. ej. PEN, USD, EUR)"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        for ok in ["abc", "barberia-centro", "a1-b2", &"a".repeat(63)] {
            assert!(validate_slug(ok).is_ok(), "{ok}");
        }
        for bad in ["ab", "-abc", "abc-", "Abc", "bar bería", "a_b", &"a".repeat(64)] {
            assert!(validate_slug(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn timezones() {
        assert!(validate_timezone("America/Lima").is_ok());
        assert!(validate_timezone("Europe/Madrid").is_ok());
        assert!(validate_timezone("Mars/Olympus").is_err());
        assert!(validate_timezone("").is_err());
    }

    #[test]
    fn currencies() {
        assert!(validate_currency("PEN").is_ok());
        assert!(validate_currency("usd").is_err());
        assert!(validate_currency("EURO").is_err());
    }
}
