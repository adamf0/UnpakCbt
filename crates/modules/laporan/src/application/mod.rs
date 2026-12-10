use crate::domain::LaporanErrors;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, MySql, MySqlPool, QueryBuilder};
use unpak_cbt_common::application::messaging::QueryHandler;
use unpak_cbt_common::application::validation::is_valid_date_yyyy_mm_dd;
use unpak_cbt_common::domain::DomainResult;
use utoipa::ToSchema;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LaporanLulusResponse {
    pub uuid: String,
    pub uuid_jadwal_ujian: String,
    pub no_reg: String,
    pub tanggal: String,
    pub jam_mulai: String,
    pub jam_akhir: String,
    pub deskripsi: Option<String>,
    pub keputusan: Option<String>,
    pub tanggal_respon: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct LaporanLulusTotalResponse {
    pub total_tidak_lulus: i64,
    pub total_lulus: i64,
    pub total_lulus_dengan_respon: i64,
}

#[derive(Debug)]
pub struct GetAllLaporanLulusQuery {
    pub uuid_jadwal_ujian: Option<String>,
    pub tanggal_mulai: Option<String>,
    pub tanggal_akhir: Option<String>,
}

#[derive(Debug)]
pub struct GetAllLaporanLulusTotalQuery {
    pub uuid_jadwal_ujian: Option<String>,
    pub tanggal_mulai: Option<String>,
    pub tanggal_akhir: Option<String>,
}

fn validate_optional_dates(
    tanggal_mulai: Option<&str>,
    tanggal_akhir: Option<&str>,
) -> DomainResult<()> {
    if let (Some(mulai), Some(akhir)) = (
        tanggal_mulai.filter(|s| !s.is_empty()),
        tanggal_akhir.filter(|s| !s.is_empty()),
    ) {
        if !is_valid_date_yyyy_mm_dd(mulai) {
            return Err(LaporanErrors::invalid_request(
                "'TanggalMulai' harus dalam format yyyy-MM-dd.",
            ));
        }
        if !is_valid_date_yyyy_mm_dd(akhir) {
            return Err(LaporanErrors::invalid_request(
                "'TanggalAkhir' harus dalam format yyyy-MM-dd.",
            ));
        }
        if mulai > akhir {
            return Err(LaporanErrors::invalid_request(
                "'TanggalMulai' tidak boleh lebih besar dari 'TanggalAkhir'.",
            ));
        }
    }
    Ok(())
}

fn append_laporan_filters<'a>(
    qb: &mut QueryBuilder<'a, MySql>,
    uuid_jadwal_ujian: Option<&'a str>,
    tanggal_mulai: Option<&'a str>,
    tanggal_akhir: Option<&'a str>,
) {
    let mut has_where = false;
    if let Some(uuid) = uuid_jadwal_ujian.filter(|s| !s.is_empty()) {
        qb.push(" WHERE ju.uuid = ");
        qb.push_bind(uuid);
        has_where = true;
    }
    if let (Some(mulai), Some(akhir)) = (
        tanggal_mulai.filter(|s| !s.is_empty()),
        tanggal_akhir.filter(|s| !s.is_empty()),
    ) {
        qb.push(if has_where { " AND " } else { " WHERE " });
        qb.push("ju.tanggal BETWEEN ");
        qb.push_bind(mulai);
        qb.push(" AND ");
        qb.push_bind(akhir);
    }
}

pub struct GetAllLaporanLulusQueryHandler {
    pool: MySqlPool,
}

impl GetAllLaporanLulusQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllLaporanLulusQuery> for GetAllLaporanLulusQueryHandler {
    type Response = Vec<LaporanLulusResponse>;

    async fn handle(
        &self,
        query: GetAllLaporanLulusQuery,
    ) -> DomainResult<Vec<LaporanLulusResponse>> {
        validate_optional_dates(
            query.tanggal_mulai.as_deref(),
            query.tanggal_akhir.as_deref(),
        )?;

        let mut qb: QueryBuilder<'_, MySql> = QueryBuilder::new(
            r"SELECT
                CAST(NULLIF(u.uuid, '') AS CHAR(36)) AS uuid,
                CAST(NULLIF(ju.uuid, '') AS CHAR(36)) AS uuid_jadwal_ujian,
                u.no_reg AS no_reg,
                ju.tanggal AS tanggal,
                ju.jam_mulai_ujian AS jam_mulai,
                ju.jam_akhir_ujian AS jam_akhir,
                ju.deskripsi AS deskripsi,
                u.keputusan AS keputusan,
                u.tanggal_respon AS tanggal_respon
              FROM ujian u
              JOIN jadwal_ujian ju ON u.id_jadwal_ujian = ju.id",
        );

        append_laporan_filters(
            &mut qb,
            query.uuid_jadwal_ujian.as_deref(),
            query.tanggal_mulai.as_deref(),
            query.tanggal_akhir.as_deref(),
        );

        let rows: Vec<LaporanLulusResponse> = qb.build_query_as().fetch_all(&self.pool).await?;
        if rows.is_empty() {
            return Err(LaporanErrors::empty_data());
        }
        Ok(rows)
    }
}

pub struct GetAllLaporanLulusTotalQueryHandler {
    pool: MySqlPool,
}

impl GetAllLaporanLulusTotalQueryHandler {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl QueryHandler<GetAllLaporanLulusTotalQuery> for GetAllLaporanLulusTotalQueryHandler {
    type Response = LaporanLulusTotalResponse;

    async fn handle(
        &self,
        query: GetAllLaporanLulusTotalQuery,
    ) -> DomainResult<LaporanLulusTotalResponse> {
        validate_optional_dates(
            query.tanggal_mulai.as_deref(),
            query.tanggal_akhir.as_deref(),
        )?;

        let mut qb: QueryBuilder<'_, MySql> = QueryBuilder::new(
            r"SELECT
                CAST(COUNT(CASE WHEN u.keputusan = 'tidak lulus' THEN 1 END) AS SIGNED) AS total_tidak_lulus,
                CAST(COUNT(CASE WHEN u.keputusan = 'lulus' THEN 1 END) AS SIGNED) AS total_lulus,
                CAST(COUNT(CASE WHEN u.keputusan = 'lulus' AND u.tanggal_respon IS NOT NULL THEN 1 END) AS SIGNED) AS total_lulus_dengan_respon
              FROM ujian u
              JOIN jadwal_ujian ju ON u.id_jadwal_ujian = ju.id",
        );

        append_laporan_filters(
            &mut qb,
            query.uuid_jadwal_ujian.as_deref(),
            query.tanggal_mulai.as_deref(),
            query.tanggal_akhir.as_deref(),
        );

        let row: Option<LaporanLulusTotalResponse> =
            qb.build_query_as().fetch_optional(&self.pool).await?;

        row.ok_or_else(LaporanErrors::empty_data)
    }
}
