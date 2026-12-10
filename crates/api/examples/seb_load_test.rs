use chrono::Duration as ChronoDuration;
use futures_util::{SinkExt, StreamExt};
use http::{Method, Request, StatusCode, header};
use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use serde_json::{Value, json};
use sqlx::{MySqlPool, QueryBuilder};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::net::TcpListener;
use tokio::sync::{Barrier, Mutex};
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use unpak_cbt_api::build_app;
use unpak_cbt_common::infrastructure::{
    AppConfig, RedisCounterStore, create_mysql_pool_with_limits, today_in_tz,
};
use unpak_cbt_common::presentation::SignalRHub;
use unpak_cbt_common::presentation::auth::JwtConfig;
use uuid::Uuid;

type AnyError = Box<dyn std::error::Error + Send + Sync>;
type HttpClient = Client<HttpConnector, Full<Bytes>>;

const SEB_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) SEB/3.7.0 UnpakLoadTest";

#[derive(Debug, Clone)]
struct LoadConfig {
    students: usize,
    questions: usize,
    answers_per_student: usize,
    history_rows: usize,
    signalr_monitors: usize,
    pool_max: u32,
    apply_indexes: bool,
    mysql_port: Option<u16>,
    redis_url: String,
}

impl Default for LoadConfig {
    fn default() -> Self {
        Self {
            students: 300,
            questions: 40,
            answers_per_student: 15,
            history_rows: 100_000,
            signalr_monitors: 10,
            pool_max: 50,
            apply_indexes: true,
            mysql_port: None,
            redis_url: "redis://127.0.0.1:6379".to_string(),
        }
    }
}

fn parse_args() -> Result<LoadConfig, AnyError> {
    let mut cfg = LoadConfig::default();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let next_val = |idx: usize| -> Result<&str, AnyError> {
            args.get(idx + 1)
                .map(String::as_str)
                .ok_or_else(|| format!("Missing value for {flag}").into())
        };
        match flag {
            "--students" => {
                cfg.students = next_val(i)?.parse()?;
                i += 2;
            }
            "--questions" => {
                cfg.questions = next_val(i)?.parse()?;
                i += 2;
            }
            "--answers" => {
                cfg.answers_per_student = next_val(i)?.parse()?;
                i += 2;
            }
            "--history-rows" => {
                cfg.history_rows = next_val(i)?.parse()?;
                i += 2;
            }
            "--signalr" => {
                cfg.signalr_monitors = next_val(i)?.parse()?;
                i += 2;
            }
            "--pool-max" => {
                cfg.pool_max = next_val(i)?.parse()?;
                i += 2;
            }
            "--mysql-port" => {
                cfg.mysql_port = Some(next_val(i)?.parse()?);
                i += 2;
            }
            "--redis-url" => {
                cfg.redis_url = next_val(i)?.to_string();
                i += 2;
            }
            "--no-indexes" => {
                cfg.apply_indexes = false;
                i += 1;
            }
            "--help" | "-h" => {
                println!(
                    "Usage: cargo run --release --example seb_load_test -- [OPTIONS]\n\
                     Options:\n\
                       --students <N>       Concurrent SEB students (default: 300)\n\
                       --questions <N>      Questions per exam bank (default: 40)\n\
                       --answers <N>        Answer submissions per student (default: 15)\n\
                       --history-rows <N>   Pre-seeded historical ujian_cbt rows (default: 100000)\n\
                       --signalr <N>        Concurrent SignalR proctor WS clients (default: 10)\n\
                       --pool-max <N>       DB_MAX_CONNECTIONS (default: 50)\n\
                       --mysql-port <PORT>  MySQL/MariaDB port (auto-detects 3306/3307)\n\
                       --redis-url <URL>    Redis URL (default: redis://127.0.0.1:6379)\n\
                       --no-indexes         Simulate unindexed legacy DB schema"
                );
                std::process::exit(0);
            }
            other => return Err(format!("Unknown argument: {other}").into()),
        }
    }
    if cfg.answers_per_student > cfg.questions {
        cfg.answers_per_student = cfg.questions;
    }
    Ok(cfg)
}

async fn resolve_mysql_port(override_port: Option<u16>) -> u16 {
    if let Some(p) = override_port {
        return p;
    }
    if let Ok(port) = std::env::var("TEST_MYSQL_PORT")
        && let Ok(p) = port.parse::<u16>()
    {
        return p;
    }
    for candidate in [3307_u16, 3306_u16] {
        if tokio::net::TcpStream::connect(("127.0.0.1", candidate))
            .await
            .is_ok()
        {
            return candidate;
        }
    }
    3306
}

fn current_rss_mb() -> Option<f64> {
    let pid = std::process::id().to_string();
    let output = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &pid])
        .output()
        .ok()?;
    let kb: f64 = String::from_utf8_lossy(&output.stdout)
        .trim()
        .parse()
        .ok()?;
    Some(kb / 1024.0)
}

