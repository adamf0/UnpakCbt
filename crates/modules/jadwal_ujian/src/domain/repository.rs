use crate::domain::JadwalUjian;
use async_trait::async_trait;
use unpak_cbt_common::domain::DomainResult;
use uuid::Uuid;

#[async_trait]
pub trait JadwalUjianRepository: Send + Sync {
    async fn get_by_uuid(&self, uuid: Uuid) -> DomainResult<Option<JadwalUjian>>;
    async fn insert(&self, entity: &JadwalUjian) -> DomainResult<i32>;
    async fn update(&self, entity: &JadwalUjian) -> DomainResult<()>;
    async fn delete(&self, uuid: Uuid) -> DomainResult<()>;
}
