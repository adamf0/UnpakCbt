pub mod mysql_repository;
pub mod public_api;

use crate::domain::TemplateJawabanRepository;
use axum::extract::FromRef;
use mysql_repository::MySqlTemplateJawabanRepository;
pub use public_api::TemplateJawabanPublicApiImpl;
use sqlx::MySqlPool;
use std::sync::Arc;
use unpak_cbt_common::presentation::FileProvider;
use unpak_cbt_common::presentation::auth::JwtConfig;
use unpak_cbt_template_pertanyaan_public_api::TemplatePertanyaanApi;

#[derive(Clone)]
pub struct TemplateJawabanModuleState {
    pub pool: MySqlPool,
    pub repository: Arc<dyn TemplateJawabanRepository>,
    pub template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi>,
    pub file_provider: FileProvider,
    pub jwt_config: JwtConfig,
}

impl TemplateJawabanModuleState {
    pub fn new(
        pool: MySqlPool,
        template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi>,
        file_provider: FileProvider,
        jwt_config: JwtConfig,
    ) -> Self {
        let repository: Arc<dyn TemplateJawabanRepository> =
            Arc::new(MySqlTemplateJawabanRepository::new(pool.clone()));
        Self {
            pool,
            repository,
            template_pertanyaan_api,
            file_provider,
            jwt_config,
        }
    }
}

impl FromRef<TemplateJawabanModuleState> for JwtConfig {
    fn from_ref(state: &TemplateJawabanModuleState) -> Self {
        state.jwt_config.clone()
    }
}
