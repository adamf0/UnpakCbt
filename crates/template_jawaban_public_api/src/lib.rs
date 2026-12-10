use async_trait::async_trait;
use unpak_cbt_common::domain::Error;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct TemplateJawabanPublicResponse {
    pub id: i32,
    pub uuid: String,
    pub id_template_soal: i32,
    pub jawaban_text: Option<String>,
    pub jawaban_img: Option<String>,
}

#[async_trait]
pub trait TemplateJawabanApi: Send + Sync {
    async fn get(&self, template_jawaban_uuid: Uuid) -> Option<TemplateJawabanPublicResponse>;
}

pub fn template_jawaban_not_found(id: Uuid) -> Error {
    Error::problem(
        "TemplateJawaban.NotFound",
        format!("Answer with identifier {id} not found"),
    )
}
