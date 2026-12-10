pub mod middleware;
pub mod openapi;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{Method, StatusCode};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};
use sqlx::MySqlPool;
use std::sync::Arc;
use std::time::Duration;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowHeaders, AllowOrigin, CorsLayer};
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;
use unpak_cbt_account::AccountModuleState;
use unpak_cbt_bank_soal::{BankSoalModuleState, BankSoalPublicApiImpl};
use unpak_cbt_bank_soal_public_api::BankSoalApi;
use unpak_cbt_common::infrastructure::{AppConfig, RedisCounterStore};
use unpak_cbt_common::presentation::{FileProvider, SignalRHub};
use unpak_cbt_jadwal_ujian::{JadwalUjianModuleState, JadwalUjianPublicApiImpl};
use unpak_cbt_jadwal_ujian_public_api::JadwalUjianApi;
use unpak_cbt_laporan::LaporanModuleState;
use unpak_cbt_template_jawaban::{TemplateJawabanModuleState, TemplateJawabanPublicApiImpl};
use unpak_cbt_template_jawaban_public_api::TemplateJawabanApi;
use unpak_cbt_template_pertanyaan::{
    TemplatePertanyaanModuleState, TemplatePertanyaanPublicApiImpl,
};
use unpak_cbt_template_pertanyaan_public_api::TemplatePertanyaanApi;
use unpak_cbt_ujian::UjianModuleState;
use utoipa_swagger_ui::SwaggerUi;

async fn health_handler() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

async fn health_ready_handler(State(pool): State<MySqlPool>) -> (StatusCode, Json<Value>) {
    let ping = tokio::time::timeout(
        Duration::from_secs(3),
        sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&pool),
    )
    .await;

    match ping {
        Ok(Ok(_)) => (
            StatusCode::OK,
            Json(json!({
                "status": "ready",
                "dbPoolSize": pool.size(),
                "dbPoolIdle": pool.num_idle(),
            })),
        ),
        Ok(Err(err)) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "status": "degraded",
                "dbPoolSize": pool.size(),
                "dbPoolIdle": pool.num_idle(),
                "error": err.to_string(),
            })),
        ),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({
                "status": "degraded",
                "dbPoolSize": pool.size(),
                "dbPoolIdle": pool.num_idle(),
                "error": "Database readiness ping timed out",
            })),
        ),
    }
}

/// Composition root assembling all 7 DDD/CQRS/Repository modules, their acyclic `PublicApi`
/// contracts, OpenAPI/Swagger UI, static uploads, SignalR hub, and middleware stack.
pub fn build_app(
    config: &AppConfig,
    pool: MySqlPool,
    counter_store: RedisCounterStore,
    signalr_hub: SignalRHub,
) -> Router {
    let file_provider = FileProvider::new(config.uploads_root.clone());

    // 1. Instantiate all 4 cross-module PublicApi implementations (each depends only on MySqlPool -> acyclic).
    let bank_soal_api: Arc<dyn BankSoalApi> = Arc::new(BankSoalPublicApiImpl::new(pool.clone()));
    let template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi> =
        Arc::new(TemplatePertanyaanPublicApiImpl::new(pool.clone()));
    let template_jawaban_api: Arc<dyn TemplateJawabanApi> =
        Arc::new(TemplateJawabanPublicApiImpl::new(pool.clone()));
    let jadwal_ujian_api: Arc<dyn JadwalUjianApi> =
        Arc::new(JadwalUjianPublicApiImpl::new(pool.clone()));

    // 2. Construct isolated module states.
    let account_state = AccountModuleState::new(
        pool.clone(),
        config.jwt.clone(),
        config.account_hash_passwords,
    );
    let bank_soal_state =
        BankSoalModuleState::new(pool.clone(), jadwal_ujian_api.clone(), config.jwt.clone());
    let template_pertanyaan_state = TemplatePertanyaanModuleState::new(
        pool.clone(),
        bank_soal_api.clone(),
        template_jawaban_api.clone(),
        file_provider.clone(),
        config.jwt.clone(),
    );
    let template_jawaban_state = TemplateJawabanModuleState::new(
        pool.clone(),
        template_pertanyaan_api.clone(),
        file_provider,
        config.jwt.clone(),
    );
    let jadwal_ujian_state = JadwalUjianModuleState::new(
        pool.clone(),
        bank_soal_api,
        counter_store.clone(),
        config.jwt.clone(),
        config.enable_trial,
        config.id_bank_soal_trial,
        config.timezone,
    );
    let ujian_state = UjianModuleState::new(
        pool.clone(),
        jadwal_ujian_api,
        template_pertanyaan_api,
        template_jawaban_api,
        counter_store,
        signalr_hub,
        config.jwt.clone(),
        config.enable_trial,
        config.id_bank_soal_trial,
        config.enable_ujian_mutation,
        config.timezone,
    );
    let laporan_state = LaporanModuleState::new(pool.clone(), config.jwt.clone());

    let readiness_router = Router::new()
        .route("/health/ready", get(health_ready_handler))
        .with_state(pool);

    // 3. OpenAPI / Swagger UI (with `/api` prefix when Mode == "prod").
    let openapi_doc = openapi::build_openapi(config.is_prod());
    let swagger = SwaggerUi::new("/swagger").url("/swagger/v1/swagger.json", openapi_doc);

    // 4. CORS policy matching C# `AllowReact` (reflects origin with credentials, any method/header).
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::mirror_request())
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::PATCH,
            Method::OPTIONS,
        ])
        .allow_headers(AllowHeaders::mirror_request())
        .allow_credentials(true);

    // 5. Merge all 7 module routers + health + readiness + Swagger + static uploads.
    Router::new()
        .route("/health", get(health_handler))
        .merge(readiness_router)
        .merge(unpak_cbt_account::router(account_state))
        .merge(unpak_cbt_bank_soal::router(bank_soal_state))
        .merge(unpak_cbt_template_pertanyaan::router(
            template_pertanyaan_state,
        ))
        .merge(unpak_cbt_template_jawaban::router(template_jawaban_state))
        .merge(unpak_cbt_jadwal_ujian::router(jadwal_ujian_state))
        .merge(unpak_cbt_ujian::router(ujian_state))
        .merge(unpak_cbt_laporan::router(laporan_state))
        .merge(swagger)
        .nest_service("/uploads", ServeDir::new(&config.uploads_root))
        // Layer order (bottom runs first on incoming requests):
        .layer(DefaultBodyLimit::max(10 * 1024 * 1024))
        .layer(CompressionLayer::new().gzip(true))
        .layer(axum::middleware::from_fn(
            middleware::security_headers_middleware,
        ))
        .layer(axum::middleware::from_fn(middleware::user_agent_middleware))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .layer(CatchPanicLayer::custom(middleware::panic_handler))
}
