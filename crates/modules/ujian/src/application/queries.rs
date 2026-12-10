use crate::domain::UjianErrors;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, MySqlPool};
use unpak_cbt_common::application::messaging::QueryHandler;
use unpak_cbt_common::domain::DomainResult;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UjianResponse {
    pub uuid: String,
    pub no_reg: String,
    pub uuid_jadwal_ujian: String,
    pub status: String,
    pub free_trial: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UjianDetailResponse {
    pub uuid: String,
    pub no_reg: String,
    pub uuid_jadwal_ujian: String,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CbtResponse {
    pub uuid: String,
    pub uuid_ujian: Option<String>,
    pub uuid_template_pertanyaan: Option<String>,
    pub pertanyaan_text: Option<String>,
    pub pertanyaan_img: Option<String>,
    pub uuid_template_pilihan: Option<String>,
    pub jawaban_text: Option<String>,
    pub jawaban_img: Option<String>,
    pub tipe: Option<String>,
    pub trial: Option<String>,
    pub uuid_jadwal_ujian: Option<String>,
    pub uuid_bank_soal: Option<String>,
}

#[derive(Debug)]
pub struct GetUjianQuery {
    pub uuid: Uuid,
    pub no_reg: String,
}

pub struct GetUjianQueryHandler {
    pool: MySqlPool,
    enable_trial: bool,
}

impl GetUjianQueryHandler {
    pub fn new(pool: MySqlPool, enable_trial: bool) -> Self {
        Self { pool, enable_trial }
    }
}

#[async_trait]
impl QueryHandler<GetUjianQuery> for GetUjianQueryHandler {
    type Response = UjianResponse;

    async fn handle(&self, query: GetUjianQuery) -> DomainResult<UjianResponse> {
        let row = if self.enable_trial {
            sqlx::query_as::<_, UjianResponse>(
                r"SELECT
                    CAST(NULLIF(ujian.uuid, '') AS CHAR(36)) AS uuid,
                    ujian.no_reg AS no_reg,
                    CAST(NULLIF(jadwal_ujian.uuid, '') AS CHAR(36)) AS uuid_jadwal_ujian,
                    COALESCE(ujian.status, 'active') AS status,
                    COALESCE(ujian.coba_ujian, 0) AS free_trial
                  FROM ujian
                  JOIN jadwal_ujian ON ujian.id_jadwal_ujian = jadwal_ujian.id
                  WHERE ujian.uuid = ? AND ujian.no_reg = ?",
            )
            .bind(query.uuid.to_string())
            .bind(&query.no_reg)
            .fetch_optional(&self.pool)
            .await?
        } else {
            sqlx::query_as::<_, UjianResponse>(
                r"SELECT
                    CAST(NULLIF(ujian.uuid, '') AS CHAR(36)) AS uuid,
                    ujian.no_reg AS no_reg,
                    CAST(NULLIF(jadwal_ujian.uuid, '') AS CHAR(36)) AS uuid_jadwal_ujian,
                    COALESCE(ujian.status, 'active') AS status,
                    0 AS free_trial
                  FROM ujian
                  JOIN jadwal_ujian ON ujian.id_jadwal_ujian = jadwal_ujian.id
                  WHERE ujian.uuid = ? AND ujian.no_reg = ?",
            )
            .bind(query.uuid.to_string())
            .bind(&query.no_reg)
            .fetch_optional(&self.pool)
            .await?
        };

        row.ok_or_else(|| UjianErrors::not_found(query.uuid))
    }
}

#[derive(Debug)]
pub struct GetAllUjianQuery;

pub struct GetAllUjianQueryHandler {
    pool: MySqlPool,
}

impl GetAllUjianQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllUjianQuery> for GetAllUjianQueryHandler {
    type Response = Vec<UjianResponse>;

    async fn handle(&self, _query: GetAllUjianQuery) -> DomainResult<Vec<UjianResponse>> {
        let rows = sqlx::query_as::<_, UjianResponse>(
            r"SELECT
                CAST(NULLIF(ujian.uuid, '') AS CHAR(36)) AS uuid,
                ujian.no_reg AS no_reg,
                CAST(NULLIF(jadwal_ujian.uuid, '') AS CHAR(36)) AS uuid_jadwal_ujian,
                COALESCE(ujian.status, 'active') AS status,
                0 AS free_trial
              FROM ujian
              JOIN jadwal_ujian ON ujian.id_jadwal_ujian = jadwal_ujian.id",
        )
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            return Err(UjianErrors::empty_data());
        }
        Ok(rows)
    }
}

#[derive(Debug)]
pub struct GetAllUjianByJadwalUjianQuery {
    pub uuid_jadwal_ujian: Uuid,
}

pub struct GetAllUjianByJadwalUjianQueryHandler {
    pool: MySqlPool,
}

impl GetAllUjianByJadwalUjianQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllUjianByJadwalUjianQuery> for GetAllUjianByJadwalUjianQueryHandler {
    type Response = Vec<UjianDetailResponse>;

    async fn handle(
        &self,
        query: GetAllUjianByJadwalUjianQuery,
    ) -> DomainResult<Vec<UjianDetailResponse>> {
        let rows = sqlx::query_as::<_, UjianDetailResponse>(
            r"SELECT
                CAST(NULLIF(ujian.uuid, '') AS CHAR(36)) AS uuid,
                ujian.no_reg AS no_reg,
                CAST(NULLIF(jadwal_ujian.uuid, '') AS CHAR(36)) AS uuid_jadwal_ujian,
                COALESCE(ujian.status, 'active') AS status
              FROM ujian
              JOIN jadwal_ujian ON ujian.id_jadwal_ujian = jadwal_ujian.id
              WHERE jadwal_ujian.uuid = ?",
        )
        .bind(query.uuid_jadwal_ujian.to_string())
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            return Err(UjianErrors::empty_data());
        }
        Ok(rows)
    }
}

