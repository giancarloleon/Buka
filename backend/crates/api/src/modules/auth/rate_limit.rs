//! Límite de peticiones por IP para los endpoints sensibles a fuerza bruta
//! (login, registro, recuperación de contraseña).

use std::net::{IpAddr, SocketAddr};

use axum::{Router, extract::ConnectInfo, http::Request, response::IntoResponse};
use tower_governor::{
    GovernorError, GovernorLayer, governor::GovernorConfigBuilder, key_extractor::KeyExtractor,
};

use crate::{error::AppError, state::AppState};

/// Ráfaga de 10 peticiones; se recupera una cada 6 s (≈10 por minuto y por IP).
const BURST: u32 = 10;
const REPLENISH_SECS: u64 = 6;

/// Obtiene la IP del cliente. Solo lee `X-Forwarded-For` si se configura
/// `TRUST_PROXY_HEADERS=true`; si no, cualquiera podría falsificarla.
#[derive(Clone, Copy, Debug)]
pub struct ClientIp {
    pub trust_proxy_headers: bool,
}

impl KeyExtractor for ClientIp {
    type Key = IpAddr;

    fn extract<T>(&self, req: &Request<T>) -> Result<Self::Key, GovernorError> {
        if self.trust_proxy_headers {
            // Se toma la última IP de la lista: la que añadió nuestro proxy.
            // Las anteriores las puede enviar el propio cliente (falsificables).
            let forwarded = req
                .headers()
                .get("x-forwarded-for")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.rsplit(',').next())
                .and_then(|ip| ip.trim().parse().ok());
            if let Some(ip) = forwarded {
                return Ok(ip);
            }
        }
        req.extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ci| ci.0.ip())
            .ok_or(GovernorError::UnableToExtractKey)
    }
}

/// Aplica el límite a todas las rutas de `router`. Cada llamada crea su propio
/// contador, independiente del de otros routers.
pub fn apply(router: Router<AppState>, trust_proxy_headers: bool) -> Router<AppState> {
    #[allow(clippy::expect_used)] // Valores constantes y > 0: no puede fallar.
    let config = GovernorConfigBuilder::default()
        .per_second(REPLENISH_SECS)
        .burst_size(BURST)
        .key_extractor(ClientIp { trust_proxy_headers })
        .finish()
        .expect("configuración de rate limiting válida");

    router.layer(GovernorLayer::new(config).error_handler(|err| match err {
        GovernorError::TooManyRequests { wait_time, .. } => {
            AppError::TooManyRequests { retry_after_secs: wait_time }.into_response()
        }
        other => {
            tracing::error!(error = %other, "rate limiting: no se pudo identificar al cliente");
            AppError::Internal(other.to_string().into()).into_response()
        }
    }))
}
