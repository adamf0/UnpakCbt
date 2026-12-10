use crate::domain::{BankSoal, BankSoalRepository};
use async_trait::async_trait;
use sqlx::{FromRow, MySqlPool};
use unpak_cbt_common::domain::{DomainResult, Error};
use uuid::Uuid;

#[derive(Debug, FromRow)]
struct BankSoalRow {
    id: i32,
    uuid: String,
    judul: String,
    rule: Option<String>,
    status: Option<String>,
}

impl TryFrom<BankSoalRow> for BankSoal {
    type Error = Error;

    fn try_from(row: BankSoalRow) -> Result<Self, Self::Error> {
        let uuid = Uuid::parse_str(&row.uuid)
            .map_err(|_| Error::failure("BankSoal.InvalidUuid", "Invalid UUID in database"))?;
        Ok(BankSoal::reconstitute(
            row.id, uuid, row.judul, row.rule, row.status,
        ))
    }
}

pub struct MySqlBankSoalRepository {
    pool: MySqlPool,
}

impl MySqlBankSoalRepository {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl BankSoalRepository for MySqlBankSoalRepository {
    async fn get_by_uuid(&self, uuid: Uuid) -> DomainResult<Option<BankSoal>> {
        let row = sqlx::query_as::<_, BankSoalRow>(
            "SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, judul, rule, status FROM bank_soal WHERE uuid = ?",
        )
        .bind(uuid.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(BankSoal::try_from).transpose()
    }

    async fn insert(&self, bank_soal: &BankSoal) -> DomainResult<i32> {
        let res =
            sqlx::query("INSERT INTO bank_soal (uuid, judul, rule, status) VALUES (?, ?, ?, ?)")
                .bind(bank_soal.uuid.to_string())
                .bind(&bank_soal.judul)
                .bind(&bank_soal.rule)
                .bind(&bank_soal.status)
                .execute(&self.pool)
                .await?;

        Ok(i32::try_from(res.last_insert_id()).unwrap_or(0))
    }

    async fn update(&self, bank_soal: &BankSoal) -> DomainResult<()> {
        sqlx::query("UPDATE bank_soal SET judul = ?, rule = ?, status = ? WHERE uuid = ?")
            .bind(&bank_soal.judul)
            .bind(&bank_soal.rule)
            .bind(&bank_soal.status)
            .bind(bank_soal.uuid.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    async fn delete(&self, uuid: Uuid) -> DomainResult<()> {
        sqlx::query("DELETE FROM bank_soal WHERE uuid = ?")
            .bind(uuid.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
