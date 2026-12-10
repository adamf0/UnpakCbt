pub mod mysql_repository;

use crate::domain::AccountRepository;
use axum::extract::FromRef;
use mysql_repository::MySqlAccountRepository;
use sqlx::MySqlPool;
use std::sync::Arc;
use unpak_cbt_common::presentation::auth::JwtConfig;

#[derive(Clone)]
pub struct AccountModuleState {
    pub pool: MySqlPool,
    pub repository: Arc<dyn AccountRepository>,
    pub jwt_config: JwtConfig,
    pub hash_passwords: bool,
}

impl AccountModuleState {
    pub fn new(pool: MySqlPool, jwt_config: JwtConfig, hash_passwords: bool) -> Self {
        let repository: Arc<dyn AccountRepository> =
            Arc::new(MySqlAccountRepository::new(pool.clone()));
        Self {
            pool,
            repository,
            jwt_config,
            hash_passwords,
        }
    }
}

impl FromRef<AccountModuleState> for JwtConfig {
    fn from_ref(state: &AccountModuleState) -> Self {
        state.jwt_config.clone()
    }
}
