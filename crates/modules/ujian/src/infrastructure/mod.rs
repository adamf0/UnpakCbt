pub mod mysql_repository;

use crate::domain::{CbtRepository, LogRepository, UjianRepository};
use axum::extract::FromRef;
use chrono_tz::Tz;
use mysql_repository::{MySqlCbtRepository, MySqlLogRepository, MySqlUjianRepository};
use sqlx::MySqlPool;
use std::sync::Arc;
use unpak_cbt_common::infrastructure::RedisCounterStore;
use unpak_cbt_common::presentation::SignalRHub;
use unpak_cbt_common::presentation::auth::JwtConfig;
use unpak_cbt_jadwal_ujian_public_api::JadwalUjianApi;
use unpak_cbt_template_jawaban_public_api::TemplateJawabanApi;
use unpak_cbt_template_pertanyaan_public_api::TemplatePertanyaanApi;

#[derive(Clone)]
pub struct UjianModuleState {
    pub pool: MySqlPool,
    pub ujian_repo: Arc<dyn UjianRepository>,
    pub cbt_repo: Arc<dyn CbtRepository>,
    pub log_repo: Arc<dyn LogRepository>,
    pub jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
    pub template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi>,
    pub template_jawaban_api: Arc<dyn TemplateJawabanApi>,
    pub counter_store: RedisCounterStore,
    pub signalr_hub: SignalRHub,
    pub jwt_config: JwtConfig,
    pub enable_trial: bool,
    pub id_bank_soal_trial: i32,
    pub enable_ujian_mutation: bool,
    pub timezone: Tz,
}

impl UjianModuleState {
    #[expect(
        clippy::too_many_arguments,
        reason = "Module DI composition root parameters"
    )]
    pub fn new(
        pool: MySqlPool,
        jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
        template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi>,
        template_jawaban_api: Arc<dyn TemplateJawabanApi>,
        counter_store: RedisCounterStore,
        signalr_hub: SignalRHub,
        jwt_config: JwtConfig,
        enable_trial: bool,
        id_bank_soal_trial: i32,
        enable_ujian_mutation: bool,
        timezone: Tz,
    ) -> Self {
        let ujian_repo: Arc<dyn UjianRepository> =
            Arc::new(MySqlUjianRepository::new(pool.clone()));
        let cbt_repo: Arc<dyn CbtRepository> = Arc::new(MySqlCbtRepository::new(pool.clone()));
        let log_repo: Arc<dyn LogRepository> = Arc::new(MySqlLogRepository::new());
        Self {
            pool,
            ujian_repo,
            cbt_repo,
            log_repo,
            jadwal_ujian_api,
            template_pertanyaan_api,
            template_jawaban_api,
            counter_store,
            signalr_hub,
            jwt_config,
            enable_trial,
            id_bank_soal_trial,
            enable_ujian_mutation,
            timezone,
        }
    }
}

impl FromRef<UjianModuleState> for JwtConfig {
    fn from_ref(state: &UjianModuleState) -> Self {
        state.jwt_config.clone()
    }
}

impl FromRef<UjianModuleState> for SignalRHub {
    fn from_ref(state: &UjianModuleState) -> Self {
        state.signalr_hub.clone()
    }
}
