use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use futures_util::{SinkExt, StreamExt};
use http::HeaderValue;
use serde_json::{Value, json};
use sqlx::MySqlPool;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tower::ServiceExt;
use unpak_cbt_api::build_app;
use unpak_cbt_common::application::messaging::dispatch_command;
use unpak_cbt_common::infrastructure::{
    AppConfig, RedisCounterStore, create_mysql_pool, now_in_tz, today_in_tz,
};
use unpak_cbt_common::presentation::SignalRHub;
use unpak_cbt_common::presentation::auth::{JwtConfig, generate_jwt_token};
use unpak_cbt_ujian::application::commands::{AllDoneUjianCommand, AllDoneUjianCommandHandler};
use uuid::Uuid;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const TEST_DB_PREFIX: &str = "unpak_cbt_rust_test";

async fn resolve_mysql_port() -> u16 {
    if let Ok(port) = std::env::var("TEST_MYSQL_PORT")
        && let Ok(p) = port.parse::<u16>()
    {
        return p;
    }
    for candidate in [3306_u16, 3307_u16] {
        if tokio::net::TcpStream::connect(("127.0.0.1", candidate))
            .await
            .is_ok()
        {
            return candidate;
        }
    }
    3306
}

async fn setup_test_db(
    db_name: &str,
    mysql_port: u16,
) -> Result<MySqlPool, Box<dyn std::error::Error>> {
    let admin_pool = create_mysql_pool(&format!(
        "server=127.0.0.1;port={mysql_port};user=root;password=;"
    ))
    .await?;
    sqlx::query(&format!("DROP DATABASE IF EXISTS `{db_name}`"))
        .execute(&admin_pool)
        .await?;
    sqlx::query(&format!(
        "CREATE DATABASE `{db_name}` CHARACTER SET utf8mb4 COLLATE utf8mb4_general_ci"
    ))
    .execute(&admin_pool)
    .await?;
    admin_pool.close().await;

    let pool = create_mysql_pool(&format!(
        "server=127.0.0.1;port={mysql_port};user=root;password=;database={db_name};"
    ))
    .await?;

    for sql_script in [
        include_str!("../../../migrations/001_schema.sql"),
        include_str!("../../../migrations/002_performance_indexes.sql"),
    ] {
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
            sqlx::query(trimmed).execute(&pool).await?;
        }
    }

    Ok(pool)
}

fn test_config(
    db_name: &str,
    mysql_port: u16,
    uploads_root: std::path::PathBuf,
    enable_ujian_mutation: bool,
    id_bank_soal_trial: i32,
) -> AppConfig {
    AppConfig {
        host: "127.0.0.1".to_string(),
        port: 0,
        mode: "dev".to_string(),
        database_connection: format!(
            "server=127.0.0.1;port={mysql_port};user=root;password=;database={db_name};"
        ),
        redis_url: "redis://127.0.0.1:6379".to_string(),
        jwt: JwtConfig {
            issuer: "localhost".to_string(),
            audience: "localhost".to_string(),
            sub: "localhost".to_string(),
            secret: "UnpakCBTSecureKey1234567890!@$%#*&^".to_string(),
        },
        url_react: "http://localhost:5175".to_string(),
        enable_trial: id_bank_soal_trial > 0,
        id_bank_soal_trial,
        enable_ujian_mutation,
        account_hash_passwords: true,
        uploads_root,
        timezone: chrono_tz::Asia::Jakarta,
        db_max_connections: 25,
        db_min_connections: 2,
        db_acquire_timeout_secs: 15,
    }
}

async fn json_request(
    app: &axum::Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> Result<(StatusCode, http::HeaderMap, String), Box<dyn std::error::Error>> {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::USER_AGENT, "UnpakCbt-E2E-Test/1.0")
        .header(header::ORIGIN, "http://localhost:5175");

    if let Some(tok) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }

    let req = if let Some(val) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_vec(&val)?))?
    } else {
        builder.body(Body::empty())?
    };

    let resp = app.clone().oneshot(req).await?;
    let status = resp.status();
    let headers = resp.headers().clone();
    let bytes = axum::body::to_bytes(resp.into_body(), 10 * 1024 * 1024).await?;
    let text = String::from_utf8(bytes.to_vec())?;
    Ok((status, headers, text))
}

fn build_multipart_body(
    boundary: &str,
    fields: &[(&str, &str)],
    file: Option<(&str, &str, &str, &[u8])>,
) -> Vec<u8> {
    let mut out = Vec::new();
    for (name, val) in fields {
        out.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        out.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes(),
        );
        out.extend_from_slice(val.as_bytes());
        out.extend_from_slice(b"\r\n");
    }
    if let Some((field_name, filename, content_type, data)) = file {
        out.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        out.extend_from_slice(
            format!(
                "Content-Disposition: form-data; name=\"{field_name}\"; filename=\"{filename}\"\r\n"
            )
            .as_bytes(),
        );
        out.extend_from_slice(format!("Content-Type: {content_type}\r\n\r\n").as_bytes());
        out.extend_from_slice(data);
        out.extend_from_slice(b"\r\n");
    }
    out.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    out
}

async fn multipart_request(
    app: &axum::Router,
    method: Method,
    uri: &str,
    token: &str,
    fields: &[(&str, &str)],
    file: Option<(&str, &str, &str, &[u8])>,
) -> Result<(StatusCode, String), Box<dyn std::error::Error>> {
    let boundary = "----UnpakCbtBoundary7MA4YWxkTrZu0gW";
    let body = build_multipart_body(boundary, fields, file);
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::USER_AGENT, "UnpakCbt-E2E-Test/1.0")
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))?;

    let resp = app.clone().oneshot(req).await?;
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 10 * 1024 * 1024).await?;
    Ok((status, String::from_utf8(bytes.to_vec())?))
}

