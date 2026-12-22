//! Manejo centralizado de errores.
//!
//! Todos los handlers devuelven `Result<T, AppError>`. `AppError` se convierte
//! en una respuesta JSON uniforme:
//!
//! ```json
//! { "error": { "code": "not_found", "message": "Recurso no encontrado" } }
//! ```
//!
//! Los errores internos se registran con detalle en los logs pero el cliente
//! solo recibe un mensaje genérico, para no filtrar información sensible.

use axum::{
    Json,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("solicitud inválida: {0}")]
    BadRequest(String),
    #[error("Debes iniciar sesión")]
    Unauthorized,
    #[error("Email o contraseña incorrectos")]
    InvalidCredentials,
    #[error("No tienes permisos para esta acción")]
    Forbidden,
    #[error("Token CSRF ausente o inválido")]
    CsrfInvalid,
    #[error("Demasiadas solicitudes; inténtalo en {retry_after_secs} s")]
    TooManyRequests { retry_after_secs: u64 },
    #[error("recurso no encontrado")]
    NotFound,
    /// Conflicto con el estado actual (p. ej. email ya registrado). `field`
    /// permite al frontend señalar el input afectado.
    #[error("{message}")]
    Conflict { message: String, field: Option<&'static str> },
    #[error("error de validación")]
    Validation(Vec<FieldError>),
    /// La acción supera un límite del plan de la empresa (402). El mensaje
    /// explica el límite; el frontend enlaza a «Plan y facturación».
    #[error("{0}")]
    PlanLimit(String),
    #[error("servicio no disponible")]
    ServiceUnavailable,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error(transparent)]
    Internal(#[from] Box<dyn std::error::Error + Send + Sync>),
}

/// Error de un campo concreto, para que el frontend lo muestre junto al input.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct FieldError {
    pub field: String,
    pub message: String,
}

#[derive(Serialize, ToSchema)]
pub struct ErrorBody {
    pub error: ErrorDetail,
}

#[derive(Serialize, ToSchema)]
pub struct ErrorDetail {
    /// Código estable y legible por máquina (p. ej. `not_found`).
    pub code: &'static str,
    /// Mensaje para humanos; no contiene detalles internos.
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fields: Option<Vec<FieldError>>,
}

impl AppError {
    fn status_and_code(&self) -> (StatusCode, &'static str) {
        match self {
            Self::BadRequest(_) => (StatusCode::BAD_REQUEST, "bad_request"),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            Self::InvalidCredentials => (StatusCode::UNAUTHORIZED, "invalid_credentials"),
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            Self::CsrfInvalid => (StatusCode::FORBIDDEN, "csrf_invalid"),
            Self::TooManyRequests { .. } => (StatusCode::TOO_MANY_REQUESTS, "too_many_requests"),
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            Self::Conflict { .. } => (StatusCode::CONFLICT, "conflict"),
            Self::Validation(_) => (StatusCode::UNPROCESSABLE_ENTITY, "validation_error"),
            Self::PlanLimit(_) => (StatusCode::PAYMENT_REQUIRED, "plan_limit"),
            Self::ServiceUnavailable => (StatusCode::SERVICE_UNAVAILABLE, "service_unavailable"),
            Self::Database(sqlx::Error::RowNotFound) => (StatusCode::NOT_FOUND, "not_found"),
            Self::Database(_) | Self::Internal(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "internal_error")
            }
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = self.status_and_code();
        let retry_after = match &self {
            Self::TooManyRequests { retry_after_secs } => Some(*retry_after_secs),
            _ => None,
        };

        let (message, fields) = match self {
            Self::BadRequest(m) | Self::PlanLimit(m) => (m, None),
            Self::Conflict { message, field } => {
                let fields =
                    field.map(|f| vec![FieldError { field: f.into(), message: message.clone() }]);
                (message, fields)
            }
            Self::Validation(fields) => ("Los datos enviados no son válidos".into(), Some(fields)),
            Self::Database(sqlx::Error::RowNotFound) => ("Recurso no encontrado".into(), None),
            Self::Database(ref e) => {
                tracing::error!(error = %e, "error de base de datos");
                ("Error interno del servidor".into(), None)
            }
            Self::Internal(ref e) => {
                tracing::error!(error = %e, "error interno");
                ("Error interno del servidor".into(), None)
            }
            other => (other.to_string(), None),
        };

        let mut response =
            (status, Json(ErrorBody { error: ErrorDetail { code, message, fields } }))
                .into_response();
        if let Some(secs) = retry_after {
            response.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(secs));
        }
        response
    }
}

/// Convierte los errores de `validator` en la lista de campos de la respuesta.
/// Los campos anidados se nombran con su ruta: `customer.phone`, `items[2].name`.
impl From<validator::ValidationErrors> for AppError {
    fn from(errors: validator::ValidationErrors) -> Self {
        let mut fields = Vec::new();
        flatten_validation(&errors, "", &mut fields);
        // Orden estable para respuestas deterministas.
        fields.sort_by(|a, b| a.field.cmp(&b.field));
        Self::Validation(fields)
    }
}

