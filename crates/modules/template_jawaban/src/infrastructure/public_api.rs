use async_trait::async_trait;
use sqlx::{FromRow, MySqlPool};
use unpak_cbt_template_jawaban_public_api::{TemplateJawabanApi, TemplateJawabanPublicResponse};
use uuid::Uuid;

#[derive(Debug, FromRow)]
struct TemplateJawabanPublicRow {
    id: i32,
    uuid: String,
    id_template_soal: i32,
    jawaban_text: Option<String>,
    jawaban_img: Option<String>,
}

pub struct TemplateJawabanPublicApiImpl {
    pool: MySqlPool,
}

impl TemplateJawabanPublicApiImpl {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl TemplateJawabanApi for TemplateJawabanPublicApiImpl {
    async fn get(&self, template_jawaban_uuid: Uuid) -> Option<TemplateJawabanPublicResponse> {
        let row = sqlx::query_as::<_, TemplateJawabanPublicRow>(
            r"SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, id_template_soal,
                     jawaban_text, jawaban_img
              FROM template_pilihan
              WHERE uuid = ?",
        )
        .bind(template_jawaban_uuid.to_string())
        .fetch_optional(&self.pool)
        .await
        .ok()??;

        Some(TemplateJawabanPublicResponse {
            id: row.id,
            uuid: row.uuid,
            id_template_soal: row.id_template_soal,
            jawaban_text: row.jawaban_text,
            jawaban_img: row.jawaban_img,
        })
    }
}
