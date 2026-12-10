pub mod mysql_repository;
pub mod public_api;

use crate::domain::JadwalUjianRepository;
use axum::extract::FromRef;
use chrono_tz::Tz;
use mysql_repository::MySqlJadwalUjianRepository;
pub use public_api::JadwalUjianPublicApiImpl;
use sqlx::MySqlPool;
use std::sync::Arc;
use unpak_cbt_bank_soal_public_api::BankSoalApi;
use unpak_cbt_common::infrastructure::RedisCounterStore;
use unpak_cbt_common::presentation::auth::JwtConfig;

#[derive(Clone)]
pub struct JadwalUjianModuleState {
    pub pool: MySqlPool,
    pub repository: Arc<dyn JadwalUjianRepository>,
    pub bank_soal_api: Arc<dyn BankSoalApi>,
    pub counter_store: RedisCounterStore,
    pub jwt_config: JwtConfig,
    pub enable_trial: bool,
    pub id_bank_soal_trial: i32,
    pub timezone: Tz,
}

impl JadwalUjianModuleState {
    pub fn new(
        pool: MySqlPool,
        bank_soal_api: Arc<dyn BankSoalApi>,
        counter_store: RedisCounterStore,
        jwt_config: JwtConfig,
        enable_trial: bool,
        id_bank_soal_trial: i32,
        timezone: Tz,
    ) -> Self {
        let repository: Arc<dyn JadwalUjianRepository> =
            Arc::new(MySqlJadwalUjianRepository::new(pool.clone()));
        Self {
            pool,
            repository,
            bank_soal_api,
            counter_store,
            jwt_config,
            enable_trial,
            id_bank_soal_trial,
            timezone,
        }
    }
}

impl FromRef<JadwalUjianModuleState> for JwtConfig {
    fn from_ref(state: &JadwalUjianModuleState) -> Self {
        state.jwt_config.clone()
    }
}
