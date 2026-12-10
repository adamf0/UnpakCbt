use crate::domain::TemplateJawabanErrors;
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
pub struct TemplateJawabanResponse {
    pub uuid: String,
    pub uuid_template_soal: Option<String>,
    pub jawaban_text: Option<String>,
    pub jawaban_img: Option<String>,
}

#[derive(Debug)]
pub struct GetTemplateJawabanQuery {
    pub uuid: Uuid,
}

pub struct GetTemplateJawabanQueryHandler {
    pool: MySqlPool,
}

impl GetTemplateJawabanQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetTemplateJawabanQuery> for GetTemplateJawabanQueryHandler {
    type Response = TemplateJawabanResponse;

    async fn handle(
        &self,
        query: GetTemplateJawabanQuery,
    ) -> DomainResult<TemplateJawabanResponse> {
        let row = sqlx::query_as::<_, TemplateJawabanResponse>(
            r"SELECT
                CAST(NULLIF(tp.uuid, '') AS CHAR(36)) AS uuid,
                CAST(NULLIF(ts.uuid, '') AS CHAR(36)) AS uuid_template_soal,
                tp.jawaban_text AS jawaban_text,
                tp.jawaban_img AS jawaban_img
              FROM template_pilihan tp
              LEFT JOIN template_soal ts ON tp.id_template_soal = ts.id
              WHERE tp.uuid = ?",
        )
        .bind(query.uuid.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.ok_or_else(|| TemplateJawabanErrors::not_found(query.uuid))
    }
}

#[derive(Debug)]
pub struct GetAllTemplateJawabanQuery;

pub struct GetAllTemplateJawabanQueryHandler {
    pool: MySqlPool,
}

impl GetAllTemplateJawabanQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllTemplateJawabanQuery> for GetAllTemplateJawabanQueryHandler {
    type Response = Vec<TemplateJawabanResponse>;

    async fn handle(
        &self,
        _query: GetAllTemplateJawabanQuery,
    ) -> DomainResult<Vec<TemplateJawabanResponse>> {
        let rows = sqlx::query_as::<_, TemplateJawabanResponse>(
            r"SELECT
                CAST(NULLIF(tp.uuid, '') AS CHAR(36)) AS uuid,
                CAST(NULLIF(ts.uuid, '') AS CHAR(36)) AS uuid_template_soal,
                tp.jawaban_text AS jawaban_text,
                tp.jawaban_img AS jawaban_img
              FROM template_pilihan tp
              LEFT JOIN template_soal ts ON tp.id_template_soal = ts.id",
        )
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            return Err(TemplateJawabanErrors::empty_data());
        }
        Ok(rows)
    }
}

#[derive(Debug)]
pub struct GetAllTemplateJawabanByBankSoalQuery {
    pub bank_soal_uuid: Uuid,
}

pub struct GetAllTemplateJawabanByBankSoalQueryHandler {
    pool: MySqlPool,
}

impl GetAllTemplateJawabanByBankSoalQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllTemplateJawabanByBankSoalQuery>
    for GetAllTemplateJawabanByBankSoalQueryHandler
{
    type Response = Vec<TemplateJawabanResponse>;

    async fn handle(
        &self,
        query: GetAllTemplateJawabanByBankSoalQuery,
    ) -> DomainResult<Vec<TemplateJawabanResponse>> {
        let rows = sqlx::query_as::<_, TemplateJawabanResponse>(
            r"SELECT
                CAST(NULLIF(tp.uuid, '') AS CHAR(36)) AS uuid,
                CAST(NULLIF(ts.uuid, '') AS CHAR(36)) AS uuid_template_soal,
                tp.jawaban_text AS jawaban_text,
                tp.jawaban_img AS jawaban_img
              FROM template_pilihan tp
              LEFT JOIN template_soal ts ON tp.id_template_soal = ts.id
              LEFT JOIN bank_soal bs ON ts.id_bank_soal = bs.id
              WHERE bs.uuid = ?",
        )
        .bind(query.bank_soal_uuid.to_string())
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            return Err(TemplateJawabanErrors::empty_data());
        }
        Ok(rows)
    }
}