#[derive(Debug)]
pub struct GetAllCbtByUjianQuery {
    pub uuid_ujian: Uuid,
}

pub struct GetAllCbtByUjianQueryHandler {
    pool: MySqlPool,
}

impl GetAllCbtByUjianQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllCbtByUjianQuery> for GetAllCbtByUjianQueryHandler {
    type Response = Vec<CbtResponse>;

    async fn handle(&self, query: GetAllCbtByUjianQuery) -> DomainResult<Vec<CbtResponse>> {
        let rows = sqlx::query_as::<_, CbtResponse>(
            r"SELECT
                CAST(NULLIF(uc.uuid, '') AS CHAR(36)) AS uuid,
                CAST(NULLIF(u.uuid, '') AS CHAR(36)) AS uuid_ujian,
                CAST(NULLIF(ts.uuid, '') AS CHAR(36)) AS uuid_template_pertanyaan,
                ts.pertanyaan_text AS pertanyaan_text,
                ts.pertanyaan_img AS pertanyaan_img,
                CAST(NULLIF(tp.uuid, '') AS CHAR(36)) AS uuid_template_pilihan,
                tp.jawaban_text AS jawaban_text,
                tp.jawaban_img AS jawaban_img,
                ts.tipe AS tipe,
                CASE WHEN COALESCE(uc.trial, 0) != 0 THEN 'True' ELSE 'False' END AS trial,
                CAST(NULLIF(ju.uuid, '') AS CHAR(36)) AS uuid_jadwal_ujian,
                CAST(NULLIF(bs.uuid, '') AS CHAR(36)) AS uuid_bank_soal
              FROM ujian_cbt uc
              LEFT JOIN ujian u ON uc.id_ujian = u.id
              LEFT JOIN template_soal ts ON uc.id_template_soal = ts.id
              LEFT JOIN template_pilihan tp ON uc.jawaban_benar = tp.id
              LEFT JOIN jadwal_ujian ju ON u.id_jadwal_ujian = ju.id
              LEFT JOIN bank_soal bs ON ju.id_bank_soal = bs.id
              WHERE u.uuid = ?",
        )
        .bind(query.uuid_ujian.to_string())
        .fetch_all(&self.pool)
        .await?;

        if rows.is_empty() {
            return Err(UjianErrors::empty_data());
        }
        Ok(rows)
    }
}
