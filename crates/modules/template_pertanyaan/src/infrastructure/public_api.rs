use async_trait::async_trait;
use sqlx::{FromRow, MySqlPool};
use unpak_cbt_template_pertanyaan_public_api::{
    TemplatePertanyaanApi, TemplatePertanyaanPublicResponse,
};
use uuid::Uuid;

#[derive(Debug, FromRow)]
struct TemplatePertanyaanPublicRow {
    id: i32,
    uuid: String,
    id_bank_soal: i32,
    tipe: String,
    pertanyaan_text: Option<String>,
    pertanyaan_img: Option<String>,
    jawaban_benar: Option<i32>,
    bobot: Option<i32>,
    state: Option<String>,
}

impl From<TemplatePertanyaanPublicRow> for TemplatePertanyaanPublicResponse {
    fn from(r: TemplatePertanyaanPublicRow) -> Self {
        Self {
            id: r.id,
            uuid: r.uuid,
            id_bank_soal: r.id_bank_soal,
            tipe: r.tipe,
            pertanyaan_text: r.pertanyaan_text,
            pertanyaan_img: r.pertanyaan_img,
            jawaban_benar: r.jawaban_benar,
            bobot: r.bobot,
            state: r.state,
        }
    }
}

pub struct TemplatePertanyaanPublicApiImpl {
    pool: MySqlPool,
}

impl TemplatePertanyaanPublicApiImpl {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl TemplatePertanyaanApi for TemplatePertanyaanPublicApiImpl {
    async fn get(
        &self,
        template_pertanyaan_uuid: Uuid,
    ) -> Option<TemplatePertanyaanPublicResponse> {
        let row = sqlx::query_as::<_, TemplatePertanyaanPublicRow>(
            r"SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, id_bank_soal, tipe,
                     pertanyaan_text, pertanyaan_img, jawaban_benar, bobot, state
              FROM template_soal
              WHERE uuid = ?",
        )
        .bind(template_pertanyaan_uuid.to_string())
        .fetch_optional(&self.pool)
        .await
        .ok()??;

        Some(row.into())
    }

    async fn get_all_by_bank_soal(
        &self,
        id_bank_soal: i32,
    ) -> Vec<TemplatePertanyaanPublicResponse> {
        let rows = sqlx::query_as::<_, TemplatePertanyaanPublicRow>(
            r"SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, id_bank_soal, tipe,
                     pertanyaan_text, pertanyaan_img, jawaban_benar, bobot, state
              FROM template_soal
              WHERE id_bank_soal = ?
              ORDER BY id ASC",
        )
        .bind(id_bank_soal)
        .fetch_all(&self.pool)
        .await
        .unwrap_or_default();

        rows.into_iter().map(Into::into).collect()
    }
}
