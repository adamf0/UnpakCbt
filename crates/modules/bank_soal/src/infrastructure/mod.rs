pub mod mysql_repository;
pub mod public_api;

use crate::domain::BankSoalRepository;
use axum::extract::FromRef;
use mysql_repository::MySqlBankSoalRepository;
pub use public_api::BankSoalPublicApiImpl;
use sqlx::MySqlPool;
use std::sync::Arc;
use unpak_cbt_common::presentation::auth::JwtConfig;
use unpak_cbt_jadwal_ujian_public_api::JadwalUjianApi;

#[derive(Clone)]
pub struct BankSoalModuleState {
    pub pool: MySqlPool,
    pub repository: Arc<dyn BankSoalRepository>,
    pub jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
    pub jwt_config: JwtConfig,
}

impl BankSoalModuleState {
    pub fn new(
        pool: MySqlPool,
        jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
        jwt_config: JwtConfig,
    ) -> Self {
        let repository: Arc<dyn BankSoalRepository> =
            Arc::new(MySqlBankSoalRepository::new(pool.clone()));
        Self {
            pool,
            repository,
            jadwal_ujian_api,
            jwt_config,
        }
    }
}

impl FromRef<BankSoalModuleState> for JwtConfig {
    fn from_ref(state: &BankSoalModuleState) -> Self {
        state.jwt_config.clone()
    }
}
