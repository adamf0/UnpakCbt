use async_trait::async_trait;
use unpak_cbt_common::domain::Error;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct BankSoalPublicResponse {
    pub id: i32,
    pub uuid: String,
    pub judul: String,
    pub rule: Option<String>,
}

#[async_trait]
pub trait BankSoalApi: Send + Sync {
    async fn get(&self, bank_soal_uuid: Uuid) -> Option<BankSoalPublicResponse>;
}

pub fn bank_soal_not_found(id: Uuid) -> Error {
    Error::problem(
        "BankSoal.NotFound",
        format!("Question bank with identifier {id} not found"),
    )
}
