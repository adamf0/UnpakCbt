use axum::extract::FromRef;
use sqlx::MySqlPool;
use unpak_cbt_common::presentation::auth::JwtConfig;

#[derive(Clone)]
pub struct LaporanModuleState {
    pub pool: MySqlPool,
    pub jwt_config: JwtConfig,
}

impl LaporanModuleState {
    pub fn new(pool: MySqlPool, jwt_config: JwtConfig) -> Self {
        Self { pool, jwt_config }
    }
}

impl FromRef<LaporanModuleState> for JwtConfig {
    fn from_ref(state: &LaporanModuleState) -> Self {
        state.jwt_config.clone()
    }
}
