use crate::domain::JadwalUjianErrors;
use async_trait::async_trait;
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, MySqlPool};
use unpak_cbt_common::application::messaging::QueryHandler;
use unpak_cbt_common::application::pagination::{
    AllowSearchColumn, PagedList, PagingRequest, PagingValidationError, execute_paged_query,
    validate_paging_filters,
};
use unpak_cbt_common::domain::DomainResult;
use unpak_cbt_common::infrastructure::{now_in_tz, today_in_tz};
use utoipa::ToSchema;
use uuid::Uuid;

/// Preserves exact C# camelCase wire JSON contract (including `"kouta"` spelling).
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct JadwalUjianResponse {
    pub uuid: String,
    pub deskripsi: Option<String>,
    pub kouta: Option<String>,
    pub sisa_kuota: Option<String>,
    pub tanggal: String,
    pub jam_mulai: String,
    pub jam_akhir: String,
    pub uuid_bank_soal: Option<String>,
    pub uuid_bank_soal_trial: Option<String>,
}

/// Preserves exact C# wire JSON contract (`"kouta"`), with SQL alias fixed so `kouta` is populated.
#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct JadwalUjianActiveResponse {
    pub deskripsi: Option<String>,
    pub kouta: Option<String>,
    pub total_join: String,
    pub tanggal: String,
    pub jam_mulai: String,
    pub jam_akhir: String,
    pub status_ujian: String,
}

#[derive(Debug)]
pub struct GetJadwalUjianQuery {
    pub uuid: Uuid,
}

pub struct GetJadwalUjianQueryHandler {
    pool: MySqlPool,
    enable_trial: bool,
    id_bank_soal_trial: i32,
}

impl GetJadwalUjianQueryHandler {
    pub fn new(pool: MySqlPool, enable_trial: bool, id_bank_soal_trial: i32) -> Self {
        Self {
            pool,
            enable_trial,
            id_bank_soal_trial,
        }
    }
}

#[async_trait]
impl QueryHandler<GetJadwalUjianQuery> for GetJadwalUjianQueryHandler {
    type Response = JadwalUjianResponse;

    async fn handle(&self, query: GetJadwalUjianQuery) -> DomainResult<JadwalUjianResponse> {
        let row = if self.enable_trial {
            sqlx::query_as::<_, JadwalUjianResponse>(
                r"SELECT
                    CAST(NULLIF(ju.uuid, '') AS CHAR(36)) AS uuid,
                    ju.deskripsi AS deskripsi,
                    CAST(ju.kuota AS CHAR) AS kouta,
                    NULL AS sisa_kuota,
                    ju.tanggal AS tanggal,
                    ju.jam_mulai_ujian AS jam_mulai,
                    ju.jam_akhir_ujian AS jam_akhir,
                    CAST(NULLIF(bs.uuid, '') AS CHAR(36)) AS uuid_bank_soal,
                    (SELECT CAST(NULLIF(bank_soal.uuid, '') AS CHAR(36)) FROM bank_soal WHERE bank_soal.id = ? LIMIT 1) AS uuid_bank_soal_trial
                  FROM jadwal_ujian ju
                  LEFT JOIN bank_soal bs ON ju.id_bank_soal = bs.id
                  WHERE ju.uuid = ?",
            )
            .bind(self.id_bank_soal_trial)
            .bind(query.uuid.to_string())
            .fetch_optional(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, JadwalUjianResponse>(
                r"SELECT
                    CAST(NULLIF(ju.uuid, '') AS CHAR(36)) AS uuid,
                    ju.deskripsi AS deskripsi,
                    CAST(ju.kuota AS CHAR) AS kouta,
                    NULL AS sisa_kuota,
                    ju.tanggal AS tanggal,
                    ju.jam_mulai_ujian AS jam_mulai,
                    ju.jam_akhir_ujian AS jam_akhir,
                    CAST(NULLIF(bs.uuid, '') AS CHAR(36)) AS uuid_bank_soal,
                    NULL AS uuid_bank_soal_trial
                  FROM jadwal_ujian ju
                  LEFT JOIN bank_soal bs ON ju.id_bank_soal = bs.id
                  WHERE ju.uuid = ?",
            )
            .bind(query.uuid.to_string())
            .fetch_optional(&self.pool)
            .await?
        };

        row.ok_or_else(|| JadwalUjianErrors::not_found(query.uuid))
    }
}

#[derive(Debug)]
pub struct GetAllJadwalUjianQuery;

pub struct GetAllJadwalUjianQueryHandler {
    pool: MySqlPool,
}

impl GetAllJadwalUjianQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllJadwalUjianQuery> for GetAllJadwalUjianQueryHandler {
    type Response = Vec<JadwalUjianResponse>;

