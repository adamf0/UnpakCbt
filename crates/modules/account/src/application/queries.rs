use crate::application::password::verify_password;
use crate::domain::{AccountErrors, AccountRepository};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, MySqlPool};
use std::sync::Arc;
use unpak_cbt_common::application::messaging::QueryHandler;
use unpak_cbt_common::application::pagination::{
    AllowSearchColumn, PagedList, PagingRequest, PagingValidationError, execute_paged_query,
    validate_paging_filters,
};
use unpak_cbt_common::domain::DomainResult;
use unpak_cbt_common::presentation::auth::{JwtConfig, generate_jwt_token};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AccountResponse {
    pub uuid: String,
    pub username: String,
    pub level: String,
    pub status: String,
}

// --- AuthenticationQuery ---

#[derive(Debug)]
pub struct AuthenticationQuery {
    pub username: String,
    pub password: String,
}

pub struct AuthenticationQueryHandler {
    repo: Arc<dyn AccountRepository>,
    jwt_config: JwtConfig,
}

impl AuthenticationQueryHandler {
    pub fn new(repo: Arc<dyn AccountRepository>, jwt_config: JwtConfig) -> Self {
        Self { repo, jwt_config }
    }
}

#[async_trait]
impl QueryHandler<AuthenticationQuery> for AuthenticationQueryHandler {
    type Response = String;

    async fn handle(&self, query: AuthenticationQuery) -> DomainResult<String> {
        let account = self
            .repo
            .find_by_username(&query.username)
            .await?
            .ok_or_else(AccountErrors::invalid_auth)?;

        // Security fix (ADR-004): reject non-active accounts on login.
        if account.status != "active" {
            return Err(AccountErrors::invalid_auth());
        }

        if !verify_password(&query.password, &account.password) {
            return Err(AccountErrors::invalid_auth());
        }

        generate_jwt_token(&self.jwt_config, &account.uuid.to_string(), &account.level)
    }
}

// --- GetAccountQuery ---

#[derive(Debug)]
pub struct GetAccountQuery {
    pub uuid: Uuid,
}

pub struct GetAccountQueryHandler {
    pool: MySqlPool,
}

impl GetAccountQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAccountQuery> for GetAccountQueryHandler {
    type Response = AccountResponse;

    async fn handle(&self, query: GetAccountQuery) -> DomainResult<AccountResponse> {
        let row = sqlx::query_as::<_, AccountResponse>(
            r"SELECT
                CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid,
                username,
                COALESCE(level, '') AS level,
                COALESCE(status, 'active') AS status
              FROM user
              WHERE uuid = ?",
        )
        .bind(query.uuid.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.ok_or_else(|| AccountErrors::not_found(query.uuid))
    }
}

// --- GetAllAccountQuery ---

#[derive(Debug)]
pub struct GetAllAccountQuery;

pub struct GetAllAccountQueryHandler {
    pool: MySqlPool,
}

impl GetAllAccountQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllAccountQuery> for GetAllAccountQueryHandler {
    type Response = Vec<AccountResponse>;

    async fn handle(&self, _query: GetAllAccountQuery) -> DomainResult<Vec<AccountResponse>> {
        let rows = sqlx::query_as::<_, AccountResponse>(
            r"SELECT
                CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid,
                username,
                COALESCE(level, '') AS level,
                COALESCE(status, 'active') AS status
              FROM user",
        )
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            return Err(AccountErrors::empty_data());
        }
        Ok(rows)
    }
}

// --- GetAllAccountWithPagingQuery ---

const ALLOW_SEARCH: &[AllowSearchColumn] = &[
    AllowSearchColumn {
        key: "username",
        sql_column: "user.username",
    },
    AllowSearchColumn {
        key: "level",
        sql_column: "user.level",
    },
    AllowSearchColumn {
        key: "status",
        sql_column: "user.status",
    },
];

#[derive(Debug)]
pub struct GetAllAccountWithPagingQuery {
    pub request: PagingRequest,
}

pub struct GetAllAccountWithPagingQueryHandler {
    pool: MySqlPool,
}

impl GetAllAccountWithPagingQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllAccountWithPagingQuery> for GetAllAccountWithPagingQueryHandler {
    type Response = PagedList<AccountResponse>;

    async fn handle(
        &self,
        query: GetAllAccountWithPagingQuery,
    ) -> DomainResult<PagedList<AccountResponse>> {
        if let Err(err) = validate_paging_filters(&query.request, ALLOW_SEARCH) {
            return Err(match err {
                PagingValidationError::InvalidPage => AccountErrors::invalid_page(),
                PagingValidationError::InvalidPageSize => AccountErrors::invalid_page_size(),
                PagingValidationError::InvalidSearchColumns(keys) => {
                    AccountErrors::invalid_search_registry(&keys.join(","))
                }
                PagingValidationError::InvalidSortColumns(keys) => {
                    AccountErrors::invalid_sort_registry(&keys.join(","))
                }
            });
        }

        let base_sql = r"SELECT
            CAST(NULLIF(user.uuid, '') AS CHAR(36)) AS uuid,
            user.username,
            COALESCE(user.level, '') AS level,
            COALESCE(user.status, 'active') AS status
          FROM user";

        execute_paged_query(
            &self.pool,
            base_sql,
            &query.request,
            ALLOW_SEARCH,
            "user.uuid ASC",
            AccountErrors::empty_data(),
        )
        .await
    }
}
