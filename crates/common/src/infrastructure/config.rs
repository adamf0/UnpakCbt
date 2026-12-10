use crate::presentation::auth::JwtConfig;
use chrono_tz::Tz;
use sqlx::mysql::MySqlConnectOptions;
use std::env;
use std::path::PathBuf;
use std::str::FromStr;

/// Unified application configuration preserving 100% compatibility with C# `UnpakCbt`
/// environment variables (`ConnectionStrings__Database`, `Issuer`, `Audience`, `Sub`,
/// `Key_Signed`, `Mode`, `UrlReact`, `EnableTrial`, `IdBankSoalTrial`, `Redis__ConnectionString`).
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub mode: String,
    pub database_connection: String,
    pub redis_url: String,
    pub jwt: JwtConfig,
    pub url_react: String,
    pub enable_trial: bool,
    pub id_bank_soal_trial: i32,
    pub enable_ujian_mutation: bool,
    pub account_hash_passwords: bool,
    pub uploads_root: PathBuf,
    pub timezone: Tz,
    pub db_max_connections: u32,
    pub db_min_connections: u32,
    pub db_acquire_timeout_secs: u64,
}

impl AppConfig {
    pub fn from_env() -> Self {
        let host = env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let port = env::var("PORT")
            .or_else(|_| env::var("ASPNETCORE_HTTP_PORTS"))
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(8080);

        let mode = env::var("Mode")
            .or_else(|_| env::var("MODE"))
            .unwrap_or_else(|_| "dev".to_string());

        let database_connection = env::var("ConnectionStrings__Database")
            .or_else(|_| env::var("DATABASE_URL"))
            .unwrap_or_else(|_| {
                "server=localhost;port=3306;user=root;password=;database=unpak_cbt_server;"
                    .to_string()
            });

        let raw_redis = env::var("Redis__ConnectionString")
            .or_else(|_| env::var("REDIS_URL"))
            .unwrap_or_else(|_| "localhost:6379".to_string());
        let redis_url = normalize_redis_url(&raw_redis);

        let jwt = JwtConfig {
            issuer: env::var("Issuer")
                .or_else(|_| env::var("Jwt__Issuer"))
                .unwrap_or_else(|_| "localhost".to_string()),
            audience: env::var("Audience")
                .or_else(|_| env::var("Jwt__Audience"))
                .unwrap_or_else(|_| "localhost".to_string()),
            sub: env::var("Sub")
                .or_else(|_| env::var("Jwt__Sub"))
                .unwrap_or_else(|_| "localhost".to_string()),
            secret: env::var("Key_Signed")
                .or_else(|_| env::var("Jwt__Secret"))
                .unwrap_or_else(|_| "UnpakCBTSecureKey1234567890!@$%#*&^".to_string()),
        };

        let url_react = env::var("UrlReact")
            .unwrap_or_else(|_| "https://host.docker.internal:5175".to_string());

        let enable_trial = env::var("EnableTrial")
            .ok()
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);

        let id_bank_soal_trial = env::var("IdBankSoalTrial")
            .ok()
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(0);

        let enable_ujian_mutation = env::var("ENABLE_UJIAN_MUTATION")
            .ok()
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);

        let account_hash_passwords = env::var("ACCOUNT_HASH_PASSWORDS")
            .ok()
            .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
            .unwrap_or(false);

        let uploads_root = env::var("UPLOADS_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("wwwroot/uploads"));

        let timezone = env::var("APP_TIMEZONE")
            .or_else(|_| env::var("TZ"))
            .ok()
            .and_then(|tz| tz.parse::<Tz>().ok())
            .unwrap_or(chrono_tz::Asia::Jakarta);

        let db_max_connections = env::var("DB_MAX_CONNECTIONS")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(50);

        let db_min_connections = env::var("DB_MIN_CONNECTIONS")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .map(|n| n.min(db_max_connections))
            .unwrap_or(5_u32.min(db_max_connections));

        let db_acquire_timeout_secs = env::var("DB_ACQUIRE_TIMEOUT_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .unwrap_or(15);

        Self {
            host,
            port,
            mode,
            database_connection,
            redis_url,
            jwt,
            url_react,
            enable_trial,
            id_bank_soal_trial,
            enable_ujian_mutation,
            account_hash_passwords,
            uploads_root,
            timezone,
            db_max_connections,
            db_min_connections,
            db_acquire_timeout_secs,
        }
    }

    pub fn is_prod(&self) -> bool {
        self.mode.eq_ignore_ascii_case("prod")
    }
}

pub fn normalize_redis_url(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.starts_with("redis://") || trimmed.starts_with("rediss://") {
        trimmed.to_string()
    } else {
        format!("redis://{trimmed}")
    }
}

/// Parses BOTH standard `mysql://user:pass@host:port/db` URLs AND legacy .NET ADO.NET
/// MySQL connection strings (`server=...;port=3306;user=...;password=...;database=...;`).
pub fn parse_mysql_connect_options(raw: &str) -> Result<MySqlConnectOptions, String> {
    let trimmed = raw.trim();
    if trimmed.starts_with("mysql://") {
        return MySqlConnectOptions::from_str(trimmed)
            .map_err(|e| format!("Invalid mysql:// URL: {e}"));
    }

    let mut host = "localhost".to_string();
    let mut port: u16 = 3306;
    let mut user = "root".to_string();
    let mut password = String::new();
    let mut database = String::new();

    for part in trimmed.split(';') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "server" | "host" | "data source" => host = val.to_string(),
            "port" => {
                port = val
                    .parse::<u16>()
                    .map_err(|_| format!("Invalid MySQL port: {val}"))?;
            }
            "user" | "uid" | "user id" | "username" => user = val.to_string(),
            "password" | "pwd" => password = val.to_string(),
            "database" | "initial catalog" => database = val.to_string(),
            _ => {}
        }
    }

    let mut opts = MySqlConnectOptions::new()
        .host(&host)
        .port(port)
        .username(&user);
    if !password.is_empty() {
        opts = opts.password(&password);
    }
    if !database.is_empty() {
        opts = opts.database(&database);
    }
    Ok(opts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ado_net_mysql_connection_string() {
        let raw = "server=remote-db;port=3306;user=seb;password=s3bunp4k;database=unpak_seb;Connection Timeout=180;DefaultCommandTimeout=180;";
        let opts = parse_mysql_connect_options(raw);
        assert!(opts.is_ok());
        if let Ok(o) = opts {
            assert_eq!(o.get_host(), "remote-db");
            assert_eq!(o.get_port(), 3306);
            assert_eq!(o.get_username(), "seb");
            assert_eq!(o.get_database(), Some("unpak_seb"));
        }
    }

    #[test]
    fn parses_mysql_url() {
        let raw = "mysql://root:@localhost:3306/unpak_cbt_test";
        let opts = parse_mysql_connect_options(raw);
        assert!(opts.is_ok());
    }

    #[test]
    fn normalizes_redis_url() {
        assert_eq!(normalize_redis_url("counter:6379"), "redis://counter:6379");
        assert_eq!(
            normalize_redis_url("redis://127.0.0.1:6379"),
            "redis://127.0.0.1:6379"
        );
    }
}