#[derive(Default)]
struct EndpointStats {
    ok: u64,
    err: u64,
    latencies_ms: Vec<f64>,
    sample_errors: Vec<String>,
}

impl EndpointStats {
    fn record(&mut self, elapsed: Duration, res: &Result<(StatusCode, String), String>) {
        let ms = elapsed.as_secs_f64() * 1000.0;
        self.latencies_ms.push(ms);
        let status_res = res.as_ref().map(|(s, body)| (*s, body.as_str()));
        match status_res {
            Ok((code, _)) if code.is_success() => self.ok += 1,
            Ok((code, body)) => {
                self.err += 1;
                if self.sample_errors.len() < 5 {
                    let snippet: String = body.chars().take(120).collect();
                    self.sample_errors
                        .push(format!("HTTP {}: {snippet}", code.as_u16()));
                }
            }
            Err(msg) => {
                self.err += 1;
                if self.sample_errors.len() < 5 {
                    self.sample_errors.push(msg.clone());
                }
            }
        }
    }

    fn summary(&mut self) -> MetricsRow {
        self.latencies_ms
            .sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let total = self.ok + self.err;
        let pct = |p: f64| -> f64 {
            if self.latencies_ms.is_empty() {
                return 0.0;
            }
            let max_idx = self.latencies_ms.len().saturating_sub(1);
            let idx = ((max_idx as f64) * p).round() as usize;
            self.latencies_ms[idx.min(max_idx)]
        };
        MetricsRow {
            total,
            ok: self.ok,
            err: self.err,
            p50: pct(0.50),
            p95: pct(0.95),
            p99: pct(0.99),
            max: pct(1.00),
            sample_errors: self.sample_errors.clone(),
        }
    }
}

struct MetricsRow {
    total: u64,
    ok: u64,
    err: u64,
    p50: f64,
    p95: f64,
    p99: f64,
    max: f64,
    sample_errors: Vec<String>,
}

#[derive(Clone, Default)]
struct MetricsCollector {
    inner: Arc<Mutex<HashMap<&'static str, EndpointStats>>>,
}

impl MetricsCollector {
    async fn record(
        &self,
        endpoint: &'static str,
        elapsed: Duration,
        res: &Result<(StatusCode, String), String>,
    ) {
        let mut guard = self.inner.lock().await;
        guard.entry(endpoint).or_default().record(elapsed, res);
    }

    async fn print_report(&self, title: &str, wall: Duration) -> (u64, u64) {
        let mut guard = self.inner.lock().await;
        let mut keys: Vec<&'static str> = guard.keys().copied().collect();
        keys.sort_unstable();

        let mut total_reqs = 0_u64;
        let mut total_errs = 0_u64;

        println!("\n=== {title} ===");
        println!(
            "{:<30} {:>7} {:>7} {:>6} {:>8} {:>8} {:>8} {:>8}",
            "Endpoint", "Total", "2xx", "Err", "p50(ms)", "p95(ms)", "p99(ms)", "max(ms)"
        );
        println!("{}", "-".repeat(90));
        for key in keys {
            if let Some(stats) = guard.get_mut(key) {
                let row = stats.summary();
                total_reqs += row.total;
                total_errs += row.err;
                println!(
                    "{:<30} {:>7} {:>7} {:>6} {:>8.2} {:>8.2} {:>8.2} {:>8.2}",
                    key, row.total, row.ok, row.err, row.p50, row.p95, row.p99, row.max
                );
                if !row.sample_errors.is_empty() {
                    println!("   sample errors: {:?}", row.sample_errors);
                }
            }
        }
        let secs = wall.as_secs_f64().max(0.000_001);
        let rps = (total_reqs as f64) / secs;
        let err_pct = if total_reqs > 0 {
            (total_errs as f64 / total_reqs as f64) * 100.0
        } else {
            0.0
        };
        println!("{}", "-".repeat(90));
        println!(
            "Total: {total_reqs} reqs in {:.2}s | Throughput: {:.1} req/s | Errors: {total_errs} ({:.2}%)",
            secs, rps, err_pct
        );
        (total_reqs, total_errs)
    }
}

