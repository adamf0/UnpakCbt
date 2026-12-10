use crate::domain::TemplatePertanyaanErrors;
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
pub struct TemplatePertanyaanResponse {
    pub uuid: String,
    pub uuid_bank_soal: Option<String>,
    pub tipe: String,
    pub pertanyaan: Option<String>,
    pub gambar: Option<String>,
    pub uuid_jawaban_benar: Option<String>,
    pub bobot: Option<String>,
    pub state: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TemplatePertanyaanResponseV2 {
    pub uuid: String,
    pub uuid_bank_soal: Option<String>,
    pub tipe: String,
    pub pertanyaan: Option<String>,
    pub gambar: Option<String>,
    pub bobot: Option<String>,
    pub state: Option<String>,
}

#[derive(Debug)]
pub struct GetTemplatePertanyaanQuery {
    pub uuid: Uuid,
}

pub struct GetTemplatePertanyaanQueryHandler {
    pool: MySqlPool,
}

impl GetTemplatePertanyaanQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetTemplatePertanyaanQuery> for GetTemplatePertanyaanQueryHandler {
    type Response = TemplatePertanyaanResponse;

    async fn handle(
        &self,
        query: GetTemplatePertanyaanQuery,
    ) -> DomainResult<TemplatePertanyaanResponse> {
        let row = sqlx::query_as::<_, TemplatePertanyaanResponse>(
            r"SELECT
                CAST(NULLIF(ts.uuid, '') AS CHAR(36)) AS uuid,
                CAST(NULLIF(bs.uuid, '') AS CHAR(36)) AS uuid_bank_soal,
                ts.tipe AS tipe,
                ts.pertanyaan_text AS pertanyaan,
                ts.pertanyaan_img AS gambar,
                CAST(NULLIF(tp.uuid, '') AS CHAR(36)) AS uuid_jawaban_benar,
                CAST(ts.bobot AS CHAR) AS bobot,
                ts.state AS state
              FROM template_soal ts
              LEFT JOIN bank_soal bs ON ts.id_bank_soal = bs.id
              LEFT JOIN template_pilihan tp ON ts.jawaban_benar = tp.id
              WHERE ts.uuid = ?",
        )
        .bind(query.uuid.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.ok_or_else(|| TemplatePertanyaanErrors::not_found(query.uuid))
    }
}

#[derive(Debug)]
pub struct GetAllTemplatePertanyaanQuery;

pub struct GetAllTemplatePertanyaanQueryHandler {
    pool: MySqlPool,
}

impl GetAllTemplatePertanyaanQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllTemplatePertanyaanQuery> for GetAllTemplatePertanyaanQueryHandler {
    type Response = Vec<TemplatePertanyaanResponse>;

    async fn handle(
        &self,
        _query: GetAllTemplatePertanyaanQuery,
    ) -> DomainResult<Vec<TemplatePertanyaanResponse>> {
        let rows = sqlx::query_as::<_, TemplatePertanyaanResponse>(
            r"SELECT
                CAST(NULLIF(ts.uuid, '') AS CHAR(36)) AS uuid,
                CAST(NULLIF(bs.uuid, '') AS CHAR(36)) AS uuid_bank_soal,
                ts.tipe AS tipe,
                ts.pertanyaan_text AS pertanyaan,
                ts.pertanyaan_img AS gambar,
                CAST(NULLIF(tp.uuid, '') AS CHAR(36)) AS uuid_jawaban_benar,
                CAST(ts.bobot AS CHAR) AS bobot,
                ts.state AS state
              FROM template_soal ts
              LEFT JOIN bank_soal bs ON ts.id_bank_soal = bs.id
              LEFT JOIN template_pilihan tp ON ts.jawaban_benar = tp.id",
        )
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            return Err(TemplatePertanyaanErrors::empty_data());
        }
        Ok(rows)
    }
}

#[derive(Debug)]
pub struct GetAllTemplatePertanyaanByBankSoalQuery {
    pub bank_soal_uuid: Uuid,
}

pub struct GetAllTemplatePertanyaanByBankSoalQueryHandler {
    pool: MySqlPool,
}

impl GetAllTemplatePertanyaanByBankSoalQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllTemplatePertanyaanByBankSoalQuery>
    for GetAllTemplatePertanyaanByBankSoalQueryHandler
{
    type Response = Vec<TemplatePertanyaanResponse>;

    async fn handle(
        &self,
        query: GetAllTemplatePertanyaanByBankSoalQuery,
    ) -> DomainResult<Vec<TemplatePertanyaanResponse>> {
        let rows = sqlx::query_as::<_, TemplatePertanyaanResponse>(
            r"SELECT
                CAST(NULLIF(ts.uuid, '') AS CHAR(36)) AS uuid,
                CAST(NULLIF(bs.uuid, '') AS CHAR(36)) AS uuid_bank_soal,
                ts.tipe AS tipe,
                ts.pertanyaan_text AS pertanyaan,
                ts.pertanyaan_img AS gambar,
                CAST(NULLIF(tp.uuid, '') AS CHAR(36)) AS uuid_jawaban_benar,
                CAST(ts.bobot AS CHAR) AS bobot,
                ts.state AS state
              FROM template_soal ts
              LEFT JOIN bank_soal bs ON ts.id_bank_soal = bs.id
              LEFT JOIN template_pilihan tp ON ts.jawaban_benar = tp.id
              WHERE bs.uuid = ?
              ORDER BY ts.id ASC",
        )
        .bind(query.bank_soal_uuid.to_string())
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            return Err(TemplatePertanyaanErrors::empty_data());
        }
        Ok(rows)
    }
}

