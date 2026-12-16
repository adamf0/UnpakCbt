use std::net::SocketAddr;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;
use unpak_cbt_api::build_app;
use unpak_cbt_common::infrastructure::{
    AppConfig, RedisCounterStore, create_mysql_pool_with_limits,
};
use unpak_cbt_common::presentation::SignalRHub;
use unpak_cbt_ujian::spawn_update_status_ujian_worker;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dotenv_err = dotenvy::dotenv().err();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,unpak_cbt=debug,sqlx=warn")),
        )
        .init();

    if let Some(err) = dotenv_err
        && !err.not_found()
    {
        tracing::warn!(error = %err, "Failed to parse .env file");
    }

    let config = AppConfig::from_env();
    tracing::info!(
        host = %config.host,
        port = config.port,
        mode = %config.mode,
        timezone = %config.timezone,
        enable_trial = config.enable_trial,
        enable_ujian_mutation = config.enable_ujian_mutation,
        db_max_connections = config.db_max_connections,
        db_min_connections = config.db_min_connections,
        db_acquire_timeout_secs = config.db_acquire_timeout_secs,
        "Starting UnpakCbt Rust API"
    );

    if let Err(err) = tokio::fs::create_dir_all(&config.uploads_root).await {
        tracing::warn!(
            path = ?config.uploads_root,
            error = %err,
            "Could not pre-create uploads directory"
        );
    }

    let pool = create_mysql_pool_with_limits(
        &config.database_connection,
        config.db_max_connections,
        config.db_min_connections,
        config.db_acquire_timeout_secs,
    )
    .await
    .map_err(std::io::Error::other)?;
    tracing::info!("Connected to MySQL/MariaDB pool");

    let counter_store = RedisCounterStore::connect(&config.redis_url).await;
    let signalr_hub = SignalRHub::new();

    // Start resilient 5-second background worker (never crashes host on transient error).
    let _worker =
        spawn_update_status_ujian_worker(pool.clone(), signalr_hub.clone(), config.timezone);

    let app = build_app(&config, pool, counter_store, signalr_hub);

    let addr: SocketAddr = format!("{}:{}", config.host, config.port).parse()?;
    let listener = TcpListener::bind(addr).await?;
    tracing::info!(%addr, "UnpakCbt listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut signal) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            signal.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("Shutdown signal received, draining connections");
}
