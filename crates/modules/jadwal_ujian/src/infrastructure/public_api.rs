use async_trait::async_trait;
use sqlx::{FromRow, MySqlPool};
use unpak_cbt_jadwal_ujian_public_api::{JadwalUjianApi, JadwalUjianPublicResponse};
use uuid::Uuid;

#[derive(Debug, FromRow)]
struct JadwalUjianPublicRow {
    id: i32,
    uuid: String,
    deskripsi: Option<String>,
    kuota: i32,
    tanggal: String,
    jam_mulai_ujian: String,
    jam_akhir_ujian: String,
    id_bank_soal: i32,
}

impl From<JadwalUjianPublicRow> for JadwalUjianPublicResponse {
    fn from(r: JadwalUjianPublicRow) -> Self {
        Self {
            id: r.id,
            uuid: r.uuid,
            deskripsi: r.deskripsi,
            kuota: r.kuota,
            tanggal: r.tanggal,
            jam_mulai: r.jam_mulai_ujian,
            jam_akhir: r.jam_akhir_ujian,
            id_bank_soal: r.id_bank_soal,
        }
    }
}

pub struct JadwalUjianPublicApiImpl {
    pool: MySqlPool,
}

impl JadwalUjianPublicApiImpl {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl JadwalUjianApi for JadwalUjianPublicApiImpl {
    async fn get(&self, jadwal_ujian_uuid: Uuid) -> Option<JadwalUjianPublicResponse> {
        let row = sqlx::query_as::<_, JadwalUjianPublicRow>(
            r"SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, deskripsi,
                     COALESCE(kuota, 0) AS kuota, tanggal, jam_mulai_ujian, jam_akhir_ujian,
                     COALESCE(id_bank_soal, 0) AS id_bank_soal
              FROM jadwal_ujian
              WHERE uuid = ?",
        )
        .bind(jadwal_ujian_uuid.to_string())
        .fetch_optional(&self.pool)
        .await
        .ok()??;

        Some(row.into())
    }

    async fn get_by_id(&self, id: i32) -> Option<JadwalUjianPublicResponse> {
        let row = sqlx::query_as::<_, JadwalUjianPublicRow>(
            r"SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, deskripsi,
                     COALESCE(kuota, 0) AS kuota, tanggal, jam_mulai_ujian, jam_akhir_ujian,
                     COALESCE(id_bank_soal, 0) AS id_bank_soal
              FROM jadwal_ujian
              WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await
        .ok()??;

        Some(row.into())
    }

    async fn count_by_bank_soal_has_registered_maba(&self, bank_soal_uuid: Uuid) -> i64 {
        sqlx::query_scalar::<_, i64>(
            r"SELECT CAST(COUNT(*) AS SIGNED)
              FROM jadwal_ujian ju
              LEFT JOIN bank_soal bs ON ju.id_bank_soal = bs.id
              WHERE bs.uuid = ?
                AND (SELECT COUNT(*) FROM ujian u WHERE u.id_jadwal_ujian = ju.id) > 0",
        )
        .bind(bank_soal_uuid.to_string())
        .fetch_one(&self.pool)
        .await
        .unwrap_or(0)
    }
}
