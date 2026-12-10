use async_trait::async_trait;
use unpak_cbt_common::domain::Error;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct TemplatePertanyaanPublicResponse {
    pub id: i32,
    pub uuid: String,
    pub id_bank_soal: i32,
    pub tipe: String,
    pub pertanyaan_text: Option<String>,
    pub pertanyaan_img: Option<String>,
    pub jawaban_benar: Option<i32>,
    pub bobot: Option<i32>,
    pub state: Option<String>,
}

#[async_trait]
pub trait TemplatePertanyaanApi: Send + Sync {
    async fn get(&self, template_pertanyaan_uuid: Uuid)
    -> Option<TemplatePertanyaanPublicResponse>;

    async fn get_all_by_bank_soal(
        &self,
        id_bank_soal: i32,
    ) -> Vec<TemplatePertanyaanPublicResponse>;
}

pub fn template_pertanyaan_not_found(id: Uuid) -> Error {
    Error::problem(
        "TemplatePertanyaan.NotFound",
        format!("Question with identifier {id} not found"),
    )
}