#[tokio::test]
async fn full_e2e_all_seven_modules_redis_uploads_and_signalr() -> TestResult {
    let mysql_port = resolve_mysql_port().await;
    let db_name = format!("{TEST_DB_PREFIX}_{}", Uuid::new_v4().simple());
    let pool = setup_test_db(&db_name, mysql_port).await?;
    let counter_store = RedisCounterStore::connect("redis://127.0.0.1:6379").await;
    let signalr_hub = SignalRHub::new();
    let uploads_dir =
        std::env::temp_dir().join(format!("unpak_cbt_e2e_uploads_{}", Uuid::new_v4()));

    let mut cfg = test_config(&db_name, mysql_port, uploads_dir.clone(), false, 0);

    // Seed a legacy plaintext+sanitized admin account directly in DB (tests ADR-004 legacy login compatibility).
    let seed_admin_uuid = Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO user (uuid, username, password, level, status) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(&seed_admin_uuid)
    .bind("superadmin")
    .bind("Admin@123&amp;") // Legacy C# Sanitizer-encoded password!
    .bind("admin")
    .bind("active")
    .execute(&pool)
    .await?;

    let app_locked = build_app(
        &cfg,
        pool.clone(),
        counter_store.clone(),
        signalr_hub.clone(),
    );

    // =========================================================================
    // 1. Middleware checks: User-Agent, CORS + SecurityHeaders, Health, Swagger
    // =========================================================================
    let no_ua_req = Request::builder()
        .method(Method::GET)
        .uri("/health")
        .body(Body::empty())?;
    let no_ua_resp = app_locked.clone().oneshot(no_ua_req).await?;
    assert_eq!(no_ua_resp.status(), StatusCode::BAD_REQUEST);

    let (status, headers, _body) =
        json_request(&app_locked, Method::GET, "/health", None, None).await?;
    assert_eq!(status, StatusCode::OK);
    // Verify SecurityHeaders does NOT clobber CORS Access-Control-Allow-Origin!
    assert_eq!(
        headers.get(header::ACCESS_CONTROL_ALLOW_ORIGIN),
        Some(&HeaderValue::from_static("http://localhost:5175"))
    );
    assert_eq!(
        headers.get("x-frame-options"),
        Some(&HeaderValue::from_static("DENY"))
    );

    let (ready_status, _, ready_body) =
        json_request(&app_locked, Method::GET, "/health/ready", None, None).await?;
    assert_eq!(ready_status, StatusCode::OK);
    let ready_json: Value = serde_json::from_str(&ready_body)?;
    assert_eq!(ready_json["status"], "ready");

    let (sw_status, _, sw_body) = json_request(
        &app_locked,
        Method::GET,
        "/swagger/v1/swagger.json",
        None,
        None,
    )
    .await?;
    assert_eq!(sw_status, StatusCode::OK);
    assert!(sw_body.contains("UnpakCbt API"));

    // =========================================================================
    // 2. Account & Auth Module (legacy login, Argon2id CRUD, inactive block, 401/417)
    // =========================================================================
    // Unauthenticated access -> 401
    let (s_unauth, _, _) = json_request(&app_locked, Method::GET, "/Account", None, None).await?;
    assert_eq!(s_unauth, StatusCode::UNAUTHORIZED);

    // Non-admin JTI token -> 417 Expectation Failed
    let non_admin_tok = generate_jwt_token(&cfg.jwt, &Uuid::new_v4().to_string(), "user")?;
    let (s_417, _, body_417) = json_request(
        &app_locked,
        Method::GET,
        "/Account",
        Some(&non_admin_tok),
        None,
    )
    .await?;
    assert_eq!(s_417, StatusCode::EXPECTATION_FAILED);
    assert!(body_417.contains("Invalid JTI"));

    // Login with legacy sanitized password
    let (s_login, _, tok_json) = json_request(
        &app_locked,
        Method::POST,
        "/Authentication",
        None,
        Some(json!({ "username": "superadmin", "password": "Admin@123&" })),
    )
    .await?;
    assert_eq!(s_login, StatusCode::OK);
    let admin_token: String = serde_json::from_str(&tok_json)?;

    // Create new Argon2id-hashed account
    let (s_create_acc, _, acc_uuid_json) = json_request(
        &app_locked,
        Method::POST,
        "/Account",
        Some(&admin_token),
        Some(json!({ "username": "operator1", "password": "Op@Password1", "level": "admin" })),
    )
    .await?;
    assert_eq!(s_create_acc, StatusCode::OK);
    let op_uuid: String = serde_json::from_str(&acc_uuid_json)?;

    // Login with newly hashed Argon2id account
    let (s_op_login, _, _) = json_request(
        &app_locked,
        Method::POST,
        "/Authentication",
        None,
        Some(json!({ "username": "operator1", "password": "Op@Password1" })),
    )
    .await?;
    assert_eq!(s_op_login, StatusCode::OK);

    // Deactivate operator1 and confirm login is now rejected (ADR-004 fix!)
    let (s_deact, _, _) = json_request(
        &app_locked,
        Method::PUT,
        "/Account/status",
        Some(&admin_token),
        Some(json!({ "id": op_uuid, "status": "non-active" })),
    )
    .await?;
    assert_eq!(s_deact, StatusCode::OK);

    let (s_op_login_blocked, _, _) = json_request(
        &app_locked,
        Method::POST,
        "/Authentication",
        None,
        Some(json!({ "username": "operator1", "password": "Op@Password1" })),
    )
    .await?;
    assert_eq!(s_op_login_blocked, StatusCode::BAD_REQUEST);

    // Paging + non-inverted sorting on /Accounts
    let (s_acc_page, _, acc_page_body) = json_request(
        &app_locked,
        Method::POST,
        "/Accounts",
        Some(&admin_token),
        Some(json!({
            "SortColumn": [{ "key": "username", "val": "DESC" }],
            "page": 1,
            "pageSize": 10
        })),
    )
    .await?;
    assert_eq!(s_acc_page, StatusCode::OK);
    let acc_page: Value = serde_json::from_str(&acc_page_body)?;
    assert_eq!(acc_page["items"][0]["username"], "superadmin");
    assert_eq!(acc_page["items"][1]["username"], "operator1");

    // Delete operator1
    let (s_del_acc, _, _) = json_request(
        &app_locked,
        Method::DELETE,
        &format!("/Account/{op_uuid}"),
        Some(&admin_token),
        None,
    )
    .await?;
    assert_eq!(s_del_acc, StatusCode::OK);

    // =========================================================================
    // 3. BankSoal + TemplatePertanyaan + TemplateJawaban (with .jpg upload/replace/delete!)
    // =========================================================================
    let (s_bs, _, bs_uuid_json) = json_request(
        &app_locked,
        Method::POST,
        "/BankSoal",
        Some(&admin_token),
        Some(json!({ "judul": "Bank Soal Matematika & TPA", "rule": "[]" })),
    )
    .await?;
    assert_eq!(s_bs, StatusCode::OK);
    let bs_uuid: String = serde_json::from_str(&bs_uuid_json)?;

    // Also create a Trial BankSoal and fetch its numeric ID for trial mode tests
    let (s_bs_trial, _, bs_trial_uuid_json) = json_request(
        &app_locked,
        Method::POST,
        "/BankSoal",
        Some(&admin_token),
        Some(json!({ "judul": "Bank Soal Trial", "rule": "[]" })),
    )
    .await?;
    assert_eq!(s_bs_trial, StatusCode::OK);
    let bs_trial_uuid: String = serde_json::from_str(&bs_trial_uuid_json)?;
    let trial_bs_id: i32 = sqlx::query_scalar("SELECT id FROM bank_soal WHERE uuid = ?")
        .bind(&bs_trial_uuid)
        .fetch_one(&pool)
        .await?;

    // Verify BankSoal update does NOT double-sanitize `&`
    let (s_bs_upd, _, _) = json_request(
        &app_locked,
        Method::PUT,
        "/BankSoal",
        Some(&admin_token),
        Some(json!({ "id": bs_uuid, "judul": "Bank A & B", "rule": "[]" })),
    )
    .await?;
    assert_eq!(s_bs_upd, StatusCode::OK);

    let (s_bs_get, _, bs_get_body) = json_request(
        &app_locked,
        Method::GET,
        &format!("/BankSoal/{bs_uuid}"),
        None, // Public endpoint matching C#
        None,
    )
    .await?;
    assert_eq!(s_bs_get, StatusCode::OK);
    let bs_detail: Value = serde_json::from_str(&bs_get_body)?;
    assert_eq!(bs_detail["judul"], "Bank A &amp; B"); // Single-sanitized, NOT `&amp;amp;`!

    // Activate BankSoal
    let (s_bs_stat, _, _) = json_request(
        &app_locked,
        Method::PUT,
        "/BankSoal/status",
        Some(&admin_token),
        Some(json!({ "id": bs_uuid, "status": "active" })),
    )
    .await?;
    assert_eq!(s_bs_stat, StatusCode::OK);

    // Create draft question (TemplatePertanyaan) via multipart
    let (s_tp_create, tp_uuid_json) = multipart_request(
        &app_locked,
        Method::POST,
        "/TemplatePertanyaan",
        &admin_token,
        &[("IdBankSoal", &bs_uuid), ("Tipe", "MTK")],
        None,
    )
    .await?;
    assert_eq!(s_tp_create, StatusCode::OK);
    let tp_uuid: String = serde_json::from_str(&tp_uuid_json)?;

    // Create a trial question on trial BankSoal
    let (s_tp_trial, tp_trial_json) = multipart_request(
        &app_locked,
        Method::POST,
        "/TemplatePertanyaan",
        &admin_token,
        &[("IdBankSoal", &bs_trial_uuid), ("Tipe", "TRIAL")],
        None,
    )
    .await?;
    assert_eq!(s_tp_trial, StatusCode::OK);
    let tp_trial_uuid: String = serde_json::from_str(&tp_trial_json)?;

    // Create answer options (including a `.jpg` with `image/jpeg` MIME — previously broken in C#!)
    let (s_tj1, tj1_uuid_json) = multipart_request(
        &app_locked,
        Method::POST,
        "/TemplateJawaban",
        &admin_token,
        &[("IdTemplateSoal", &tp_uuid), ("JawabanText", "2")],
        Some((
            "JawabanImg",
            "option_a.jpg",
            "image/jpeg",
            b"fake-jpeg-bytes",
        )),
    )
    .await?;
    assert_eq!(s_tj1, StatusCode::OK);
    let tj1_uuid: String = serde_json::from_str(&tj1_uuid_json)?;

    let (s_tj_trial, tj_trial_json) = multipart_request(
        &app_locked,
        Method::POST,
        "/TemplateJawaban",
        &admin_token,
        &[
            ("IdTemplateSoal", &tp_trial_uuid),
            ("JawabanText", "Trial A"),
        ],
        None,
    )
    .await?;
    assert_eq!(s_tj_trial, StatusCode::OK);
    let tj_trial_uuid: String = serde_json::from_str(&tj_trial_json)?;

    // Verify image file exists on disk and is served via /uploads/...
    let (s_tj1_get, _, tj1_body) = json_request(
        &app_locked,
        Method::GET,
        &format!("/TemplateJawaban/{tj1_uuid}"),
        Some(&admin_token),
        None,
    )
    .await?;
    assert_eq!(s_tj1_get, StatusCode::OK);
    let tj1_val: Value = serde_json::from_str(&tj1_body)?;
    let tj1_img_rel = tj1_val["jawabanImg"].as_str().ok_or("missing jawabanImg")?;
    assert!(uploads_dir.join(tj1_img_rel).exists());

    // Update TemplatePertanyaan with image upload, then update again WITHOUT image -> image MUST be preserved!
    let (s_tp_upd1, _) = multipart_request(
        &app_locked,
        Method::PUT,
        "/TemplatePertanyaan",
        &admin_token,
        &[
            ("Id", &tp_uuid),
            ("IdBankSoal", &bs_uuid),
            ("Tipe", "MTK"),
            ("Pertanyaan", "Berapakah 1 + 1?"),
            ("Jawaban", &tj1_uuid),
            ("Bobot", "5"),
            ("State", ""),
        ],
        Some(("Gambar", "soal1.jpg", "image/jpeg", b"soal-img-bytes")),
    )
    .await?;
    assert_eq!(s_tp_upd1, StatusCode::OK);

    let (s_tp_upd2, _) = multipart_request(
        &app_locked,
        Method::PUT,
        "/TemplatePertanyaan",
        &admin_token,
        &[
            ("Id", &tp_uuid),
            ("IdBankSoal", &bs_uuid),
            ("Tipe", "MTK"),
            ("Pertanyaan", "Berapakah 1 + 1? (revisi)"),
            ("Jawaban", &tj1_uuid),
            ("Bobot", "5"),
            ("State", ""),
        ],
        None,
    )
    .await?;
    assert_eq!(s_tp_upd2, StatusCode::OK);

    let (_, _, tp_detail_body) = json_request(
        &app_locked,
        Method::GET,
        &format!("/TemplatePertanyaan/{tp_uuid}"),
        Some(&admin_token),
        None,
    )
    .await?;
    let tp_detail: Value = serde_json::from_str(&tp_detail_body)?;
    let tp_img_rel = tp_detail["gambar"].as_str().ok_or("image was wiped!")?;
    assert!(uploads_dir.join(tp_img_rel).exists());

    // RemoveImage MUST clear DB AND delete file from disk!
    let (s_rm_img, _, _) = json_request(
        &app_locked,
        Method::GET,
        &format!("/TemplatePertanyaan/{tp_uuid}/RemoveImage"),
        Some(&admin_token),
        None,
    )
    .await?;
    assert_eq!(s_rm_img, StatusCode::OK);
    assert!(!uploads_dir.join(tp_img_rel).exists());

    // Verify fixed paging SQL on /TemplatePertanyaans and /TemplateJawabans (all broken in C#!)
    let (s_tp_page, _, tp_page_body) = json_request(
        &app_locked,
        Method::POST,
        "/TemplatePertanyaans",
        Some(&admin_token),
        Some(json!({
            "SearchTerm": "revisi",
            "page": 1,
            "pageSize": 10
        })),
    )
    .await?;
    assert_eq!(s_tp_page, StatusCode::OK);
    let tp_page: Value = serde_json::from_str(&tp_page_body)?;
    assert_eq!(tp_page["totalCount"], 1);

    let (s_tj_page, _, tj_page_body) = json_request(
        &app_locked,
        Method::POST,
        "/TemplateJawabans",
        Some(&admin_token),
        Some(json!({
            "SearchTerm": "2",
            "page": 1,
            "pageSize": 10
        })),
    )
    .await?;
    assert_eq!(s_tj_page, StatusCode::OK);
    let tj_page: Value = serde_json::from_str(&tj_page_body)?;
    assert_eq!(tj_page["totalCount"], 1);

    // Verify BankSoalV2 public endpoints (fixed NULL/init filtering)
    let (s_v2_p, _, v2_p_body) = json_request(
        &app_locked,
        Method::GET,
        &format!("/TemplatePertanyaan/BankSoalV2/{bs_uuid}"),
        None,
        None,
    )
    .await?;
    assert_eq!(s_v2_p, StatusCode::OK);
    let v2_p: Value = serde_json::from_str(&v2_p_body)?;
    assert_eq!(v2_p.as_array().map(Vec::len), Some(1));
    assert!(v2_p[0].get("uuidJawabanBenar").is_none());

    // =========================================================================
    // 4. JadwalUjian + Redis Counters + Active Schedule + Fixed Paging SQL
    // =========================================================================
    let today_wib = today_in_tz(cfg.timezone);
    let tomorrow_str = (today_wib + chrono::Duration::days(1))
        .format("%Y-%m-%d")
        .to_string();
    let today_str = today_wib.format("%Y-%m-%d").to_string();
    let yesterday_str = (today_wib - chrono::Duration::days(1))
        .format("%Y-%m-%d")
        .to_string();

    // Schedule 1 (tomorrow, quota = 1) — for testing registration, quota enforcement, reschedule
    let (s_ju1, _, ju1_uuid_json) = json_request(
        &app_locked,
        Method::POST,
        "/JadwalUjian",
        Some(&admin_token),
        Some(json!({
            "deskripsi": "Gelombang 1",
            "kouta": "1",
            "tanggal": tomorrow_str,
            "jamMulai": "08:00",
            "jamAkhir": "12:00",
            "idBankSoal": bs_uuid
        })),
    )
    .await?;
    assert_eq!(s_ju1, StatusCode::OK);
    let ju1_uuid: String = serde_json::from_str(&ju1_uuid_json)?;

    // Schedule 2 (tomorrow, quota = 2) — target for reschedule
    let (s_ju2, _, ju2_uuid_json) = json_request(
        &app_locked,
        Method::POST,
        "/JadwalUjian",
        Some(&admin_token),
        Some(json!({
            "deskripsi": "Gelombang 2",
            "kouta": "2",
            "tanggal": tomorrow_str,
            "jamMulai": "13:00",
            "jamAkhir": "17:00",
            "idBankSoal": bs_uuid
        })),
    )
    .await?;
    assert_eq!(s_ju2, StatusCode::OK);
    let ju2_uuid: String = serde_json::from_str(&ju2_uuid_json)?;

    // Schedule 3 (today 00:00..23:59) — for testing GET /JadwalUjian/active and ongoing UpdateCbt!
    let (s_ju_today, _, ju_today_json) = json_request(
        &app_locked,
        Method::POST,
        "/JadwalUjian",
        Some(&admin_token),
        Some(json!({
            "deskripsi": "Sesi Hari Ini",
            "kouta": "10",
            "tanggal": today_str,
            "jamMulai": "00:00",
            "jamAkhir": "23:59",
            "idBankSoal": bs_uuid
        })),
    )
    .await?;
    assert_eq!(s_ju_today, StatusCode::OK);
    let ju_today_uuid: String = serde_json::from_str(&ju_today_json)?;

    // Verify GET /JadwalUjian/active returns non-null `kouta` (fixed C# `AS Kuota` bug!)
    let (s_ju_act, _, ju_act_body) = json_request(
        &app_locked,
        Method::GET,
        "/JadwalUjian/active",
        Some(&admin_token),
        None,
    )
    .await?;
    assert_eq!(s_ju_act, StatusCode::OK);
    let ju_act: Value = serde_json::from_str(&ju_act_body)?;
    assert_eq!(ju_act[0]["kouta"], "10");
    assert_eq!(ju_act[0]["statusUjian"], "ongoing");

    // Verify POST /JadwalUjians works cleanly (was completely broken SQL in C#!)
    let (s_ju_page, _, ju_page_body) = json_request(
        &app_locked,
        Method::POST,
        "/JadwalUjians",
        Some(&admin_token),
        Some(json!({
            "SearchTerm": "Gelombang",
            "SortColumn": [{ "key": "deskripsi", "val": "ASC" }],
            "page": 1,
            "pageSize": 10
        })),
    )
    .await?;
    assert_eq!(s_ju_page, StatusCode::OK);
    let ju_page: Value = serde_json::from_str(&ju_page_body)?;
    assert_eq!(ju_page["totalCount"], 2);
    assert_eq!(ju_page["items"][0]["deskripsi"], "Gelombang 1");

    // Verify hard-blocked POST /Ujian when ENABLE_UJIAN_MUTATION=false (ADR-004)
    let (s_blocked, _, blocked_body) = json_request(
        &app_locked,
        Method::POST,
        "/Ujian",
        None,
        Some(json!({ "noReg": "REG001", "idJadwalUjian": ju1_uuid })),
    )
    .await?;
    assert_eq!(s_blocked, StatusCode::BAD_REQUEST);
    assert!(blocked_body.contains("Fitur diblock /Ujian/Create"));

    // =========================================================================
    // 5. Full Ujian Lifecycle + SignalR JSON v1 WebSocket + Trial Mode + Quota + Reschedule
    // =========================================================================
    cfg.enable_ujian_mutation = true;
    cfg.enable_trial = true;
    cfg.id_bank_soal_trial = trial_bs_id;
    let app = build_app(
        &cfg,
        pool.clone(),
        counter_store.clone(),
        signalr_hub.clone(),
    );

    // Start live TCP server to test real SignalR JSON Protocol v1 client handshake & broadcast!
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let server_app = app.clone();
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, server_app).await;
    });

    // Negotiate SignalR v1
    let (s_neg, _, neg_body) =
        json_request(&app, Method::POST, "/JadwalUjianHub/negotiate", None, None).await?;
    assert_eq!(s_neg, StatusCode::OK);
    let neg_val: Value = serde_json::from_str(&neg_body)?;
    assert_eq!(neg_val["negotiateVersion"], 1);

    // Connect WebSocket client & send SignalR JSON v1 handshake
    let mut ws_req = format!("ws://{addr}/JadwalUjianHub").into_client_request()?;
    ws_req.headers_mut().insert(
        header::USER_AGENT,
        HeaderValue::from_static("SignalR-Test-Client/1.0"),
    );
    let (mut ws_stream, _) = tokio_tungstenite::connect_async(ws_req).await?;
    ws_stream
        .send(WsMessage::Text(
            "{\"protocol\":\"json\",\"version\":1}\u{001e}".into(),
        ))
        .await?;
    let hs_ack = ws_stream.next().await.ok_or("missing handshake ack")??;
    assert_eq!(hs_ack.into_text()?.as_str(), "{}\u{001e}");

    // Register REG001 on ju1 (quota = 1) -> succeeds, increments Redis counter to 1, broadcasts SignalR!
    let (s_u1, _, u1_uuid_json) = json_request(
        &app,
        Method::POST,
        "/Ujian",
        None,
        Some(json!({ "noReg": "REG001", "idJadwalUjian": ju1_uuid })),
    )
    .await?;
    assert_eq!(s_u1, StatusCode::OK);
    let u1_uuid: String = serde_json::from_str(&u1_uuid_json)?;

    // Receive live SignalR broadcast on WebSocket!
    let broadcast_msg = tokio::time::timeout(std::time::Duration::from_secs(3), ws_stream.next())
        .await?
        .ok_or("missing broadcast frame")??;
    let broadcast_text = broadcast_msg.into_text()?;
    assert!(broadcast_text.contains("ReceiveJadwalUjianUpdate"));
    assert!(broadcast_text.contains("REG001"));
    assert!(broadcast_text.ends_with('\u{001e}'));

    // Verify Redis counter incremented to 1
    assert_eq!(
        counter_store
            .get_counter(&format!("counter_{ju1_uuid}"))
            .await,
        1
    );

    // Register REG002 on ju1 (quota = 1 already full) -> MUST FAIL and rollback DB (0 rows for REG002)!
    let (s_quota, _, quota_body) = json_request(
        &app,
        Method::POST,
        "/Ujian",
        None,
        Some(json!({ "noReg": "REG002", "idJadwalUjian": ju1_uuid })),
    )
    .await?;
    assert_eq!(s_quota, StatusCode::BAD_REQUEST);
    assert!(quota_body.contains("QuotaExhausted"));
    let reg002_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM ujian WHERE no_reg = 'REG002'")
            .fetch_one(&pool)
            .await?;
    assert_eq!(reg002_count, 0);

    // Verify BankSoal delete is aborted because registered maba exists (cross-module PublicApi!)
    let (s_bs_abort, _, bs_abort_body) = json_request(
        &app,
        Method::DELETE,
        &format!("/BankSoal/{bs_uuid}"),
        Some(&admin_token),
        None,
    )
    .await?;
    assert_eq!(s_bs_abort, StatusCode::BAD_REQUEST);
    assert!(bs_abort_body.contains("BankSoal.CommandAbort"));

    // Reschedule REG001 from ju1 -> ju2: Redis old_key MUST decrement to 0, new_key MUST increment to 1!
    let (s_resched, _, _) = json_request(
        &app,
        Method::POST,
        "/Ujian/Reschedule",
        None,
        Some(json!({
            "noReg": "REG001",
            "prevIdJadwalUjian": ju1_uuid,
            "newIdJadwalUjian": ju2_uuid
        })),
    )
    .await?;
    assert_eq!(s_resched, StatusCode::OK);
    assert_eq!(
        counter_store
            .get_counter(&format!("counter_{ju1_uuid}"))
            .await,
        0
    );
    assert_eq!(
        counter_store
            .get_counter(&format!("counter_{ju2_uuid}"))
            .await,
        1
    );

    // Fetch new Ujian UUID on ju2 via protected endpoint GET /Ujian/{uuidJadwalUjian}/List
    let (s_list, _, list_body) = json_request(
        &app,
        Method::GET,
        &format!("/Ujian/{ju2_uuid}/List"),
        Some(&admin_token),
        None,
    )
    .await?;
    assert_eq!(s_list, StatusCode::OK);
    let ju2_list: Value = serde_json::from_str(&list_body)?;
    let u2_uuid = ju2_list[0]["uuid"].as_str().ok_or("missing u2 uuid")?;

    // Trial mode answer submission + trial done on u2 (future schedule — trial skips time window!)
    let (s_cbt_trial, _, _) = json_request(
        &app,
        Method::PUT,
        "/Ujian/Cbt",
        None,
        Some(json!({
            "uuidUjian": u2_uuid,
            "noReg": "REG001",
            "uuidTemplateSoal": tp_trial_uuid,
            "uuidJawabanBenar": tj_trial_uuid,
            "mode": "trial"
        })),
    )
    .await?;
    assert_eq!(s_cbt_trial, StatusCode::OK);

    let (s_done_trial, _, _) = json_request(
        &app,
        Method::PUT,
        "/Ujian/Done",
        None,
        Some(json!({ "id": u2_uuid, "noReg": "REG001", "mode": "trial" })),
    )
    .await?;
    assert_eq!(s_done_trial, StatusCode::OK);

    // Verify FreeTrial = 1 in GET /Ujian/{id}/{noReg}
    let (s_get_u2, _, u2_body) = json_request(
        &app,
        Method::GET,
        &format!("/Ujian/{u2_uuid}/REG001"),
        None,
        None,
    )
    .await?;
    assert_eq!(s_get_u2, StatusCode::OK);
    let u2_val: Value = serde_json::from_str(&u2_body)?;
    assert_eq!(u2_val["freeTrial"], 1);

    // Move u2 to today's active schedule directly so we can test Start -> real UpdateCbt -> Done!
    let ju_today_id: i32 = sqlx::query_scalar("SELECT id FROM jadwal_ujian WHERE uuid = ?")
        .bind(&ju_today_uuid)
        .fetch_one(&pool)
        .await?;
    sqlx::query("UPDATE ujian SET id_jadwal_ujian = ? WHERE uuid = ?")
        .bind(ju_today_id)
        .bind(u2_uuid)
        .execute(&pool)
        .await?;

    // Start exam
    let (s_start, _, _) = json_request(
        &app,
        Method::PUT,
        "/Ujian/Start",
        None,
        Some(json!({ "id": u2_uuid, "noReg": "REG001" })),
    )
    .await?;
    assert_eq!(s_start, StatusCode::OK);

    // Wrong answer belonging to different question MUST be rejected (fixed C# [PR][BUG]!)
    let (s_wrong_q, _, _) = json_request(
        &app,
        Method::PUT,
        "/Ujian/Cbt",
        None,
        Some(json!({
            "uuidUjian": u2_uuid,
            "noReg": "REG001",
            "uuidTemplateSoal": tp_uuid,
            "uuidJawabanBenar": tj_trial_uuid
        })),
    )
    .await?;
    assert_eq!(s_wrong_q, StatusCode::BAD_REQUEST);

    // Valid answer within today's exam window succeeds!
    let (s_cbt_ok, _, _) = json_request(
        &app,
        Method::PUT,
        "/Ujian/Cbt",
        None,
        Some(json!({
            "uuidUjian": u2_uuid,
            "noReg": "REG001",
            "uuidTemplateSoal": tp_uuid,
            "uuidJawabanBenar": tj1_uuid
        })),
    )
    .await?;
    assert_eq!(s_cbt_ok, StatusCode::OK);

    // Verify GET /Ujian/Cbt/{uuidUjian} reflects selected answer AND C# MySql.Data TINYINT(1) -> "True"/"False"
    let (s_get_cbt, _, cbt_body) = json_request(
        &app,
        Method::GET,
        &format!("/Ujian/Cbt/{u2_uuid}"),
        None,
        None,
    )
    .await?;
    assert_eq!(s_get_cbt, StatusCode::OK);
    assert!(cbt_body.contains(&tj1_uuid));
    assert!(cbt_body.contains("\"trial\":\"True\""));
    assert!(cbt_body.contains("\"trial\":\"False\""));

    // Finish real exam -> status = done
    let (s_done, _, _) = json_request(
        &app,
        Method::PUT,
        "/Ujian/Done",
        None,
        Some(json!({ "id": u2_uuid, "noReg": "REG001" })),
    )
    .await?;
    assert_eq!(s_done, StatusCode::OK);

    // Verify audit logs were written to log_ujian
    let log_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM log_ujian WHERE noreg = 'REG001'")
            .fetch_one(&pool)
            .await?;
    assert!(log_count >= 4);

    // =========================================================================
    // 6. AllDoneUjian Background Command (MUST NOT overwrite 'cancel'!)
    // =========================================================================
    // Point ju1 (which holds REG001's cancelled row u1_uuid) into yesterday -> expired!
    sqlx::query("UPDATE jadwal_ujian SET tanggal = ?, jam_mulai_ujian = '07:00', jam_akhir_ujian = '08:00' WHERE uuid = ?")
        .bind(&yesterday_str)
        .bind(&ju1_uuid)
        .execute(&pool)
        .await?;
    // Also insert an expired 'start' exam to verify it DOES transition to 'done'
    let expired_start_uuid = Uuid::new_v4().to_string();
    let ju1_id: i32 = sqlx::query_scalar("SELECT id FROM jadwal_ujian WHERE uuid = ?")
        .bind(&ju1_uuid)
        .fetch_one(&pool)
        .await?;
    sqlx::query(
        "INSERT INTO ujian (uuid, no_reg, id_jadwal_ujian, status) VALUES (?, 'REG_EXP', ?, 'start')",
    )
    .bind(&expired_start_uuid)
    .bind(ju1_id)
    .execute(&pool)
    .await?;

    let bg_handler =
        AllDoneUjianCommandHandler::new(pool.clone(), signalr_hub.clone(), cfg.timezone);
    let affected = dispatch_command(&bg_handler, AllDoneUjianCommand).await?;
    assert_eq!(affected, 1);

    let cancel_status: String = sqlx::query_scalar("SELECT status FROM ujian WHERE uuid = ?")
        .bind(&u1_uuid)
        .fetch_one(&pool)
        .await?;
    assert_eq!(cancel_status, "cancel"); // Cancelled exam preserved!

    let exp_status: String = sqlx::query_scalar("SELECT status FROM ujian WHERE uuid = ?")
        .bind(&expired_start_uuid)
        .fetch_one(&pool)
        .await?;
    assert_eq!(exp_status, "done");

    // =========================================================================
    // 7. Laporan Module (POST /Laporan/lulus total & list)
    // =========================================================================
    sqlx::query("UPDATE ujian SET keputusan = 'lulus', tanggal_respon = ? WHERE uuid = ?")
        .bind(
            now_in_tz(cfg.timezone)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string(),
        )
        .bind(u2_uuid)
        .execute(&pool)
        .await?;
    sqlx::query("UPDATE ujian SET keputusan = 'tidak lulus' WHERE uuid = ?")
        .bind(&expired_start_uuid)
        .execute(&pool)
        .await?;

    let (s_lap_tot, _, lap_tot_body) = json_request(
        &app,
        Method::POST,
        "/Laporan/lulus",
        Some(&admin_token),
        Some(json!({ "type": "total" })),
    )
    .await?;
    assert_eq!(s_lap_tot, StatusCode::OK);
    let lap_tot: Value = serde_json::from_str(&lap_tot_body)?;
    assert_eq!(lap_tot["totalLulus"], 1);
    assert_eq!(lap_tot["totalLulusDenganRespon"], 1);
    assert_eq!(lap_tot["totalTidakLulus"], 1);

    let (s_lap_list, _, lap_list_body) = json_request(
        &app,
        Method::POST,
        "/Laporan/lulus",
        Some(&admin_token),
        Some(json!({
            "uuidJadwalUjian": ju_today_uuid,
            "tanggalMulai": today_str,
            "tanggalAkhir": today_str,
            "type": "list"
        })),
    )
    .await?;
    assert_eq!(s_lap_list, StatusCode::OK);
    let lap_list: Value = serde_json::from_str(&lap_list_body)?;
    assert_eq!(lap_list.as_array().map(Vec::len), Some(1));
    assert_eq!(lap_list[0]["noReg"], "REG001");
    assert_eq!(lap_list[0]["keputusan"], "lulus");

    // Verify DELETE /TemplateJawaban removes disk image cleanly (fixed double-folder bug!)
    let (s_del_tj, _, _) = json_request(
        &app,
        Method::DELETE,
        &format!("/TemplateJawaban/{tj1_uuid}"),
        Some(&admin_token),
        None,
    )
    .await?;
    assert_eq!(s_del_tj, StatusCode::OK);
    assert!(!uploads_dir.join(tj1_img_rel).exists());

    // Cleanup test resources
    server_handle.abort();
    let _ = tokio::fs::remove_dir_all(&uploads_dir).await;
    counter_store
        .delete_key(&format!("counter_{ju1_uuid}"))
        .await;
    counter_store
        .delete_key(&format!("counter_{ju2_uuid}"))
        .await;
    counter_store
        .delete_key(&format!("counter_{ju_today_uuid}"))
        .await;
    sqlx::query(&format!("DROP DATABASE IF EXISTS `{db_name}`"))
        .execute(&pool)
        .await?;

    Ok(())
}