    async fn handle(
        &self,
        _query: GetAllJadwalUjianQuery,
    ) -> DomainResult<Vec<JadwalUjianResponse>> {
        // Fixed C# sisa_kuota calculation: excludes cancelled exams and keeps -1 for unlimited quota.
        let rows = sqlx::query_as::<_, JadwalUjianResponse>(
            r"SELECT
                CAST(NULLIF(ju.uuid, '') AS CHAR(36)) AS uuid,
                ju.deskripsi AS deskripsi,
                CAST(ju.kuota AS CHAR) AS kouta,
                CASE
                    WHEN ju.kuota = -1 THEN '-1'
                    ELSE CAST(GREATEST(ju.kuota - (SELECT COUNT(*) FROM ujian u WHERE u.id_jadwal_ujian = ju.id AND u.status != 'cancel'), 0) AS CHAR)
                END AS sisa_kuota,
                ju.tanggal AS tanggal,
                ju.jam_mulai_ujian AS jam_mulai,
                ju.jam_akhir_ujian AS jam_akhir,
                CAST(NULLIF(bs.uuid, '') AS CHAR(36)) AS uuid_bank_soal,
                NULL AS uuid_bank_soal_trial
              FROM jadwal_ujian ju
              LEFT JOIN bank_soal bs ON ju.id_bank_soal = bs.id
              ORDER BY ju.tanggal DESC, ju.jam_mulai_ujian ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            return Err(JadwalUjianErrors::empty_data());
        }
        Ok(rows)
    }
}

#[derive(Debug)]
pub struct GetActiveJadwalUjianQuery;

pub struct GetActiveJadwalUjianQueryHandler {
    pool: MySqlPool,
    timezone: Tz,
}

impl GetActiveJadwalUjianQueryHandler {
    pub fn new(pool: MySqlPool, timezone: Tz) -> Self {
        Self { pool, timezone }
    }
}

#[async_trait]
impl QueryHandler<GetActiveJadwalUjianQuery> for GetActiveJadwalUjianQueryHandler {
    type Response = Vec<JadwalUjianActiveResponse>;

