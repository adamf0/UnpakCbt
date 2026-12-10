pub mod mysql_repository;
pub mod public_api;

use crate::domain::TemplatePertanyaanRepository;
use axum::extract::FromRef;
use mysql_repository::MySqlTemplatePertanyaanRepository;
pub use public_api::TemplatePertanyaanPublicApiImpl;
use sqlx::MySqlPool;
use std::sync::Arc;
use unpak_cbt_bank_soal_public_api::BankSoalApi;
use unpak_cbt_common::presentation::FileProvider;
use unpak_cbt_common::presentation::auth::JwtConfig;
use unpak_cbt_template_jawaban_public_api::TemplateJawabanApi;

#[derive(Clone)]
pub struct TemplatePertanyaanModuleState {
    pub pool: MySqlPool,
    pub repository: Arc<dyn TemplatePertanyaanRepository>,
    pub bank_soal_api: Arc<dyn BankSoalApi>,
    pub template_jawaban_api: Arc<dyn TemplateJawabanApi>,
    pub file_provider: FileProvider,
    pub jwt_config: JwtConfig,
}

impl TemplatePertanyaanModuleState {
    pub fn new(
        pool: MySqlPool,
        bank_soal_api: Arc<dyn BankSoalApi>,
        template_jawaban_api: Arc<dyn TemplateJawabanApi>,
        file_provider: FileProvider,
        jwt_config: JwtConfig,
    ) -> Self {
        let repository: Arc<dyn TemplatePertanyaanRepository> =
            Arc::new(MySqlTemplatePertanyaanRepository::new(pool.clone()));
        Self {
            pool,
            repository,
            bank_soal_api,
            template_jawaban_api,
            file_provider,
            jwt_config,
        }
    }
}

impl FromRef<TemplatePertanyaanModuleState> for JwtConfig {
    fn from_ref(state: &TemplatePertanyaanModuleState) -> Self {
        state.jwt_config.clone()
    }
}
