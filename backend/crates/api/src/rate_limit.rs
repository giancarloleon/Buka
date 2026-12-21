//! Límite de peticiones por IP. Cada grupo de rutas tiene su propio contador y cuota.

use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};

use axum::{Router, extract::ConnectInfo, http::Request, response::IntoResponse};
use tower_governor::{
    GovernorError, GovernorLayer, governor::GovernorConfigBuilder, key_extractor::KeyExtractor,
};

use crate::{error::AppError, state::AppState};

/// Cuota por IP: `burst` peticiones seguidas; se recupera una cada `replenish`.
#[derive(Clone, Copy, Debug)]
pub struct Quota {
    pub burst: u32,
    pub replenish: Duration,
}

/// Login, registro y recuperación de contraseña (fuerza bruta): 10 seguidas, ≈10/min.
pub const AUTH: Quota = Quota { burst: 10, replenish: Duration::from_secs(6) };
/// Crear, cancelar o reprogramar reservas desde la página pública: 5 seguidas, ≈5/min.
pub const PUBLIC_WRITE: Quota = Quota { burst: 5, replenish: Duration::from_secs(12) };
/// Consultar la página pública y sus horas libres (navegar por días): 60 seguidas, ≈2/s.
pub const PUBLIC_READ: Quota = Quota { burst: 60, replenish: Duration::from_millis(500) };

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

/// Aplica la cuota a todas las rutas de `router`. Cada llamada crea su propio
/// contador, independiente del de otros routers.
pub fn apply(
    router: Router<AppState>,
    trust_proxy_headers: bool,
    quota: Quota,
) -> Router<AppState> {
    #[allow(clippy::expect_used)] // Cuotas constantes y > 0: no puede fallar.
    let config = GovernorConfigBuilder::default()
        .period(quota.replenish)
        .burst_size(quota.burst)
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
