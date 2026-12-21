use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;
use validator::Validate;

use crate::{
    authz::Role,
    modules::tenants::domain::{BusinessType, validate_currency, validate_slug, validate_timezone},
    validation::{validate_display_name, validate_email},
};

/// Límite superior para evitar abusos de CPU con Argon2 sobre entradas enormes.
const PASSWORD_MAX: u64 = 128;

/// Alta de un negocio: crea el usuario Owner, la empresa y la membresía.
#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct RegisterRequest {
    #[validate(custom(function = "validate_display_name"))]
    pub full_name: String,
    #[validate(custom(function = "validate_email"))]
    pub email: String,
    #[validate(length(min = 8, max = PASSWORD_MAX, message = "La contraseña debe tener entre 8 y 128 caracteres"))]
    pub password: String,
    #[validate(custom(function = "validate_display_name"))]
    pub business_name: String,
    #[validate(custom(function = "validate_slug"))]
    pub business_slug: String,
    pub business_type: BusinessType,
    #[validate(custom(function = "validate_timezone"))]
    pub timezone: String,
    #[validate(custom(function = "validate_currency"))]
    pub currency: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct LoginRequest {
    #[validate(length(min = 1, max = 254, message = "Introduce tu email"))]
    pub email: String,
    #[validate(length(min = 1, max = PASSWORD_MAX, message = "Introduce tu contraseña"))]
    pub password: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ForgotPasswordRequest {
    #[validate(custom(function = "validate_email"))]
    pub email: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ResetPasswordRequest {
    #[validate(length(min = 1, max = 128, message = "Token no válido"))]
    pub token: String,
    #[validate(length(min = 8, max = PASSWORD_MAX, message = "La contraseña debe tener entre 8 y 128 caracteres"))]
    pub new_password: String,
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct UserDto {
    pub id: Uuid,
    pub email: String,
    pub full_name: String,
    pub is_superadmin: bool,
    /// `false` hasta que abre el enlace de verificación (su página pública no se publica).
    pub email_verified: bool,
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct TenantSummary {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub role: Role,
    /// Ficha de empleado vinculada a la cuenta en esta empresa, si la hay.
    pub employee_id: Option<Uuid>,
}

/// Usuario autenticado y su empresa activa.
#[derive(Debug, Serialize, ToSchema)]
pub struct MeResponse {
    pub user: UserDto,
    pub tenant: Option<TenantSummary>,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct CsrfResponse {
    pub csrf_token: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct MessageResponse {
    pub message: String,
}

/// Normaliza un email para guardarlo y compararlo (la columna es `citext`).
pub fn normalize_email(email: &str) -> String {
    email.trim().to_lowercase()
}

/// Empresa a la que pertenece el usuario (para cambiar de empresa activa).
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct MembershipSummary {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub role: Role,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct SwitchTenantRequest {
    pub tenant_id: Uuid,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct VerifyEmailRequest {
    #[validate(length(min = 1, max = 128, message = "Token no válido"))]
    pub token: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangePasswordRequest {
    #[validate(length(min = 1, max = PASSWORD_MAX, message = "Introduce tu contraseña actual"))]
    pub current_password: String,
    #[validate(length(min = 8, max = PASSWORD_MAX, message = "La contraseña debe tener entre 8 y 128 caracteres"))]
    pub new_password: String,
}

/// Sesión abierta del usuario.
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct SessionDto {
    pub id: Uuid,
    /// Resumen del navegador y sistema, p. ej. "Chrome en Windows".
    pub device: String,
    pub created_at: DateTime<Utc>,
    pub last_seen_at: DateTime<Utc>,
    /// Es la sesión desde la que se hace la petición.
    pub current: bool,
}