    async fn handle(
        &self,
        _query: GetActiveJadwalUjianQuery,
    ) -> DomainResult<Vec<JadwalUjianActiveResponse>> {
        // Fixed C# bugs:
        // 1. Uses WIB timezone date/time rather than ambiguous DB server NOW()/CURDATE().
        // 2. Single-quoted SQL string literals (ANSI_QUOTES safe).
        // 3. Aliases `AS kouta` (was `AS Kuota` in C#, which left `Kouta` null).
        let today = today_in_tz(self.timezone).format("%Y-%m-%d").to_string();
        let now_str = now_in_tz(self.timezone)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string();

        let rows = sqlx::query_as::<_, JadwalUjianActiveResponse>(
            r"SELECT
                ju.deskripsi AS deskripsi,
                CAST(ju.kuota AS CHAR) AS kouta,
                CAST((SELECT COUNT(*) FROM ujian u WHERE u.id_jadwal_ujian = ju.id AND u.status != 'cancel') AS CHAR) AS total_join,
                ju.tanggal AS tanggal,
                ju.jam_mulai_ujian AS jam_mulai,
                ju.jam_akhir_ujian AS jam_akhir,
                CASE
                    WHEN CAST(? AS DATETIME) BETWEEN TIMESTAMP(ju.tanggal, ju.jam_mulai_ujian) AND TIMESTAMP(ju.tanggal, ju.jam_akhir_ujian) THEN 'ongoing'
                    WHEN CAST(? AS DATETIME) < TIMESTAMP(ju.tanggal, ju.jam_mulai_ujian) THEN 'not started'
                    WHEN CAST(? AS DATETIME) > TIMESTAMP(ju.tanggal, ju.jam_akhir_ujian) THEN 'expired'
                    ELSE 'unknown'
                END AS status_ujian
              FROM jadwal_ujian ju
              LEFT JOIN bank_soal bs ON ju.id_bank_soal = bs.id
              WHERE ju.tanggal = ?",
        )
        .bind(&now_str)
        .bind(&now_str)
        .bind(&now_str)
        .bind(&today)
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            return Err(JadwalUjianErrors::not_found_active());
        }
        Ok(rows)
    }
}

// Fixed C# SQL bug: alias `ju.tanggal` and `ju.deskripsi` instead of unaliased `jadwal_ujian.*`,
// and remove trailing ORDER BY from base SQL so WHERE and ORDER BY compose cleanly.
const ALLOW_SEARCH: &[AllowSearchColumn] = &[
    AllowSearchColumn {
        key: "tanggal",
        sql_column: "ju.tanggal",
    },
    AllowSearchColumn {
        key: "deskripsi",
        sql_column: "ju.deskripsi",
    },
];

#[derive(Debug)]
pub struct GetAllJadwalUjianWithPagingQuery {
    pub request: PagingRequest,
}

pub struct GetAllJadwalUjianWithPagingQueryHandler {
    pool: MySqlPool,
}

impl GetAllJadwalUjianWithPagingQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllJadwalUjianWithPagingQuery> for GetAllJadwalUjianWithPagingQueryHandler {
    type Response = PagedList<JadwalUjianResponse>;

    async fn handle(
        &self,
        query: GetAllJadwalUjianWithPagingQuery,
    ) -> DomainResult<PagedList<JadwalUjianResponse>> {
        if let Err(err) = validate_paging_filters(&query.request, ALLOW_SEARCH) {
            return Err(match err {
                PagingValidationError::InvalidPage => JadwalUjianErrors::invalid_page(),
                PagingValidationError::InvalidPageSize => JadwalUjianErrors::invalid_page_size(),
                PagingValidationError::InvalidSearchColumns(keys) => {
                    JadwalUjianErrors::invalid_search_registry(&keys.join(","))
                }
                PagingValidationError::InvalidSortColumns(keys) => {
                    JadwalUjianErrors::invalid_sort_registry(&keys.join(","))
                }
            });
        }

        let base_sql = r"SELECT
            CAST(NULLIF(ju.uuid, '') AS CHAR(36)) AS uuid,
            ju.deskripsi AS deskripsi,
            CAST(ju.kuota AS CHAR) AS kouta,
            NULL AS sisa_kuota,
            ju.tanggal AS tanggal,
            ju.jam_mulai_ujian AS jam_mulai,
            ju.jam_akhir_ujian AS jam_akhir,
            CAST(NULLIF(bs.uuid, '') AS CHAR(36)) AS uuid_bank_soal,
            NULL AS uuid_bank_soal_trial
          FROM jadwal_ujian ju
          LEFT JOIN bank_soal bs ON ju.id_bank_soal = bs.id";

        execute_paged_query(
            &self.pool,
            base_sql,
            &query.request,
            ALLOW_SEARCH,
            "ju.tanggal DESC, ju.jam_mulai_ujian ASC",
            JadwalUjianErrors::empty_data(),
        )
        .await
    }
}
