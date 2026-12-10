use crate::domain::TemplateJawaban;
use async_trait::async_trait;
use unpak_cbt_common::domain::DomainResult;
use uuid::Uuid;

#[async_trait]
pub trait TemplateJawabanRepository: Send + Sync {
    async fn get_by_uuid(&self, uuid: Uuid) -> DomainResult<Option<TemplateJawaban>>;
    async fn insert(&self, entity: &TemplateJawaban) -> DomainResult<i32>;
    async fn update(&self, entity: &TemplateJawaban) -> DomainResult<()>;
    async fn delete(&self, uuid: Uuid) -> DomainResult<()>;
}
