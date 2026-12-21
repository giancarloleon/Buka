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
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use utoipa::ToSchema;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("solicitud inválida: {0}")]
    BadRequest(String),
    #[error("no autenticado")]
    Unauthorized,
    #[error("sin permisos")]
    Forbidden,
    #[error("recurso no encontrado")]
    NotFound,
    #[error("conflicto: {0}")]
    Conflict(String),
    #[error("error de validación")]
    Validation(Vec<FieldError>),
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
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            Self::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
            Self::Validation(_) => (StatusCode::UNPROCESSABLE_ENTITY, "validation_error"),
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

        let (message, fields) = match self {
            Self::BadRequest(m) | Self::Conflict(m) => (m, None),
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

        (status, Json(ErrorBody { error: ErrorDetail { code, message, fields } })).into_response()
    }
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