#[derive(Debug)]
pub struct GetAllTemplateJawabanByBankSoalV2Query {
    pub bank_soal_uuid: Uuid,
}

pub struct GetAllTemplateJawabanByBankSoalV2QueryHandler {
    pool: MySqlPool,
}

impl GetAllTemplateJawabanByBankSoalV2QueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllTemplateJawabanByBankSoalV2Query>
    for GetAllTemplateJawabanByBankSoalV2QueryHandler
{
    type Response = Vec<TemplateJawabanResponse>;

    async fn handle(
        &self,
        query: GetAllTemplateJawabanByBankSoalV2Query,
    ) -> DomainResult<Vec<TemplateJawabanResponse>> {
        let rows = sqlx::query_as::<_, TemplateJawabanResponse>(
            r"SELECT
                CAST(NULLIF(tp.uuid, '') AS CHAR(36)) AS uuid,
                CAST(NULLIF(ts.uuid, '') AS CHAR(36)) AS uuid_template_soal,
                tp.jawaban_text AS jawaban_text,
                tp.jawaban_img AS jawaban_img
              FROM template_pilihan tp
              LEFT JOIN template_soal ts ON tp.id_template_soal = ts.id
              LEFT JOIN bank_soal bs ON ts.id_bank_soal = bs.id
              WHERE bs.uuid = ?
                AND COALESCE(ts.state, '') != 'init'
                AND (
                    TRIM(COALESCE(ts.pertanyaan_text, '')) <> ''
                    OR TRIM(COALESCE(ts.pertanyaan_img, '')) <> ''
                )
              ORDER BY RAND()",
        )
        .bind(query.bank_soal_uuid.to_string())
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            return Err(TemplateJawabanErrors::empty_data());
        }
        Ok(rows)
    }
}

// Fixed C# SQL bug: map to `tp.jawaban_text` and `tp.jawaban_img` (not `template_soal.*`).
const ALLOW_SEARCH: &[AllowSearchColumn] = &[
    AllowSearchColumn {
        key: "jawaban_text",
        sql_column: "tp.jawaban_text",
    },
    AllowSearchColumn {
        key: "jawaban_img",
        sql_column: "tp.jawaban_img",
    },
];

#[derive(Debug)]
pub struct GetAllTemplateJawabanWithPagingQuery {
    pub request: PagingRequest,
}

pub struct GetAllTemplateJawabanWithPagingQueryHandler {
    pool: MySqlPool,
}

impl GetAllTemplateJawabanWithPagingQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllTemplateJawabanWithPagingQuery>
    for GetAllTemplateJawabanWithPagingQueryHandler
{
    type Response = PagedList<TemplateJawabanResponse>;

    async fn handle(
        &self,
        query: GetAllTemplateJawabanWithPagingQuery,
    ) -> DomainResult<PagedList<TemplateJawabanResponse>> {
        if let Err(err) = validate_paging_filters(&query.request, ALLOW_SEARCH) {
            return Err(match err {
                PagingValidationError::InvalidPage => TemplateJawabanErrors::invalid_page(),
                PagingValidationError::InvalidPageSize => {
                    TemplateJawabanErrors::invalid_page_size()
                }
                PagingValidationError::InvalidSearchColumns(keys) => {
                    TemplateJawabanErrors::invalid_search_registry(&keys.join(","))
                }
                PagingValidationError::InvalidSortColumns(keys) => {
                    TemplateJawabanErrors::invalid_sort_registry(&keys.join(","))
                }
            });
        }

        let base_sql = r"SELECT
            CAST(NULLIF(tp.uuid, '') AS CHAR(36)) AS uuid,
            CAST(NULLIF(ts.uuid, '') AS CHAR(36)) AS uuid_template_soal,
            tp.jawaban_text AS jawaban_text,
            tp.jawaban_img AS jawaban_img
          FROM template_pilihan tp
          LEFT JOIN template_soal ts ON tp.id_template_soal = ts.id";

        execute_paged_query(
            &self.pool,
            base_sql,
            &query.request,
            ALLOW_SEARCH,
            "tp.uuid ASC",
            TemplateJawabanErrors::empty_data(),
        )
        .await
    }
}
