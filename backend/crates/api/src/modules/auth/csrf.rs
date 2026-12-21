//! Protección CSRF con el patrón double-submit.
//!
//! La cookie de sesión ya es `SameSite=Lax`, que bloquea los POST entre sitios.
//! Como defensa en profundidad, toda petición que modifica estado debe enviar
//! la cabecera `X-CSRF-Token` con el mismo valor que la cookie `rp_csrf`.
//! Un sitio externo no puede leer esa cookie y, por tanto, no puede copiarla.

use axum::{
    extract::Request,
    http::Method,
    middleware::Next,
    response::{IntoResponse, Response},
};
use axum_extra::extract::cookie::CookieJar;
use subtle::ConstantTimeEq;

use super::session::{CSRF_COOKIE, CSRF_HEADER};
use crate::error::AppError;

pub async fn require_csrf(req: Request, next: Next) -> Response {
    if matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS) {
        return next.run(req).await;
    }

    let jar = CookieJar::from_headers(req.headers());
    let cookie = jar.get(CSRF_COOKIE).map(|c| c.value().as_bytes().to_vec());
    let header = req.headers().get(CSRF_HEADER).map(|h| h.as_bytes().to_vec());

    match (cookie, header) {
        (Some(c), Some(h)) if !c.is_empty() && bool::from(c.ct_eq(&h)) => next.run(req).await,
        _ => AppError::CsrfInvalid.into_response(),
    }
}