fn flatten_validation(
    errors: &validator::ValidationErrors,
    prefix: &str,
    out: &mut Vec<FieldError>,
) {
    use validator::ValidationErrorsKind;
    for (name, kind) in errors.errors() {
        let path = if prefix.is_empty() { name.to_string() } else { format!("{prefix}.{name}") };
        match kind {
            ValidationErrorsKind::Field(errs) => out.extend(errs.iter().map(|e| FieldError {
                field: path.clone(),
                message: e.message.as_deref().unwrap_or("Valor no válido").to_string(),
            })),
            ValidationErrorsKind::Struct(nested) => flatten_validation(nested, &path, out),
            ValidationErrorsKind::List(items) => {
                for (index, nested) in items {
                    flatten_validation(nested, &format!("{path}[{index}]"), out);
                }
            }
        }
    }
}

/// `true` si el error es una violación de clave foránea de la restricción indicada.
/// Incluye `ON DELETE RESTRICT`, que PostgreSQL reporta como 23001 en lugar de 23503.
pub fn is_foreign_key_violation(err: &sqlx::Error, constraint: &str) -> bool {
    matches!(err, sqlx::Error::Database(db)
        if (db.is_foreign_key_violation() || db.code().as_deref() == Some("23001"))
            && db.constraint() == Some(constraint))
}

/// `true` si el error es una violación de la restricción EXCLUDE indicada (SQLSTATE 23P01).
pub fn is_exclusion_violation(err: &sqlx::Error, constraint: &str) -> bool {
    matches!(err, sqlx::Error::Database(db) if db.code().as_deref() == Some("23P01") && db.constraint() == Some(constraint))
}

/// `true` si el error es una violación de la restricción UNIQUE indicada.
pub fn is_unique_violation(err: &sqlx::Error, constraint: &str) -> bool {
    matches!(err, sqlx::Error::Database(db) if db.is_unique_violation() && db.constraint() == Some(constraint))
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;

    async fn body_json(err: AppError) -> (StatusCode, serde_json::Value) {
        let res = err.into_response();
        let status = res.status();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        (status, serde_json::from_slice(&bytes).unwrap())
    }

    #[tokio::test]
    async fn not_found_maps_to_404() {
        let (status, body) = body_json(AppError::NotFound).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(body["error"]["code"], "not_found");
    }

    #[tokio::test]
    async fn row_not_found_maps_to_404() {
        let (status, _) = body_json(AppError::Database(sqlx::Error::RowNotFound)).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[tokio::test]
    async fn internal_errors_do_not_leak_details() {
        let err = AppError::Database(sqlx::Error::Protocol("password=hunter2".into()));
        let (status, body) = body_json(err).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body["error"]["code"], "internal_error");
        assert!(!body.to_string().contains("hunter2"));
    }

    #[tokio::test]
    async fn too_many_requests_sets_retry_after() {
        let res = AppError::TooManyRequests { retry_after_secs: 7 }.into_response();
        assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(res.headers()[header::RETRY_AFTER], "7");
    }

    #[tokio::test]
    async fn plan_limit_maps_to_402() {
        let (status, body) = body_json(AppError::PlanLimit("límite".into())).await;
        assert_eq!(status, StatusCode::PAYMENT_REQUIRED);
        assert_eq!(body["error"]["code"], "plan_limit");
        assert_eq!(body["error"]["message"], "límite");
    }

    #[tokio::test]
    async fn conflict_points_to_field() {
        let err = AppError::Conflict { message: "ya existe".into(), field: Some("email") };
        let (status, body) = body_json(err).await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(body["error"]["fields"][0]["field"], "email");
    }

    #[test]
    fn nested_validation_errors_use_dotted_paths() {
        use validator::Validate;
        #[derive(Validate)]
        struct Inner {
            #[validate(length(min = 2, message = "corto"))]
            name: String,
        }
        #[derive(Validate)]
        struct Outer {
            #[validate(nested)]
            customer: Inner,
            #[validate(range(min = 1, message = "mínimo 1"))]
            qty: i32,
        }
        let errs = Outer { customer: Inner { name: "a".into() }, qty: 0 }.validate().unwrap_err();
        let AppError::Validation(fields) = AppError::from(errs) else {
            panic!("esperaba Validation")
        };
        let names: Vec<_> = fields.iter().map(|f| f.field.as_str()).collect();
        assert_eq!(names, ["customer.name", "qty"]);
    }

    #[tokio::test]
    async fn validation_includes_fields() {
        let err = AppError::Validation(vec![FieldError {
            field: "email".into(),
            message: "formato inválido".into(),
        }]);
        let (status, body) = body_json(err).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body["error"]["fields"][0]["field"], "email");
    }
}
