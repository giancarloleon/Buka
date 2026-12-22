use std::{net::SocketAddr, sync::Arc};

use api::{
    app, config::Config, db, healthcheck, mail::Mailer, modules::billing, modules::notifications,
    state::AppState, telemetry,
};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // `api healthcheck`: sonda del contenedor (ver `healthcheck.rs`). No lee la configuración
    // completa ni abre conexiones a la base de datos: solo pregunta a la API que ya corre.
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        let addr = healthcheck::local_addr(std::env::var("APP_PORT").ok().as_deref())?;
        return healthcheck::probe(addr).await.map_err(|e| format!("healthcheck: {e}").into());
    }
    // `api billing …`: el operador consulta o cambia el plan de una empresa (ver `billing/cli.rs`).
    if std::env::args().nth(1).as_deref() == Some("billing") {
        if let Err(e) = run_billing().await {
            // Mensaje legible para el operador (sin el formato `Debug` de `main`).
            eprintln!("error: {e}");
            std::process::exit(1);
        }
        return Ok(());
    }

    // `.env` es opcional: en producción las variables vienen del entorno.
    // Pero si existe y no se puede leer, hay que avisar: si no, se usarían los
    // valores por defecto sin que nadie lo note.
    let dotenv = dotenvy::dotenv();

    let config = Config::from_env()?;
    telemetry::init(config.log_format);
    match dotenv {
        Err(e) if !e.not_found() => tracing::warn!(error = %e, "no se pudo leer el archivo .env"),
        _ => {}
    }
    tracing::info!(?config, "configuración cargada");

    let pool = db::connect(&config).await.map_err(|e| {
        format!(
            "no se pudo conectar a PostgreSQL ({e}); ¿está en marcha `docker compose up -d db`?"
        )
    })?;
    db::MIGRATOR.run(&pool).await.map_err(|e| format!("fallo al aplicar migraciones: {e}"))?;
    tracing::info!("migraciones aplicadas");

    let mailer = Mailer::smtp(&config.smtp)?;
    let state = AppState { db: pool, config: Arc::new(config), mailer };
    // Recordatorios y cola de correos de las reservas. Si el proceso se detiene a
    // mitad de un envío, la cola lo reintenta al volver: no hace falta esperarlo.
    tokio::spawn(notifications::worker::run(state.clone()));
    let addr = state.config.bind_addr;
    let router = app::build(state);

    let listener = TcpListener::bind(addr).await?;
    tracing::info!(%addr, "API escuchando");

    // `ConnectInfo` da la IP del cliente al rate limiting.
    axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    tracing::info!("apagado ordenado completado");
    Ok(())
}

async fn run_billing() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let args: Vec<String> = std::env::args().skip(2).collect();
    let command = billing::cli::parse(&args)?;
    let _ = dotenvy::dotenv();
    let config = Config::from_env()?;
    let pool = db::connect(&config)
        .await
        .map_err(|e| format!("no se pudo conectar a PostgreSQL ({e})"))?;
    let output = billing::cli::run(&pool, command, chrono::Utc::now()).await?;
    print!("{output}");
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