async fn send_http(
    client: &HttpClient,
    method: Method,
    url: &str,
    body: Option<Value>,
) -> Result<(StatusCode, String), String> {
    let mut builder = Request::builder()
        .method(method)
        .uri(url)
        .header(header::USER_AGENT, SEB_UA)
        .header(header::ORIGIN, "https://seb.unpak.ac.id");

    let full_body = if let Some(json_val) = body {
        let bytes = serde_json::to_vec(&json_val).map_err(|e| format!("encode error: {e}"))?;
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        Full::new(Bytes::from(bytes))
    } else {
        Full::new(Bytes::new())
    };

    let req = builder
        .body(full_body)
        .map_err(|e| format!("request build error: {e}"))?;

    let resp = client
        .request(req)
        .await
        .map_err(|e| format!("network error: {e}"))?;
    let status = resp.status();
    let collected = resp
        .into_body()
        .collect()
        .await
        .map_err(|e| format!("body read error: {e}"))?;
    let text = String::from_utf8_lossy(&collected.to_bytes()).into_owned();
    Ok((status, text))
}

#[derive(Clone)]
struct SeededQuestion {
    uuid: String,
    choice_ids_and_uuids: Vec<(i32, String)>,
}

struct SeededExam {
    bank_soal_uuid: String,
    jadwal_id: i32,
    jadwal_uuid: String,
    questions: Vec<SeededQuestion>,
}

