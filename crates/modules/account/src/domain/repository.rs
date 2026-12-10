use crate::domain::entity::Account;
use async_trait::async_trait;
use unpak_cbt_common::domain::DomainResult;
use uuid::Uuid;

#[async_trait]
pub trait AccountRepository: Send + Sync {
    async fn get_by_uuid(&self, uuid: Uuid) -> DomainResult<Option<Account>>;
    async fn find_by_username(&self, username: &str) -> DomainResult<Option<Account>>;
    async fn count_by_username(&self, username: &str) -> DomainResult<i64>;
    async fn count_by_username_excluding(
        &self,
        username: &str,
        exclude_uuid: Uuid,
    ) -> DomainResult<i64>;
    async fn insert(&self, account: &Account) -> DomainResult<i32>;
    async fn update(&self, account: &Account) -> DomainResult<()>;
    async fn delete(&self, uuid: Uuid) -> DomainResult<()>;
}
