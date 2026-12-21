//! Validadores reutilizables para `#[validate(custom(function = "..."))]`.

use std::borrow::Cow;

use validator::{ValidateEmail, ValidationError};

/// Email válido (ignorando espacios al inicio y al final) de como mucho 254 caracteres.
pub fn validate_email(value: &str) -> Result<(), ValidationError> {
    let email = value.trim();
    if email.len() <= 254 && email.validate_email() {
        Ok(())
    } else {
        Err(ValidationError::new("email").with_message(Cow::Borrowed("Email no válido")))
    }
}

/// Email opcional en un PATCH: cadena vacía significa «borrar».
pub fn validate_email_or_empty(value: &str) -> Result<(), ValidationError> {
    if value.trim().is_empty() { Ok(()) } else { validate_email(value) }
}

/// Texto visible (nombres): de 1 a 120 caracteres después de recortar espacios.
pub fn validate_display_name(value: &str) -> Result<(), ValidationError> {
    let len = value.trim().chars().count();
    if (1..=120).contains(&len) {
        Ok(())
    } else {
        Err(ValidationError::new("display_name")
            .with_message(Cow::Borrowed("Debe tener entre 1 y 120 caracteres")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email() {
        assert!(validate_email(" ana@example.com ").is_ok());
        assert!(validate_email("no-es-email").is_err());
        assert!(validate_email("").is_err());
    }

    #[test]
    fn email_or_empty() {
        assert!(validate_email_or_empty("").is_ok());
        assert!(validate_email_or_empty("  ").is_ok());
        assert!(validate_email_or_empty("x").is_err());
    }

    #[test]
    fn display_name() {
        assert!(validate_display_name("Ana").is_ok());
        assert!(validate_display_name("   ").is_err());
        assert!(validate_display_name(&"ñ".repeat(120)).is_ok());
        assert!(validate_display_name(&"ñ".repeat(121)).is_err());
    }
}