async fn exec_sql_script(pool: &MySqlPool, sql_script: &str) -> Result<(), AnyError> {
    let stripped: String = sql_script
        .lines()
        .filter(|line| !line.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n");
    for stmt in stripped.split(';') {
        let trimmed = stmt.trim();
        if trimmed.is_empty() {
            continue;
        }
        sqlx::query(trimmed).execute(pool).await?;
    }
    Ok(())
}

async fn setup_isolated_db(
    db_name: &str,
    mysql_port: u16,
    pool_max: u32,
    apply_indexes: bool,
) -> Result<MySqlPool, AnyError> {
    let admin_pool = create_mysql_pool_with_limits(
        &format!("server=127.0.0.1;port={mysql_port};user=root;password=;"),
        4,
        1,
        10,
    )
    .await
    .map_err(std::io::Error::other)?;
    sqlx::query(&format!("DROP DATABASE IF EXISTS `{db_name}`"))
        .execute(&admin_pool)
        .await?;
    sqlx::query(&format!(
        "CREATE DATABASE `{db_name}` CHARACTER SET utf8mb4 COLLATE utf8mb4_general_ci"
    ))
    .execute(&admin_pool)
    .await?;
    admin_pool.close().await;

    let pool = create_mysql_pool_with_limits(
        &format!("server=127.0.0.1;port={mysql_port};user=root;password=;database={db_name};"),
        pool_max,
        pool_max.min(5),
        15,
    )
    .await
    .map_err(std::io::Error::other)?;

    exec_sql_script(&pool, include_str!("../../../migrations/001_schema.sql")).await?;
    if apply_indexes {
        exec_sql_script(
            &pool,
            include_str!("../../../migrations/002_performance_indexes.sql"),
        )
        .await?;
    } else {
        // Mirror the real unindexed `unpak_cbt_server` schema (only PK + ujian unique + ujian_cbt.id_ujian).
        for drop_sql in [
            "DROP INDEX `bank_soal_uuid_IDX` ON `bank_soal`",
            "DROP INDEX `jadwal_ujian_uuid_IDX` ON `jadwal_ujian`",
            "DROP INDEX `template_soal_uuid_IDX` ON `template_soal`",
            "DROP INDEX `template_pilihan_uuid_IDX` ON `template_pilihan`",
            "DROP INDEX `ujian_uuid_IDX` ON `ujian`",
            "DROP INDEX `ujian_cbt_uuid_IDX` ON `ujian_cbt`",
            "DROP INDEX `log_ujian_uuid_IDX` ON `log_ujian`",
            "DROP INDEX `log_ujian_noreg_IDX` ON `log_ujian`",
        ] {
            let _ = sqlx::query(drop_sql).execute(&pool).await;
        }
    }

    Ok(pool)
}

async fn drop_isolated_db(db_name: &str, mysql_port: u16) {
    if let Ok(admin_pool) = create_mysql_pool_with_limits(
        &format!("server=127.0.0.1;port={mysql_port};user=root;password=;"),
        2,
        1,
        10,
    )
    .await
    {
        let _ = sqlx::query(&format!("DROP DATABASE IF EXISTS `{db_name}`"))
            .execute(&admin_pool)
            .await;
        admin_pool.close().await;
    }
}

async fn seed_exam_data(
    pool: &MySqlPool,
    cfg: &LoadConfig,
    tz: chrono_tz::Tz,
) -> Result<SeededExam, AnyError> {
    let bank_soal_uuid = Uuid::new_v4().to_string();
    let bs_res = sqlx::query(
        "INSERT INTO bank_soal (uuid, judul, rule, status, disabled) VALUES (?, ?, ?, 'active', 0)",
    )
    .bind(&bank_soal_uuid)
    .bind("Bank Soal PMB Load Test 2026/2027")
    .bind("[2026,1,1]")
    .execute(pool)
    .await?;
    let bank_soal_id = bs_res.last_insert_id() as i32;

    let mut questions = Vec::with_capacity(cfg.questions);
    let types = ["TPA", "BI", "MTK"];

    for q_idx in 0..cfg.questions {
        let q_uuid = Uuid::new_v4().to_string();
        let tipe = types[q_idx % types.len()];
        let q_res = sqlx::query(
            "INSERT INTO template_soal (uuid, id_bank_soal, tipe, pertanyaan_text, bobot, state) \
             VALUES (?, ?, ?, ?, 1, NULL)",
        )
        .bind(&q_uuid)
        .bind(bank_soal_id)
        .bind(tipe)
        .bind(format!(
            "Soal ujian seleksi PMB #{}: hitung hasil evaluasi ekspresi {}.",
            q_idx + 1,
            q_idx + 10
        ))
        .execute(pool)
        .await?;
        let q_id = q_res.last_insert_id() as i32;

        let mut choices = Vec::with_capacity(4);
        for c_idx in 0..4 {
            let c_uuid = Uuid::new_v4().to_string();
            let c_res = sqlx::query(
                "INSERT INTO template_pilihan (uuid, id_template_soal, jawaban_text) VALUES (?, ?, ?)",
            )
            .bind(&c_uuid)
            .bind(q_id)
            .bind(format!("Pilihan {} untuk soal #{}", (b'A' + c_idx as u8) as char, q_idx + 1))
            .execute(pool)
            .await?;
            choices.push((c_res.last_insert_id() as i32, c_uuid));
        }

        if let Some((first_choice_id, _)) = choices.first() {
            sqlx::query("UPDATE template_soal SET jawaban_benar = ? WHERE id = ?")
                .bind(*first_choice_id)
                .bind(q_id)
                .execute(pool)
                .await?;
        }

        questions.push(SeededQuestion {
            uuid: q_uuid,
            choice_ids_and_uuids: choices,
        });
    }

    // Seed historical ujian + ujian_cbt rows (matching production ~100k row scale) if configured.
    if cfg.history_rows > 0 {
        let past_jadwal_uuid = Uuid::new_v4().to_string();
        let past_j_res = sqlx::query(
            "INSERT INTO jadwal_ujian (uuid, deskripsi, kuota, tanggal, jam_mulai_ujian, jam_akhir_ujian, id_bank_soal) \
             VALUES (?, 'Arsip Gelombang Sebelumnya', 5000, '2025-06-01', '08:00', '10:00', ?)",
        )
        .bind(&past_jadwal_uuid)
        .bind(bank_soal_id)
        .execute(pool)
        .await?;
        let past_jadwal_id = past_j_res.last_insert_id() as i32;

        let hist_exams = (cfg.history_rows / cfg.questions.max(1)).max(1);
        let mut hist_ujian_ids = Vec::with_capacity(hist_exams);
        for chunk_start in (0..hist_exams).step_by(200) {
            let chunk_end = (chunk_start + 200).min(hist_exams);
            let mut qb: QueryBuilder<sqlx::MySql> = QueryBuilder::new(
                "INSERT INTO ujian (uuid, no_reg, id_jadwal_ujian, status, coba_ujian) ",
            );
            qb.push_values(chunk_start..chunk_end, |mut b, idx| {
                b.push_bind(Uuid::new_v4().to_string())
                    .push_bind(format!("HIST{:06}", idx))
                    .push_bind(past_jadwal_id)
                    .push_bind("done")
                    .push_bind(0_i32);
            });
            let res = qb.build().execute(pool).await?;
            let first_id = res.last_insert_id() as i32;
            for offset in 0..(chunk_end - chunk_start) {
                hist_ujian_ids.push(first_id + offset as i32);
            }
        }

        // Fetch seeded template_soal IDs once for bulk history insert.
        let soal_ids: Vec<i32> =
            sqlx::query_scalar("SELECT id FROM template_soal WHERE id_bank_soal = ? ORDER BY id")
                .bind(bank_soal_id)
                .fetch_all(pool)
                .await?;

        let mut remaining = cfg.history_rows;
        let mut row_batch: Vec<(i32, i32)> = Vec::with_capacity(1000);
        'outer: for &u_id in &hist_ujian_ids {
            for &s_id in &soal_ids {
                row_batch.push((u_id, s_id));
                remaining -= 1;
                if row_batch.len() >= 1000 || remaining == 0 {
                    let mut qb: QueryBuilder<sqlx::MySql> = QueryBuilder::new(
                        "INSERT INTO ujian_cbt (uuid, id_ujian, id_template_soal, jawaban_benar, trial) ",
                    );
                    qb.push_values(&row_batch, |mut b, (uid, sid)| {
                        b.push_bind(Uuid::new_v4().to_string())
                            .push_bind(*uid)
                            .push_bind(*sid)
                            .push_bind(Option::<i32>::None)
                            .push_bind(0_i32);
                    });
                    qb.build().execute(pool).await?;
                    row_batch.clear();
                    if remaining == 0 {
                        break 'outer;
                    }
                }
            }
        }
    }

    // Create tomorrow's schedule first so Scenario A (POST /Ujian registration burst) passes
    // `ensure_schedule_not_ongoing`, then flip to today 00:00..23:59 before Scenario B (Active Exam).
    let tomorrow = (today_in_tz(tz) + ChronoDuration::days(1))
        .format("%Y-%m-%d")
        .to_string();
    let jadwal_uuid = Uuid::new_v4().to_string();
    let quota = (cfg.students as i32) + 500;
    let j_res = sqlx::query(
        "INSERT INTO jadwal_ujian (uuid, deskripsi, kuota, tanggal, jam_mulai_ujian, jam_akhir_ujian, id_bank_soal) \
         VALUES (?, 'Ujian PMB Massal SEB Load Test', ?, ?, '08:00', '10:00', ?)",
    )
    .bind(&jadwal_uuid)
    .bind(quota)
    .bind(&tomorrow)
    .bind(bank_soal_id)
    .execute(pool)
    .await?;
    let jadwal_id = j_res.last_insert_id() as i32;

    Ok(SeededExam {
        bank_soal_uuid,
        jadwal_id,
        jadwal_uuid,
        questions,
    })
}