#[tokio::test]
async fn edge_cases_static_uploads_cancel_delete_timewindow_paging_and_prod_openapi() -> TestResult
{
    let mysql_port = resolve_mysql_port().await;
    let db_name = format!("{TEST_DB_PREFIX}_{}", Uuid::new_v4().simple());
    let pool = setup_test_db(&db_name, mysql_port).await?;
    let counter_store = RedisCounterStore::connect("redis://127.0.0.1:6379").await;
    let signalr_hub = SignalRHub::new();
    let uploads_dir = std::env::temp_dir().join(format!("unpak_cbt_e2e_edge_{}", Uuid::new_v4()));

    let mut cfg = test_config(&db_name, mysql_port, uploads_dir.clone(), true, 0);
    cfg.mode = "prod".to_string();

    let app = build_app(
        &cfg,
        pool.clone(),
        counter_store.clone(),
        signalr_hub.clone(),
    );
    let admin_token = generate_jwt_token(&cfg.jwt, &Uuid::new_v4().to_string(), "admin")?;

    // 1. Verify Mode=prod prepends `/api` prefix in Swagger OpenAPI paths!
    let (sw_s, _, sw_body) =
        json_request(&app, Method::GET, "/swagger/v1/swagger.json", None, None).await?;
    assert_eq!(sw_s, StatusCode::OK);
    let sw_json: Value = serde_json::from_str(&sw_body)?;
    assert!(sw_json["paths"].get("/api/Authentication").is_some());
    assert!(sw_json["paths"].get("/api/BankSoal").is_some());

    // 2. Verify RFC 7231 ValidationError structure (`General.Validation`, `type: 2` sub-errors)
    let (val_s, val_hdrs, val_body) = json_request(
        &app,
        Method::POST,
        "/BankSoal",
        Some(&admin_token),
        Some(json!({ "judul": "" })),
    )
    .await?;
    assert_eq!(val_s, StatusCode::BAD_REQUEST);
    assert!(
        val_hdrs
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .contains("application/problem+json")
    );
    let val_json: Value = serde_json::from_str(&val_body)?;
    assert_eq!(val_json["title"], "General.Validation");
    assert_eq!(val_json["errors"][0]["type"], 2);

    // 3. Create BankSoal, Question, Answer with image -> verify static GET /uploads/... & PUT image replacement cleanup
    let (_, _, bs1_json) = json_request(
        &app,
        Method::POST,
        "/BankSoal",
        Some(&admin_token),
        Some(json!({ "judul": "Bank Alpha", "rule": "[]" })),
    )
    .await?;
    let bs1_uuid: String = serde_json::from_str(&bs1_json)?;

    let (_, _, bs2_json) = json_request(
        &app,
        Method::POST,
        "/BankSoal",
        Some(&admin_token),
        Some(json!({ "judul": "Bank Beta", "rule": "[]" })),
    )
    .await?;
    let bs2_uuid: String = serde_json::from_str(&bs2_json)?;

    // Test SearchColumn `range` and invalid search registry error on /BankSoals
    let (s_range, _, range_body) = json_request(
        &app,
        Method::POST,
        "/BankSoals",
        Some(&admin_token),
        Some(json!({
            "SearchColumns": [{ "key": "judul", "val": ["Bank Alpha"], "type": "range" }],
            "page": 1,
            "pageSize": 10
        })),
    )
    .await?;
    assert_eq!(s_range, StatusCode::OK);
    let range_json: Value = serde_json::from_str(&range_body)?;
    assert_eq!(range_json["totalCount"], 1);

    let (s_bad_reg, _, bad_reg_body) = json_request(
        &app,
        Method::POST,
        "/BankSoals",
        Some(&admin_token),
        Some(json!({
            "SearchColumns": [{ "key": "nonexistent", "val": "x", "type": "text" }],
            "page": 1,
            "pageSize": 10
        })),
    )
    .await?;
    assert_eq!(s_bad_reg, StatusCode::BAD_REQUEST);
    assert!(bad_reg_body.contains("BankSoal.InvalidSearchRegistry"));

    // Create question & image-only answer, serve via GET /uploads/<path>, then replace image -> old deleted!
    let (_, tp_json) = multipart_request(
        &app,
        Method::POST,
        "/TemplatePertanyaan",
        &admin_token,
        &[("IdBankSoal", &bs1_uuid), ("Tipe", "IPA")],
        None,
    )
    .await?;
    let tp_uuid: String = serde_json::from_str(&tp_json)?;

    let (s_tj_c, tj_json) = multipart_request(
        &app,
        Method::POST,
        "/TemplateJawaban",
        &admin_token,
        &[("IdTemplateSoal", &tp_uuid)],
        Some(("JawabanImg", "img_v1.png", "image/png", b"PNG-BYTES-V1")),
    )
    .await?;
    assert_eq!(s_tj_c, StatusCode::OK);
    let tj_uuid: String = serde_json::from_str(&tj_json)?;

    let (_, _, tj_detail_1) = json_request(
        &app,
        Method::GET,
        &format!("/TemplateJawaban/{tj_uuid}"),
        Some(&admin_token),
        None,
    )
    .await?;
    let v1_rel = serde_json::from_str::<Value>(&tj_detail_1)?["jawabanImg"]
        .as_str()
        .ok_or("missing v1 img")?
        .to_string();

    // Serve static image over HTTP `/uploads/...`
    let (s_static, _, static_body) =
        json_request(&app, Method::GET, &format!("/uploads/{v1_rel}"), None, None).await?;
    assert_eq!(s_static, StatusCode::OK);
    assert_eq!(static_body, "PNG-BYTES-V1");

    // Update image-only TemplateJawaban WITHOUT re-uploading -> must succeed & keep v1 image!
    let (s_tj_u1, _) = multipart_request(
        &app,
        Method::PUT,
        "/TemplateJawaban",
        &admin_token,
        &[("Id", &tj_uuid), ("IdTemplateSoal", &tp_uuid)],
        None,
    )
    .await?;
    assert_eq!(s_tj_u1, StatusCode::OK);
    assert!(uploads_dir.join(&v1_rel).exists());

    // Replace image -> old v1 file MUST be deleted and v2 created!
    let (s_tj_u2, _) = multipart_request(
        &app,
        Method::PUT,
        "/TemplateJawaban",
        &admin_token,
        &[("Id", &tj_uuid), ("IdTemplateSoal", &tp_uuid)],
        Some(("JawabanImg", "img_v2.png", "image/png", b"PNG-BYTES-V2")),
    )
    .await?;
    assert_eq!(s_tj_u2, StatusCode::OK);
    assert!(!uploads_dir.join(&v1_rel).exists());

    // 4. JadwalUjian Update (time change) + Ujian OutRangeExam + UpdateUjian + CancelUjian + DeleteUjian
    let future_date = (today_in_tz(cfg.timezone) + chrono::Duration::days(5))
        .format("%Y-%m-%d")
        .to_string();
    let (_, _, ju_json) = json_request(
        &app,
        Method::POST,
        "/JadwalUjian",
        Some(&admin_token),
        Some(json!({
            "deskripsi": "Future Session",
            "kouta": 5,
            "tanggal": future_date,
            "jamMulai": "09:00",
            "jamAkhir": "11:00",
            "idBankSoal": bs1_uuid
        })),
    )
    .await?;
    let ju_uuid: String = serde_json::from_str(&ju_json)?;

    // Update schedule time -> Redis counter key remains intact
    let (s_ju_u, _, _) = json_request(
        &app,
        Method::PUT,
        "/JadwalUjian",
        Some(&admin_token),
        Some(json!({
            "id": ju_uuid,
            "deskripsi": "Future Session Updated",
            "kouta": 5,
            "tanggal": future_date,
            "jamMulai": "10:00",
            "jamAkhir": "12:00"
        })),
    )
    .await?;
    assert_eq!(s_ju_u, StatusCode::OK);

    // Register student REG100 & start exam -> UpdateCbt on future schedule MUST fail with OutRangeExam!
    let (s_u_reg, _, u_uuid_json) = json_request(
        &app,
        Method::POST,
        "/Ujian",
        None,
        Some(json!({ "noReg": "REG100", "idJadwalUjian": ju_uuid })),
    )
    .await?;
    assert_eq!(s_u_reg, StatusCode::OK);
    let u_uuid: String = serde_json::from_str(&u_uuid_json)?;

    // UpdateUjian applies status & checks non-existent UUID cleanly (fixed C# missing return!)
    let (s_u_nf, _, _) = json_request(
        &app,
        Method::PUT,
        "/Ujian",
        None,
        Some(json!({
            "id": Uuid::new_v4().to_string(),
            "noReg": "REG100",
            "idJadwalUjian": ju_uuid,
            "status": "active"
        })),
    )
    .await?;
    assert_eq!(s_u_nf, StatusCode::BAD_REQUEST);

    let (s_start, _, _) = json_request(
        &app,
        Method::PUT,
        "/Ujian/Start",
        None,
        Some(json!({ "id": u_uuid, "noReg": "REG100" })),
    )
    .await?;
    assert_eq!(s_start, StatusCode::OK);

    let (s_cbt_oos, _, cbt_oos_body) = json_request(
        &app,
        Method::PUT,
        "/Ujian/Cbt",
        None,
        Some(json!({
            "uuidUjian": u_uuid,
            "noReg": "REG100",
            "uuidTemplateSoal": tp_uuid,
            "uuidJawabanBenar": tj_uuid
        })),
    )
    .await?;
    assert_eq!(s_cbt_oos, StatusCode::BAD_REQUEST);
    assert!(cbt_oos_body.contains("UjianErrors.OutRangeExam"));

    // Register REG101 -> CancelUjian decrements Redis counter cleanly!
    let (s_u101, _, u101_json) = json_request(
        &app,
        Method::POST,
        "/Ujian",
        None,
        Some(json!({ "noReg": "REG101", "idJadwalUjian": ju_uuid })),
    )
    .await?;
    assert_eq!(s_u101, StatusCode::OK);
    let u101_uuid: String = serde_json::from_str(&u101_json)?;
    assert_eq!(
        counter_store
            .get_counter(&format!("counter_{ju_uuid}"))
            .await,
        2
    );

    let (s_cancel, _, _) = json_request(
        &app,
        Method::DELETE,
        &format!("/Ujian/Cancel/{u101_uuid}/REG101"),
        None,
        None,
    )
    .await?;
    assert_eq!(s_cancel, StatusCode::OK);
    assert_eq!(
        counter_store
            .get_counter(&format!("counter_{ju_uuid}"))
            .await,
        1
    );

    // DeleteUjian on REG100 removes ujian + ujian_cbt and decrements Redis `counter_{ju_uuid}` to 0!
    let (s_del_u, _, _) = json_request(
        &app,
        Method::DELETE,
        &format!("/Ujian/{u_uuid}/REG100"),
        None,
        None,
    )
    .await?;
    assert_eq!(s_del_u, StatusCode::OK);
    assert_eq!(
        counter_store
            .get_counter(&format!("counter_{ju_uuid}"))
            .await,
        0
    );

    // Delete JadwalUjian deletes Redis key!
    let (s_del_ju, _, _) = json_request(
        &app,
        Method::DELETE,
        &format!("/JadwalUjian/{ju_uuid}"),
        Some(&admin_token),
        None,
    )
    .await?;
    assert_eq!(s_del_ju, StatusCode::OK);
    assert!(
        !counter_store
            .key_exists(&format!("counter_{ju_uuid}"))
            .await
    );

    // Delete BankSoal bs2 (no registered maba) succeeds!
    let (s_del_bs2, _, _) = json_request(
        &app,
        Method::DELETE,
        &format!("/BankSoal/{bs2_uuid}"),
        Some(&admin_token),
        None,
    )
    .await?;
    assert_eq!(s_del_bs2, StatusCode::OK);

    // Cleanup
    let _ = tokio::fs::remove_dir_all(&uploads_dir).await;
    sqlx::query(&format!("DROP DATABASE IF EXISTS `{db_name}`"))
        .execute(&pool)
        .await?;

    Ok(())
}
