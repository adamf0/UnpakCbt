use redis::AsyncCommands;
use redis::aio::{ConnectionManager, ConnectionManagerConfig};
use std::time::Duration;

/// Shared Redis counter repository backing `counter_<jadwal_ujian_uuid>` keys
/// used by both `JadwalUjian` and `Ujian` modules.
/// Gracefully degrades if Redis is unavailable (logs warning instead of crashing requests).
#[derive(Clone)]
pub struct RedisCounterStore {
    manager: Option<ConnectionManager>,
}

impl RedisCounterStore {
    pub async fn connect(redis_url: &str) -> Self {
        let cfg = ConnectionManagerConfig::new()
            .set_connection_timeout(Duration::from_secs(3))
            .set_response_timeout(Duration::from_secs(3))
            .set_number_of_retries(2);

        match redis::Client::open(redis_url) {
            Ok(client) => match tokio::time::timeout(
                Duration::from_secs(5),
                ConnectionManager::new_with_config(client, cfg),
            )
            .await
            {
                Ok(Ok(manager)) => {
                    tracing::info!(url = redis_url, "Connected to Redis counter store");
                    Self {
                        manager: Some(manager),
                    }
                }
                Ok(Err(err)) => {
                    tracing::warn!(
                        url = redis_url,
                        error = %err,
                        "Redis unavailable at startup; counter operations will degrade gracefully"
                    );
                    Self { manager: None }
                }
                Err(_) => {
                    tracing::warn!(
                        url = redis_url,
                        "Timed out connecting to Redis at startup (5s); counter operations will degrade gracefully"
                    );
                    Self { manager: None }
                }
            },
            Err(err) => {
                tracing::warn!(
                    url = redis_url,
                    error = %err,
                    "Invalid Redis URL; counter operations disabled"
                );
                Self { manager: None }
            }
        }
    }

    pub fn disabled() -> Self {
        Self { manager: None }
    }

    pub async fn key_exists(&self, key: &str) -> bool {
        let Some(mut conn) = self.manager.clone() else {
            return false;
        };
        match conn.exists::<_, bool>(key).await {
            Ok(exists) => exists,
            Err(err) => {
                tracing::warn!(key, error = %err, "Redis EXISTS failed");
                false
            }
        }
    }

    pub async fn get_counter(&self, key: &str) -> i64 {
        let Some(mut conn) = self.manager.clone() else {
            return 0;
        };
        match conn.get::<_, Option<i64>>(key).await {
            Ok(val) => val.unwrap_or(0),
            Err(err) => {
                tracing::warn!(key, error = %err, "Redis GET failed");
                0
            }
        }
    }

    pub async fn increment_counter(&self, key: &str, ttl: Option<Duration>) -> i64 {
        let Some(mut conn) = self.manager.clone() else {
            return 0;
        };
        match conn.incr::<_, _, i64>(key, 1).await {
            Ok(new_val) => {
                if let Some(d) = ttl
                    && let Ok(secs) = i64::try_from(d.as_secs())
                    && secs > 0
                    && let Err(err) = conn.expire::<_, ()>(key, secs).await
                {
                    tracing::warn!(key, error = %err, "Redis EXPIRE failed");
                }
                new_val
            }
            Err(err) => {
                tracing::warn!(key, error = %err, "Redis INCR failed");
                0
            }
        }
    }

    pub async fn decrement_counter(&self, key: &str, ttl: Option<Duration>) -> i64 {
        let Some(mut conn) = self.manager.clone() else {
            return 0;
        };
        match conn.decr::<_, _, i64>(key, 1).await {
            Ok(new_val) => {
                if let Some(d) = ttl
                    && let Ok(secs) = i64::try_from(d.as_secs())
                    && secs > 0
                    && let Err(err) = conn.expire::<_, ()>(key, secs).await
                {
                    tracing::warn!(key, error = %err, "Redis EXPIRE failed");
                }
                new_val
            }
            Err(err) => {
                tracing::warn!(key, error = %err, "Redis DECR failed");
                0
            }
        }
    }

    pub async fn reset_counter(&self, key: &str, value: i64, ttl: Option<Duration>) {
        let Some(mut conn) = self.manager.clone() else {
            return;
        };
        if let Err(err) = conn.set::<_, _, ()>(key, value).await {
            tracing::warn!(key, error = %err, "Redis SET failed");
            return;
        }
        if let Some(d) = ttl
            && let Ok(secs) = i64::try_from(d.as_secs())
            && secs > 0
            && let Err(err) = conn.expire::<_, ()>(key, secs).await
        {
            tracing::warn!(key, error = %err, "Redis EXPIRE failed");
        }
    }

    pub async fn delete_key(&self, key: &str) {
        let Some(mut conn) = self.manager.clone() else {
            return;
        };
        if let Err(err) = conn.del::<_, ()>(key).await {
            tracing::warn!(key, error = %err, "Redis DEL failed");
        }
    }
}
