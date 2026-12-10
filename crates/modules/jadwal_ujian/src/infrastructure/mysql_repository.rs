use crate::domain::{JadwalUjian, JadwalUjianRepository};
use async_trait::async_trait;
use sqlx::{FromRow, MySqlPool};
use unpak_cbt_common::domain::{DomainResult, Error};
use uuid::Uuid;

#[derive(Debug, FromRow)]
struct JadwalUjianRow {
    id: i32,
    uuid: String,
    deskripsi: Option<String>,
    kuota: i32,
    tanggal: String,
    jam_mulai_ujian: String,
    jam_akhir_ujian: String,
    id_bank_soal: i32,
}

impl TryFrom<JadwalUjianRow> for JadwalUjian {
    type Error = Error;

    fn try_from(row: JadwalUjianRow) -> Result<Self, Self::Error> {
        let uuid = Uuid::parse_str(&row.uuid)
            .map_err(|_| Error::failure("JadwalUjian.InvalidUuid", "Invalid UUID in database"))?;
        Ok(JadwalUjian::reconstitute(
            row.id,
            uuid,
            row.deskripsi,
            row.kuota,
            row.tanggal,
            row.jam_mulai_ujian,
            row.jam_akhir_ujian,
            row.id_bank_soal,
        ))
    }
}

pub struct MySqlJadwalUjianRepository {
    pool: MySqlPool,
}

impl MySqlJadwalUjianRepository {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl JadwalUjianRepository for MySqlJadwalUjianRepository {
    async fn get_by_uuid(&self, uuid: Uuid) -> DomainResult<Option<JadwalUjian>> {
        let row = sqlx::query_as::<_, JadwalUjianRow>(
            r"SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, deskripsi,
                     COALESCE(kuota, 0) AS kuota, tanggal, jam_mulai_ujian, jam_akhir_ujian,
                     COALESCE(id_bank_soal, 0) AS id_bank_soal
              FROM jadwal_ujian
              WHERE uuid = ?",
        )
        .bind(uuid.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(JadwalUjian::try_from).transpose()
    }

    async fn insert(&self, entity: &JadwalUjian) -> DomainResult<i32> {
        let res = sqlx::query(
            r"INSERT INTO jadwal_ujian
                (uuid, deskripsi, kuota, tanggal, jam_mulai_ujian, jam_akhir_ujian, id_bank_soal)
              VALUES (?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(entity.uuid.to_string())
        .bind(&entity.deskripsi)
        .bind(entity.kuota)
        .bind(&entity.tanggal)
        .bind(&entity.jam_mulai)
        .bind(&entity.jam_akhir)
        .bind(entity.id_bank_soal)
        .execute(&self.pool)
        .await?;

        Ok(i32::try_from(res.last_insert_id()).unwrap_or(0))
    }

    async fn update(&self, entity: &JadwalUjian) -> DomainResult<()> {
        sqlx::query(
            r"UPDATE jadwal_ujian
              SET deskripsi = ?, kuota = ?, tanggal = ?, jam_mulai_ujian = ?, jam_akhir_ujian = ?
              WHERE uuid = ?",
        )
        .bind(&entity.deskripsi)
        .bind(entity.kuota)
        .bind(&entity.tanggal)
        .bind(&entity.jam_mulai)
        .bind(&entity.jam_akhir)
        .bind(entity.uuid.to_string())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete(&self, uuid: Uuid) -> DomainResult<()> {
        sqlx::query("DELETE FROM jadwal_ujian WHERE uuid = ?")
            .bind(uuid.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
