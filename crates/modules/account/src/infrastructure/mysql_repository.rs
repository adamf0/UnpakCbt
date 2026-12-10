use crate::domain::{Account, AccountRepository};
use async_trait::async_trait;
use sqlx::{FromRow, MySqlPool};
use unpak_cbt_common::domain::{DomainResult, Error};
use uuid::Uuid;

#[derive(Debug, FromRow)]
struct AccountRow {
    id: i32,
    uuid: String,
    username: String,
    password: String,
    level: String,
    status: String,
}

impl TryFrom<AccountRow> for Account {
    type Error = Error;

    fn try_from(row: AccountRow) -> Result<Self, Self::Error> {
        let uuid = Uuid::parse_str(&row.uuid).map_err(|_| {
            Error::failure("Account.InvalidUuid", "Invalid UUID stored in database")
        })?;
        Ok(Account::reconstitute(
            row.id,
            uuid,
            row.username,
            row.password,
            row.level,
            row.status,
        ))
    }
}

pub struct MySqlAccountRepository {
    pool: MySqlPool,
}

impl MySqlAccountRepository {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AccountRepository for MySqlAccountRepository {
    async fn get_by_uuid(&self, uuid: Uuid) -> DomainResult<Option<Account>> {
        let row = sqlx::query_as::<_, AccountRow>(
            "SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, username, password, COALESCE(level, '') AS level, COALESCE(status, 'active') AS status FROM user WHERE uuid = ?",
        )
        .bind(uuid.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(Account::try_from).transpose()
    }

    async fn find_by_username(&self, username: &str) -> DomainResult<Option<Account>> {
        let row = sqlx::query_as::<_, AccountRow>(
            "SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, username, password, COALESCE(level, '') AS level, COALESCE(status, 'active') AS status FROM user WHERE username = ? LIMIT 1",
        )
        .bind(username)
        .fetch_optional(&self.pool)
        .await?;

        row.map(Account::try_from).transpose()
    }

    async fn count_by_username(&self, username: &str) -> DomainResult<i64> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM user WHERE username = ?")
            .bind(username)
            .fetch_one(&self.pool)
            .await?;
        Ok(count)
    }

    async fn count_by_username_excluding(
        &self,
        username: &str,
        exclude_uuid: Uuid,
    ) -> DomainResult<i64> {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM user WHERE username = ? AND uuid != ?")
                .bind(username)
                .bind(exclude_uuid.to_string())
                .fetch_one(&self.pool)
                .await?;
        Ok(count)
    }

    async fn insert(&self, account: &Account) -> DomainResult<i32> {
        let result = sqlx::query(
            "INSERT INTO user (uuid, username, password, level, status) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(account.uuid.to_string())
        .bind(&account.username)
        .bind(&account.password)
        .bind(&account.level)
        .bind(&account.status)
        .execute(&self.pool)
        .await?;

        let id = i32::try_from(result.last_insert_id()).unwrap_or(0);
        Ok(id)
    }

    async fn update(&self, account: &Account) -> DomainResult<()> {
        sqlx::query(
            "UPDATE user SET username = ?, password = ?, level = ?, status = ? WHERE uuid = ?",
        )
        .bind(&account.username)
        .bind(&account.password)
        .bind(&account.level)
        .bind(&account.status)
        .bind(account.uuid.to_string())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete(&self, uuid: Uuid) -> DomainResult<()> {
        sqlx::query("DELETE FROM user WHERE uuid = ?")
            .bind(uuid.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
