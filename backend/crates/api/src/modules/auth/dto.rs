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
    /// Tiene activada la verificación en dos pasos.
    pub two_factor_enabled: bool,
    /// Email nuevo pendiente de confirmar desde su buzón, si hay un cambio en curso.
    pub pending_email: Option<String>,
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct TenantSummary {
    pub id: Uuid,
    pub slug: String,
    pub name: String,
    pub role: Role,
    /// Ficha de empleado vinculada a la cuenta en esta empresa, si la hay.
    pub employee_id: Option<Uuid>,
    /// Decide el vocabulario del panel (empleados o canchas).
    pub business_type: BusinessType,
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

// --- Login en dos pasos --------------------------------------------------------

/// Respuesta del login: la sesión, o el aviso de que falta el segundo paso.
#[derive(Debug, Serialize, ToSchema)]
#[serde(untagged)]
pub enum LoginResponse {
    Session(MeResponse),
    TwoFactor(TwoFactorRequired),
}

/// La contraseña es correcta pero la cuenta tiene 2FA: hay que enviar el código a
/// `POST /auth/login/2fa` (la cookie `rp_2fa` identifica el login a medias, 5 min).
#[derive(Debug, Serialize, ToSchema)]
pub struct TwoFactorRequired {
    pub two_factor_required: bool,
}

/// Código de la app de autenticación (6 dígitos) o código de recuperación.
#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct TwoFactorCodeRequest {
    #[validate(length(min = 1, max = 32, message = "Introduce el código"))]
    pub code: String,
}

// --- Gestión de la 2FA -----------------------------------------------------------

#[derive(Debug, Serialize, ToSchema)]
pub struct TwoFactorStatus {
    pub enabled: bool,
    /// Códigos de recuperación sin usar.
    pub recovery_codes_remaining: i64,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PasswordConfirmation {
    #[validate(length(min = 1, max = PASSWORD_MAX, message = "Introduce tu contraseña"))]
    pub password: String,
}

/// Secreto para la app de autenticación. Se muestra una vez, mientras se activa.
#[derive(Debug, Serialize, ToSchema)]
pub struct TwoFactorSetup {
    /// Secreto en base32, para escribirlo a mano si no se puede escanear el QR.
    pub secret: String,
    /// URI `otpauth://` que se muestra como QR.
    pub otpauth_uri: String,
}

/// Contraseña y código actual (para desactivar o generar códigos nuevos).
#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct PasswordAndCode {
    #[validate(length(min = 1, max = PASSWORD_MAX, message = "Introduce tu contraseña"))]
    pub password: String,
    #[validate(length(min = 1, max = 32, message = "Introduce el código"))]
    pub code: String,
}

/// Códigos de recuperación nuevos. Solo se muestran esta vez.
#[derive(Debug, Serialize, ToSchema)]
pub struct RecoveryCodes {
    pub recovery_codes: Vec<String>,
}

// --- Cambio de email -------------------------------------------------------------

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ChangeEmailRequest {
    #[validate(custom(function = "validate_email"))]
    pub new_email: String,
    #[validate(length(min = 1, max = PASSWORD_MAX, message = "Introduce tu contraseña"))]
    pub password: String,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct ConfirmEmailChangeRequest {
    #[validate(length(min = 1, max = 128, message = "Token no válido"))]
    pub token: String,
}
