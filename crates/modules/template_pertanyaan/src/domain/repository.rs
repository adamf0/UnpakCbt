use crate::domain::TemplatePertanyaan;
use async_trait::async_trait;
use unpak_cbt_common::domain::DomainResult;
use uuid::Uuid;

#[async_trait]
pub trait TemplatePertanyaanRepository: Send + Sync {
    async fn get_by_uuid(&self, uuid: Uuid) -> DomainResult<Option<TemplatePertanyaan>>;
    async fn insert(&self, entity: &TemplatePertanyaan) -> DomainResult<i32>;
    async fn update(&self, entity: &TemplatePertanyaan) -> DomainResult<()>;
    async fn delete(&self, uuid: Uuid) -> DomainResult<()>;
}
