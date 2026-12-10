use async_trait::async_trait;
use sqlx::{FromRow, MySqlPool};
use unpak_cbt_bank_soal_public_api::{BankSoalApi, BankSoalPublicResponse};
use uuid::Uuid;

#[derive(Debug, FromRow)]
struct BankSoalPublicRow {
    id: i32,
    uuid: String,
    judul: String,
    rule: Option<String>,
}

pub struct BankSoalPublicApiImpl {
    pool: MySqlPool,
}

impl BankSoalPublicApiImpl {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl BankSoalApi for BankSoalPublicApiImpl {
    async fn get(&self, bank_soal_uuid: Uuid) -> Option<BankSoalPublicResponse> {
        let row = sqlx::query_as::<_, BankSoalPublicRow>(
            "SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, judul, rule FROM bank_soal WHERE uuid = ?",
        )
        .bind(bank_soal_uuid.to_string())
        .fetch_optional(&self.pool)
        .await
        .ok()??;

        Some(BankSoalPublicResponse {
            id: row.id,
            uuid: row.uuid,
            judul: row.judul,
            rule: row.rule,
        })
    }
}
