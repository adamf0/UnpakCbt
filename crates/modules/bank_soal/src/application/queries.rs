use crate::domain::BankSoalErrors;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, MySqlPool};
use unpak_cbt_common::application::messaging::QueryHandler;
use unpak_cbt_common::application::pagination::{
    AllowSearchColumn, PagedList, PagingRequest, PagingValidationError, execute_paged_query,
    validate_paging_filters,
};
use unpak_cbt_common::domain::DomainResult;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BankSoalResponse {
    pub uuid: String,
    pub judul: String,
    pub rule: Option<String>,
    pub status: Option<String>,
    pub jadwal_terhubung: i64,
    pub disabled: i32,
}

#[derive(Debug)]
pub struct GetBankSoalQuery {
    pub uuid: Uuid,
}

pub struct GetBankSoalQueryHandler {
    pool: MySqlPool,
}

impl GetBankSoalQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetBankSoalQuery> for GetBankSoalQueryHandler {
    type Response = BankSoalResponse;

    async fn handle(&self, query: GetBankSoalQuery) -> DomainResult<BankSoalResponse> {
        let row = sqlx::query_as::<_, BankSoalResponse>(
            r"SELECT
                CAST(NULLIF(bank_soal.uuid, '') AS CHAR(36)) AS uuid,
                bank_soal.judul AS judul,
                bank_soal.rule AS rule,
                bank_soal.status AS status,
                CAST((SELECT COUNT(*) FROM jadwal_ujian WHERE jadwal_ujian.id_bank_soal = bank_soal.id) AS SIGNED) AS jadwal_terhubung,
                COALESCE(bank_soal.disabled, 0) AS disabled
              FROM bank_soal
              WHERE bank_soal.uuid = ?",
        )
        .bind(query.uuid.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.ok_or_else(|| BankSoalErrors::not_found(query.uuid))
    }
}

#[derive(Debug)]
pub struct GetAllBankSoalQuery;

pub struct GetAllBankSoalQueryHandler {
    pool: MySqlPool,
}

impl GetAllBankSoalQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllBankSoalQuery> for GetAllBankSoalQueryHandler {
    type Response = Vec<BankSoalResponse>;

    async fn handle(&self, _query: GetAllBankSoalQuery) -> DomainResult<Vec<BankSoalResponse>> {
        let rows = sqlx::query_as::<_, BankSoalResponse>(
            r"SELECT
                CAST(NULLIF(bank_soal.uuid, '') AS CHAR(36)) AS uuid,
                bank_soal.judul AS judul,
                bank_soal.rule AS rule,
                bank_soal.status AS status,
                CAST((SELECT COUNT(*) FROM jadwal_ujian WHERE jadwal_ujian.id_bank_soal = bank_soal.id) AS SIGNED) AS jadwal_terhubung,
                COALESCE(bank_soal.disabled, 0) AS disabled
              FROM bank_soal
              ORDER BY bank_soal.id DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            return Err(BankSoalErrors::empty_data());
        }
        Ok(rows)
    }
}

const ALLOW_SEARCH: &[AllowSearchColumn] = &[
    AllowSearchColumn {
        key: "judul",
        sql_column: "bank_soal.judul",
    },
    AllowSearchColumn {
        key: "rule",
        sql_column: "bank_soal.rule",
    },
    AllowSearchColumn {
        key: "status",
        sql_column: "bank_soal.status",
    },
];

#[derive(Debug)]
pub struct GetAllBankSoalWithPagingQuery {
    pub request: PagingRequest,
}

pub struct GetAllBankSoalWithPagingQueryHandler {
    pool: MySqlPool,
}

impl GetAllBankSoalWithPagingQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllBankSoalWithPagingQuery> for GetAllBankSoalWithPagingQueryHandler {
    type Response = PagedList<BankSoalResponse>;

    async fn handle(
        &self,
        query: GetAllBankSoalWithPagingQuery,
    ) -> DomainResult<PagedList<BankSoalResponse>> {
        if let Err(err) = validate_paging_filters(&query.request, ALLOW_SEARCH) {
            return Err(match err {
                PagingValidationError::InvalidPage => BankSoalErrors::invalid_page(),
                PagingValidationError::InvalidPageSize => BankSoalErrors::invalid_page_size(),
                PagingValidationError::InvalidSearchColumns(keys) => {
                    BankSoalErrors::invalid_search_registry(&keys.join(","))
                }
                PagingValidationError::InvalidSortColumns(keys) => {
                    BankSoalErrors::invalid_sort_registry(&keys.join(","))
                }
            });
        }

        let base_sql = r"SELECT
            CAST(NULLIF(bank_soal.uuid, '') AS CHAR(36)) AS uuid,
            bank_soal.judul AS judul,
            bank_soal.rule AS rule,
            bank_soal.status AS status,
            CAST((SELECT COUNT(*) FROM jadwal_ujian WHERE jadwal_ujian.id_bank_soal = bank_soal.id) AS SIGNED) AS jadwal_terhubung,
            COALESCE(bank_soal.disabled, 0) AS disabled
          FROM bank_soal";

        execute_paged_query(
            &self.pool,
            base_sql,
            &query.request,
            ALLOW_SEARCH,
            "bank_soal.uuid ASC",
            BankSoalErrors::empty_data(),
        )
        .await
    }
}