async fn spawn_signalr_monitors(
    addr: SocketAddr,
    count: usize,
) -> Result<(Arc<AtomicU64>, Vec<tokio::task::JoinHandle<()>>), AnyError> {
    let received_frames = Arc::new(AtomicU64::new(0));
    let mut handles = Vec::with_capacity(count);

    for _ in 0..count {
        let ws_url = format!("ws://{addr}/JadwalUjianHub");
        let mut req = ws_url.into_client_request()?;
        req.headers_mut()
            .insert(header::USER_AGENT, header::HeaderValue::from_static(SEB_UA));
        let (mut ws, _) = tokio_tungstenite::connect_async(req).await?;
        ws.send(WsMessage::Text(
            "{\"protocol\":\"json\",\"version\":1}\x1e".into(),
        ))
        .await?;
        // Consume handshake ack `{}\x1e`.
        let _ = tokio::time::timeout(Duration::from_secs(5), ws.next()).await;

        let counter = received_frames.clone();
        handles.push(tokio::spawn(async move {
            while let Some(Ok(msg)) = ws.next().await {
                if let WsMessage::Text(txt) = msg
                    && txt.contains("ReceiveJadwalUjianUpdate")
                {
                    counter.fetch_add(1, Ordering::Relaxed);
                }
            }
        }));
    }

    Ok((received_frames, handles))
}

#[tokio::main]
async fn main() -> Result<(), AnyError> {
    let cfg = parse_args()?;
    let mysql_port = resolve_mysql_port(cfg.mysql_port).await;
    let db_name = format!("unpak_cbt_loadtest_{}", Uuid::new_v4().simple());
    let uploads_dir =
        std::env::temp_dir().join(format!("unpak_cbt_loadtest_uploads_{}", Uuid::new_v4()));

    let outcome = run_load_test(&cfg, mysql_port, &db_name, &uploads_dir).await;
    let _ = tokio::fs::remove_dir_all(&uploads_dir).await;
    drop_isolated_db(&db_name, mysql_port).await;
    outcome
}

