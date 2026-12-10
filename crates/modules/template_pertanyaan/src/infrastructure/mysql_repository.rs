use crate::domain::{TemplatePertanyaan, TemplatePertanyaanRepository};
use async_trait::async_trait;
use sqlx::{FromRow, MySqlPool};
use unpak_cbt_common::domain::{DomainResult, Error};
use uuid::Uuid;

#[derive(Debug, FromRow)]
struct TemplatePertanyaanRow {
    id: i32,
    uuid: String,
    id_bank_soal: i32,
    tipe: String,
    pertanyaan_text: Option<String>,
    pertanyaan_img: Option<String>,
    jawaban_benar: Option<i32>,
    bobot: Option<i32>,
    state: Option<String>,
}

impl TryFrom<TemplatePertanyaanRow> for TemplatePertanyaan {
    type Error = Error;

    fn try_from(row: TemplatePertanyaanRow) -> Result<Self, Self::Error> {
        let uuid = Uuid::parse_str(&row.uuid).map_err(|_| {
            Error::failure("TemplatePertanyaan.InvalidUuid", "Invalid UUID in database")
        })?;
        Ok(TemplatePertanyaan::reconstitute(
            row.id,
            uuid,
            row.id_bank_soal,
            row.tipe,
            row.pertanyaan_text,
            row.pertanyaan_img,
            row.jawaban_benar,
            row.bobot,
            row.state,
        ))
    }
}

pub struct MySqlTemplatePertanyaanRepository {
    pool: MySqlPool,
}

impl MySqlTemplatePertanyaanRepository {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl TemplatePertanyaanRepository for MySqlTemplatePertanyaanRepository {
    async fn get_by_uuid(&self, uuid: Uuid) -> DomainResult<Option<TemplatePertanyaan>> {
        let row = sqlx::query_as::<_, TemplatePertanyaanRow>(
            r"SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, id_bank_soal, tipe,
                     pertanyaan_text, pertanyaan_img, jawaban_benar, bobot, state
              FROM template_soal
              WHERE uuid = ?",
        )
        .bind(uuid.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(TemplatePertanyaan::try_from).transpose()
    }

    async fn insert(&self, entity: &TemplatePertanyaan) -> DomainResult<i32> {
        let res = sqlx::query(
            r"INSERT INTO template_soal
                (uuid, id_bank_soal, tipe, pertanyaan_text, pertanyaan_img, jawaban_benar, bobot, state)
              VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(entity.uuid.to_string())
        .bind(entity.id_bank_soal)
        .bind(&entity.tipe)
        .bind(&entity.pertanyaan_text)
        .bind(&entity.pertanyaan_img)
        .bind(entity.jawaban_benar)
        .bind(entity.bobot)
        .bind(&entity.state)
        .execute(&self.pool)
        .await?;

        Ok(i32::try_from(res.last_insert_id()).unwrap_or(0))
    }

    async fn update(&self, entity: &TemplatePertanyaan) -> DomainResult<()> {
        sqlx::query(
            r"UPDATE template_soal
              SET id_bank_soal = ?, tipe = ?, pertanyaan_text = ?, pertanyaan_img = ?,
                  jawaban_benar = ?, bobot = ?, state = ?
              WHERE uuid = ?",
        )
        .bind(entity.id_bank_soal)
        .bind(&entity.tipe)
        .bind(&entity.pertanyaan_text)
        .bind(&entity.pertanyaan_img)
        .bind(entity.jawaban_benar)
        .bind(entity.bobot)
        .bind(&entity.state)
        .bind(entity.uuid.to_string())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete(&self, uuid: Uuid) -> DomainResult<()> {
        sqlx::query("DELETE FROM template_soal WHERE uuid = ?")
            .bind(uuid.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
