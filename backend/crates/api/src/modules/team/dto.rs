use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;
use validator::Validate;

use crate::{
    authz::Role,
    validation::{validate_display_name, validate_email},
};

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct MemberResponse {
    pub user_id: Uuid,
    pub full_name: String,
    pub email: String,
    pub role: Role,
    /// Ficha de empleado vinculada, si la hay.
    pub employee_id: Option<Uuid>,
    pub employee_name: Option<String>,
    pub joined_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct InvitationResponse {
    pub id: Uuid,
    pub email: String,
    pub role: Role,
    pub employee_id: Option<Uuid>,
    pub employee_name: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct CreateInvitationRequest {
    #[validate(custom(function = "validate_email"))]
    pub email: String,
    /// `admin` o `employee` (no se puede invitar a otro propietario).
    pub role: Role,
    /// Ficha de empleado a vincular con la cuenta (opcional).
    pub employee_id: Option<Uuid>,
}

#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct LookupQuery {
    pub token: String,
}

/// Lo que ve quien abre el enlace de invitación (antes de aceptar).
#[derive(Debug, Serialize, ToSchema, sqlx::FromRow)]
pub struct InvitationPreview {
    pub business_name: String,
    pub email: String,
    pub role: Role,
    /// `true` si ya existe una cuenta con ese email: se pide su contraseña en vez de crear otra.
    pub account_exists: bool,
}

#[derive(Debug, Deserialize, Validate, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct AcceptInvitationRequest {
    #[validate(length(min = 1, max = 128, message = "Token no válido"))]
    pub token: String,
    /// Obligatorio solo si aún no existe una cuenta con el email invitado.
    #[validate(custom(function = "validate_display_name"))]
    pub full_name: Option<String>,
    /// Contraseña nueva (cuenta nueva) o la actual (cuenta existente).
    #[validate(length(min = 1, max = 128, message = "Introduce una contraseña"))]
    pub password: String,
}