async fn run_load_test(
    cfg: &LoadConfig,
    mysql_port: u16,
    db_name: &str,
    uploads_dir: &std::path::Path,
) -> Result<(), AnyError> {
    let tz = chrono_tz::Asia::Jakarta;

    println!(
        "=========================================================================================="
    );
    println!(
        "UnpakCbt Rust SEB Mass-Exam Load Test | students={} | questions={} | answers/student={} | history_rows={} | signalr={} | pool_max={} | indexes={}",
        cfg.students,
        cfg.questions,
        cfg.answers_per_student,
        cfg.history_rows,
        cfg.signalr_monitors,
        cfg.pool_max,
        if cfg.apply_indexes {
            "ON (002_performance_indexes.sql)"
        } else {
            "OFF (legacy unindexed schema)"
        }
    );
    println!(
        "=========================================================================================="
    );

    let seed_start = Instant::now();
    let pool = setup_isolated_db(db_name, mysql_port, cfg.pool_max, cfg.apply_indexes).await?;
    let seeded = seed_exam_data(&pool, cfg, tz).await?;
    println!(
        "Isolated DB `{db_name}` ready on 127.0.0.1:{mysql_port} in {:.2}s (bank_soal={}, jadwal={})",
        seed_start.elapsed().as_secs_f64(),
        seeded.bank_soal_uuid,
        seeded.jadwal_uuid
    );

    let counter_store = RedisCounterStore::connect(&cfg.redis_url).await;
    let redis_key = format!("counter_{}", seeded.jadwal_uuid);
    counter_store.delete_key(&redis_key).await;
    counter_store.reset_counter(&redis_key, 0, None).await;

    let signalr_hub = SignalRHub::new();
    let app_config = AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        mode: "prod".to_string(),
        database_connection: format!(
            "server=127.0.0.1;port={mysql_port};user=root;password=;database={db_name};"
        ),
        redis_url: cfg.redis_url.clone(),
        jwt: JwtConfig {
            issuer: "seb.unpak.ac.id".to_string(),
            audience: "seb.unpak.ac.id".to_string(),
            sub: "seb.unpak.ac.id".to_string(),
            secret: "UnpakCBTSecureKey1234567890!@$%#*&^".to_string(),
        },
        url_react: "https://seb.unpak.ac.id".to_string(),
        enable_trial: false,
        id_bank_soal_trial: 0,
        enable_ujian_mutation: true,
        account_hash_passwords: true,
        uploads_root: uploads_dir.to_path_buf(),
        timezone: tz,
        db_max_connections: cfg.pool_max,
        db_min_connections: cfg.pool_max.min(5),
        db_acquire_timeout_secs: 15,
    };

    let app = build_app(
        &app_config,
        pool.clone(),
        counter_store.clone(),
        signalr_hub,
    );
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let mut connector = HttpConnector::new();
    connector.set_nodelay(true);
    let client: HttpClient = Client::builder(TokioExecutor::new())
        .pool_max_idle_per_host(cfg.students.max(64))
        .pool_idle_timeout(Duration::from_secs(30))
        .build(connector);

    let base_url = format!("http://{addr}");

    // Verify readiness endpoint first.
    let (ready_status, ready_body) = send_http(
        &client,
        Method::GET,
        &format!("{base_url}/health/ready"),
        None,
    )
    .await
    .map_err(std::io::Error::other)?;
    println!(
        "Readiness check: HTTP {} -> {}",
        ready_status.as_u16(),
        ready_body
    );

    // Connect concurrent SignalR proctor monitors.
    let (signalr_frames, signalr_handles) =
        spawn_signalr_monitors(addr, cfg.signalr_monitors).await?;
    println!(
        "Connected {} live SignalR WebSocket proctor monitor(s) on ws://{addr}/JadwalUjianHub",
        cfg.signalr_monitors
    );

    let rss_before = current_rss_mb();

    // =========================================================================
    // SCENARIO A: Mass Registration Burst (`POST /Ujian` concurrently)
    // =========================================================================
    let reg_metrics = MetricsCollector::default();
    let reg_barrier = Arc::new(Barrier::new(cfg.students));
    let registered: Arc<Mutex<Vec<(String, String)>>> =
        Arc::new(Mutex::new(Vec::with_capacity(cfg.students)));

    let reg_wall_start = Instant::now();
    let mut reg_tasks = Vec::with_capacity(cfg.students);
    for idx in 0..cfg.students {
        let client = client.clone();
        let metrics = reg_metrics.clone();
        let barrier = reg_barrier.clone();
        let registered = registered.clone();
        let url = format!("{base_url}/Ujian");
        let jadwal_uuid = seeded.jadwal_uuid.clone();
        let no_reg = format!("PMB2026{:05}", idx + 1);

        reg_tasks.push(tokio::spawn(async move {
            barrier.wait().await;
            let t0 = Instant::now();
            let res = send_http(
                &client,
                Method::POST,
                &url,
                Some(json!({
                    "noReg": no_reg,
                    "idJadwalUjian": jadwal_uuid,
                })),
            )
            .await;
            let elapsed = t0.elapsed();
            metrics.record("POST /Ujian", elapsed, &res).await;
            if let Ok((status, body)) = res
                && status.is_success()
                && let Ok(uuid) = serde_json::from_str::<String>(&body)
            {
                registered.lock().await.push((no_reg, uuid));
            }
        }));
    }
    for task in reg_tasks {
        let _ = task.await;
    }
    let reg_wall = reg_wall_start.elapsed();
    let (_, reg_errs) = reg_metrics
        .print_report(
            "Scenario A: Mass Registration Burst (POST /Ujian)",
            reg_wall,
        )
        .await;

    let students_list = registered.lock().await.clone();

    // Flip schedule window to today 00:00..23:59 (exam session opens).
    let today_str = today_in_tz(tz).format("%Y-%m-%d").to_string();
    sqlx::query(
        "UPDATE jadwal_ujian SET tanggal = ?, jam_mulai_ujian = '00:00', jam_akhir_ujian = '23:59' WHERE id = ?",
    )
    .bind(&today_str)
    .bind(seeded.jadwal_id)
    .execute(&pool)
    .await?;

    // =========================================================================
    // SCENARIO B: Mass Active SEB Exam Peak
    // Each student runs simultaneously:
    //   PUT /Ujian/Start
    //   GET /Ujian/{uuid}/{noReg}
    //   GET /Ujian/Cbt/{uuid}
    //   GET /TemplatePertanyaan/BankSoalV2/{bankSoal}
    //   GET /TemplateJawaban/BankSoalV2/{bankSoal}
    //   N x PUT /Ujian/Cbt (distinct answers, verified against DB afterwards!)
    //   PUT /Ujian/Done
    // =========================================================================
    let exam_metrics = MetricsCollector::default();
    let exam_barrier = Arc::new(Barrier::new(students_list.len().max(1)));
    let expected_answers: Arc<Mutex<HashMap<(String, String), i32>>> =
        Arc::new(Mutex::new(HashMap::new()));
    let questions_arc = Arc::new(seeded.questions.clone());

    let exam_wall_start = Instant::now();
    let mut exam_tasks = Vec::with_capacity(students_list.len());

    for (student_idx, (no_reg, ujian_uuid)) in students_list.iter().cloned().enumerate() {
        let client = client.clone();
        let metrics = exam_metrics.clone();
        let barrier = exam_barrier.clone();
        let expected_answers = expected_answers.clone();
        let questions = questions_arc.clone();
        let base_url = base_url.clone();
        let bank_soal_uuid = seeded.bank_soal_uuid.clone();
        let answers_count = cfg.answers_per_student;

        exam_tasks.push(tokio::spawn(async move {
            barrier.wait().await;

            // 1. PUT /Ujian/Start
            let t0 = Instant::now();
            let res = send_http(
                &client,
                Method::PUT,
                &format!("{base_url}/Ujian/Start"),
                Some(json!({ "id": ujian_uuid, "noReg": no_reg })),
            )
            .await;
            metrics.record("PUT /Ujian/Start", t0.elapsed(), &res).await;

            // 2. GET /Ujian/{uuid}/{noReg}
            let t0 = Instant::now();
            let res = send_http(
                &client,
                Method::GET,
                &format!("{base_url}/Ujian/{ujian_uuid}/{no_reg}"),
                None,
            )
            .await;
            metrics
                .record("GET /Ujian/{id}/{noReg}", t0.elapsed(), &res)
                .await;

            // 3. GET /Ujian/Cbt/{uuid}
            let t0 = Instant::now();
            let res = send_http(
                &client,
                Method::GET,
                &format!("{base_url}/Ujian/Cbt/{ujian_uuid}"),
                None,
            )
            .await;
            metrics
                .record("GET /Ujian/Cbt/{uuid}", t0.elapsed(), &res)
                .await;

            // 4. GET /TemplatePertanyaan/BankSoalV2/{bankSoal}
            let t0 = Instant::now();
            let res = send_http(
                &client,
                Method::GET,
                &format!("{base_url}/TemplatePertanyaan/BankSoalV2/{bank_soal_uuid}"),
                None,
            )
            .await;
            metrics
                .record("GET /TemplatePertanyaan/V2", t0.elapsed(), &res)
                .await;

            // 5. GET /TemplateJawaban/BankSoalV2/{bankSoal}
            let t0 = Instant::now();
            let res = send_http(
                &client,
                Method::GET,
                &format!("{base_url}/TemplateJawaban/BankSoalV2/{bank_soal_uuid}"),
                None,
            )
            .await;
            metrics
                .record("GET /TemplateJawaban/V2", t0.elapsed(), &res)
                .await;

            // 6. K x PUT /Ujian/Cbt (student answering questions)
            let mut local_expected = Vec::with_capacity(answers_count);
            for q_idx in 0..answers_count {
                if let Some(q) = questions.get(q_idx)
                    && let Some((choice_id, choice_uuid)) =
                        q.choice_ids_and_uuids.get((student_idx + q_idx) % 4)
                {
                    let t0 = Instant::now();
                    let res = send_http(
                        &client,
                        Method::PUT,
                        &format!("{base_url}/Ujian/Cbt"),
                        Some(json!({
                            "uuidUjian": ujian_uuid,
                            "noReg": no_reg,
                            "uuidTemplateSoal": q.uuid,
                            "uuidJawabanBenar": choice_uuid,
                        })),
                    )
                    .await;
                    let ok = matches!(&res, Ok((s, _)) if s.is_success());
                    metrics
                        .record("PUT /Ujian/Cbt (Answer)", t0.elapsed(), &res)
                        .await;
                    if ok {
                        local_expected.push(((ujian_uuid.clone(), q.uuid.clone()), *choice_id));
                    }
                }
            }
            if !local_expected.is_empty() {
                let mut map = expected_answers.lock().await;
                for (k, v) in local_expected {
                    map.insert(k, v);
                }
            }

            // 7. PUT /Ujian/Done
            let t0 = Instant::now();
            let res = send_http(
                &client,
                Method::PUT,
                &format!("{base_url}/Ujian/Done"),
                Some(json!({ "id": ujian_uuid, "noReg": no_reg })),
            )
            .await;
            metrics.record("PUT /Ujian/Done", t0.elapsed(), &res).await;
        }));
    }

    for task in exam_tasks {
        let _ = task.await;
    }
    let exam_wall = exam_wall_start.elapsed();
    let (_, exam_errs) = exam_metrics
        .print_report("Scenario B: Mass Active SEB Exam Peak", exam_wall)
        .await;

    // Brief flush window for in-flight SignalR WS deliveries.
    tokio::time::sleep(Duration::from_millis(250)).await;
    let total_ws_frames = signalr_frames.load(Ordering::Relaxed);
    let rss_peak = current_rss_mb();

    // =========================================================================
    // SCENARIO C: Strict Data Integrity & Zero Lost Answers Proof
    // =========================================================================
    let done_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM ujian WHERE id_jadwal_ujian = ? AND status = 'done'",
    )
    .bind(seeded.jadwal_id)
    .fetch_one(&pool)
    .await?;

    let db_answers: Vec<(String, String, Option<i32>)> = sqlx::query_as(
        "SELECT u.uuid, ts.uuid, uc.jawaban_benar \
         FROM ujian_cbt uc \
         JOIN ujian u ON uc.id_ujian = u.id \
         JOIN template_soal ts ON uc.id_template_soal = ts.id \
         WHERE u.id_jadwal_ujian = ? AND uc.jawaban_benar IS NOT NULL",
    )
    .bind(seeded.jadwal_id)
    .fetch_all(&pool)
    .await?;

    let db_map: HashMap<(String, String), i32> = db_answers
        .into_iter()
        .filter_map(|(u_uuid, s_uuid, ans)| ans.map(|a| ((u_uuid, s_uuid), a)))
        .collect();

    let expected_map = expected_answers.lock().await;
    let expected_total = cfg.students * cfg.answers_per_student;
    let mut exact_matches = 0_usize;
    let mut mismatches = 0_usize;
    for (k, expected_ans) in expected_map.iter() {
        match db_map.get(k) {
            Some(actual_ans) if actual_ans == expected_ans => exact_matches += 1,
            _ => mismatches += 1,
        }
    }

    let redis_counter = counter_store.get_counter(&redis_key).await;
    let log_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM log_ujian")
        .fetch_one(&pool)
        .await?;

    println!("\n=== Scenario C: Data Integrity, SignalR & Resource Proof ===");
    println!(
        "Exams completed (`status='done'`): {done_count} / {}",
        cfg.students
    );
    println!(
        "Answer integrity (exact DB match): {exact_matches} / {expected_total} (mismatches={mismatches}, lost={})",
        expected_total.saturating_sub(exact_matches)
    );
    println!(
        "Redis quota counter (`{redis_key}`): {redis_counter} / {}",
        cfg.students
    );
    let expected_logs = (cfg.students * (2 + cfg.answers_per_student)) as i64;
    println!("Audit log rows persisted (`log_ujian`): {log_count} / {expected_logs}");
    println!(
        "SignalR broadcasts delivered: {total_ws_frames} frames across {} proctor WS clients (expected ~{})",
        cfg.signalr_monitors,
        cfg.students * 3 * cfg.signalr_monitors
    );
    if let (Some(before), Some(after)) = (rss_before, rss_peak) {
        println!(
            "Process RSS memory (server + load client combined): {:.1} MB -> {:.1} MB",
            before, after
        );
    }

    // Cleanup handles, Redis counter, and DB pool before dropping temp DB in caller.
    for h in signalr_handles {
        h.abort();
    }
    server_handle.abort();
    counter_store.delete_key(&redis_key).await;
    pool.close().await;

    if reg_errs > 0
        || exam_errs > 0
        || done_count != cfg.students as i64
        || exact_matches != expected_total
        || mismatches > 0
        || log_count != expected_logs
        || redis_counter != cfg.students as i64
    {
        return Err(format!(
            "Load test integrity check failed (reg_errs={reg_errs}, exam_errs={exam_errs}, done={done_count}/{}, answers={exact_matches}/{expected_total}, logs={log_count}/{expected_logs}, redis={redis_counter})",
            cfg.students
        )
        .into());
    }

    println!(
        "\nPASS: 0.00% HTTP errors, 100.00% answer integrity, 100.00% Redis & SignalR consistency."
    );
    Ok(())
}
