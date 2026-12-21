use std::sync::Arc;

use api::{app, config::Config, db, state::AppState, telemetry};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // `.env` es opcional: en producción las variables vienen del entorno.
    let _ = dotenvy::dotenv();

    let config = Config::from_env()?;
    telemetry::init(config.log_format);
    tracing::info!(?config, "configuración cargada");

    let pool = db::connect(&config).await.map_err(|e| {
        format!(
            "no se pudo conectar a PostgreSQL ({e}); ¿está en marcha `docker compose up -d db`?"
        )
    })?;
    db::MIGRATOR.run(&pool).await.map_err(|e| format!("fallo al aplicar migraciones: {e}"))?;
    tracing::info!("migraciones aplicadas");

    let state = AppState { db: pool, config: Arc::new(config) };
    let addr = state.config.bind_addr;
    let router = app::build(state);

    let listener = TcpListener::bind(addr).await?;
    tracing::info!(%addr, "API escuchando");

    axum::serve(listener, router).with_graceful_shutdown(shutdown_signal()).await?;
    tracing::info!("apagado ordenado completado");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        if let Err(e) = tokio::signal::ctrl_c().await {
            tracing::error!(error = %e, "no se pudo instalar el manejador de Ctrl+C");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(e) => tracing::error!(error = %e, "no se pudo instalar el manejador de SIGTERM"),
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
    tracing::info!("señal de apagado recibida");
}
