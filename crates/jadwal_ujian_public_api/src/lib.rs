use async_trait::async_trait;
use unpak_cbt_common::domain::Error;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct JadwalUjianPublicResponse {
    pub id: i32,
    pub uuid: String,
    pub deskripsi: Option<String>,
    pub kuota: i32,
    pub tanggal: String,
    pub jam_mulai: String,
    pub jam_akhir: String,
    pub id_bank_soal: i32,
}

#[async_trait]
pub trait JadwalUjianApi: Send + Sync {
    async fn get(&self, jadwal_ujian_uuid: Uuid) -> Option<JadwalUjianPublicResponse>;
    async fn get_by_id(&self, id: i32) -> Option<JadwalUjianPublicResponse>;
    async fn count_by_bank_soal_has_registered_maba(&self, bank_soal_uuid: Uuid) -> i64;
}

pub fn jadwal_ujian_not_found(id: Uuid) -> Error {
    Error::problem(
        "JadwalUjianErrors.NotFound",
        format!("Exam schedule with identifier {id} not found"),
    )
}

pub fn jadwal_ujian_id_not_found(id: i32) -> Error {
    Error::problem(
        "JadwalUjianErrors.IdNotFound",
        format!("Exam schedule with refference id {id} not found"),
    )
}