#[derive(Debug)]
pub struct GetAllTemplatePertanyaanByBankSoalV2Query {
    pub bank_soal_uuid: Uuid,
}

pub struct GetAllTemplatePertanyaanByBankSoalV2QueryHandler {
    pool: MySqlPool,
}

impl GetAllTemplatePertanyaanByBankSoalV2QueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllTemplatePertanyaanByBankSoalV2Query>
    for GetAllTemplatePertanyaanByBankSoalV2QueryHandler
{
    type Response = Vec<TemplatePertanyaanResponseV2>;

    async fn handle(
        &self,
        query: GetAllTemplatePertanyaanByBankSoalV2Query,
    ) -> DomainResult<Vec<TemplatePertanyaanResponseV2>> {
        // Fixed C# SQL bug: COALESCE handles NULL state and rejects empty/whitespace-only text & img.
        let rows = sqlx::query_as::<_, TemplatePertanyaanResponseV2>(
            r"SELECT
                CAST(NULLIF(ts.uuid, '') AS CHAR(36)) AS uuid,
                CAST(NULLIF(bs.uuid, '') AS CHAR(36)) AS uuid_bank_soal,
                ts.tipe AS tipe,
                ts.pertanyaan_text AS pertanyaan,
                ts.pertanyaan_img AS gambar,
                CAST(ts.bobot AS CHAR) AS bobot,
                ts.state AS state
              FROM template_soal ts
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
            return Err(TemplatePertanyaanErrors::empty_data());
        }
        Ok(rows)
    }
}

// Fixed C# SQL bug: use aliased `ts.pertanyaan_text`, `ts.tipe`, `ts.state` instead of `template_soal.pertanyaan`.
const ALLOW_SEARCH: &[AllowSearchColumn] = &[
    AllowSearchColumn {
        key: "pertanyaan",
        sql_column: "ts.pertanyaan_text",
    },
    AllowSearchColumn {
        key: "tipe",
        sql_column: "ts.tipe",
    },
    AllowSearchColumn {
        key: "state",
        sql_column: "ts.state",
    },
];

#[derive(Debug)]
pub struct GetAllTemplatePertanyaanWithPagingQuery {
    pub request: PagingRequest,
}

pub struct GetAllTemplatePertanyaanWithPagingQueryHandler {
    pool: MySqlPool,
}

impl GetAllTemplatePertanyaanWithPagingQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllTemplatePertanyaanWithPagingQuery>
    for GetAllTemplatePertanyaanWithPagingQueryHandler
{
    type Response = PagedList<TemplatePertanyaanResponse>;

    async fn handle(
        &self,
        query: GetAllTemplatePertanyaanWithPagingQuery,
    ) -> DomainResult<PagedList<TemplatePertanyaanResponse>> {
        if let Err(err) = validate_paging_filters(&query.request, ALLOW_SEARCH) {
            return Err(match err {
                PagingValidationError::InvalidPage => TemplatePertanyaanErrors::invalid_page(),
                PagingValidationError::InvalidPageSize => {
                    TemplatePertanyaanErrors::invalid_page_size()
                }
                PagingValidationError::InvalidSearchColumns(keys) => {
                    TemplatePertanyaanErrors::invalid_search_registry(&keys.join(","))
                }
                PagingValidationError::InvalidSortColumns(keys) => {
                    TemplatePertanyaanErrors::invalid_sort_registry(&keys.join(","))
                }
            });
        }

        let base_sql = r"SELECT
            CAST(NULLIF(ts.uuid, '') AS CHAR(36)) AS uuid,
            CAST(NULLIF(bs.uuid, '') AS CHAR(36)) AS uuid_bank_soal,
            ts.tipe AS tipe,
            ts.pertanyaan_text AS pertanyaan,
            ts.pertanyaan_img AS gambar,
            CAST(NULLIF(tp.uuid, '') AS CHAR(36)) AS uuid_jawaban_benar,
            CAST(ts.bobot AS CHAR) AS bobot,
            ts.state AS state
          FROM template_soal ts
          LEFT JOIN bank_soal bs ON ts.id_bank_soal = bs.id
          LEFT JOIN template_pilihan tp ON ts.jawaban_benar = tp.id";

        execute_paged_query(
            &self.pool,
            base_sql,
            &query.request,
            ALLOW_SEARCH,
            "ts.uuid ASC",
            TemplatePertanyaanErrors::empty_data(),
        )
        .await
    }
}
