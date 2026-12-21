//! Inicialización de `tracing` (logs estructurados).
//!
//! El nivel se controla con `RUST_LOG` (p. ej. `api=debug,tower_http=info`).
//! En producción se emite JSON para que lo consuma el agregador de logs.

use tracing_subscriber::{EnvFilter, layer::SubscriberExt, util::SubscriberInitExt};

use crate::config::LogFormat;

pub fn init(format: LogFormat) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("api=info,tower_http=info,sqlx=warn"));

    let registry = tracing_subscriber::registry().with(filter);

    match format {
        LogFormat::Json => {
            registry.with(tracing_subscriber::fmt::layer().json().with_current_span(true)).init()
        }
        LogFormat::Pretty => registry.with(tracing_subscriber::fmt::layer()).init(),
    }
}
