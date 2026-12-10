use crate::domain::BankSoal;
use async_trait::async_trait;
use unpak_cbt_common::domain::DomainResult;
use uuid::Uuid;

#[async_trait]
pub trait BankSoalRepository: Send + Sync {
    async fn get_by_uuid(&self, uuid: Uuid) -> DomainResult<Option<BankSoal>>;
    async fn insert(&self, bank_soal: &BankSoal) -> DomainResult<i32>;
    async fn update(&self, bank_soal: &BankSoal) -> DomainResult<()>;
    async fn delete(&self, uuid: Uuid) -> DomainResult<()>;
}
