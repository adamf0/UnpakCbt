use crate::infrastructure::config::parse_mysql_connect_options;
use sqlx::mysql::MySqlPoolOptions;
use sqlx::{Connection, MySqlConnection, MySqlPool};
use std::time::Duration;

pub async fn create_mysql_pool(connection_string: &str) -> Result<MySqlPool, String> {
    create_mysql_pool_with_limits(connection_string, 50, 5, 15).await
}

pub async fn create_mysql_pool_with_limits(
    connection_string: &str,
    max_connections: u32,
    min_connections: u32,
    acquire_timeout_secs: u64,
) -> Result<MySqlPool, String> {
    let opts = parse_mysql_connect_options(connection_string)?;

    // Fail fast with the exact underlying OS/MySQL error instead of waiting for PoolTimedOut.
    let host = opts.get_host().to_string();
    let port = opts.get_port();
    let database = opts.get_database().unwrap_or("<none>").to_string();

    let probe = tokio::time::timeout(Duration::from_secs(5), MySqlConnection::connect_with(&opts))
        .await
        .map_err(|_| {
            format!("Timed out connecting to MySQL/MariaDB at {host}:{port} (database: {database})")
        })?
        .map_err(|e| {
            format!(
                "Failed to connect to MySQL/MariaDB at {host}:{port} (database: {database}): {e}"
            )
        })?;
    let _ = tokio::time::timeout(Duration::from_secs(3), probe.close()).await;

    let pool_timeout = Duration::from_secs(acquire_timeout_secs.saturating_add(5));
    tokio::time::timeout(
        pool_timeout,
        MySqlPoolOptions::new()
            .max_connections(max_connections)
            .min_connections(min_connections)
            .acquire_timeout(Duration::from_secs(acquire_timeout_secs))
            .idle_timeout(Duration::from_secs(300))
            .test_before_acquire(false)
            .connect_with(opts),
    )
    .await
    .map_err(|_| {
        format!(
            "Timed out initializing MySQL/MariaDB pool ({host}:{port}) after {}s",
            pool_timeout.as_secs()
        )
    })?
    .map_err(|e| format!("Failed to create MySQL/MariaDB pool ({host}:{port}): {e}"))
}
