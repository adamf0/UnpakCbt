use crate::domain::{TemplateJawaban, TemplateJawabanRepository};
use async_trait::async_trait;
use sqlx::{FromRow, MySqlPool};
use unpak_cbt_common::domain::{DomainResult, Error};
use uuid::Uuid;

#[derive(Debug, FromRow)]
struct TemplateJawabanRow {
    id: i32,
    uuid: String,
    id_template_soal: i32,
    jawaban_text: Option<String>,
    jawaban_img: Option<String>,
}

impl TryFrom<TemplateJawabanRow> for TemplateJawaban {
    type Error = Error;

    fn try_from(row: TemplateJawabanRow) -> Result<Self, Self::Error> {
        let uuid = Uuid::parse_str(&row.uuid).map_err(|_| {
            Error::failure("TemplateJawaban.InvalidUuid", "Invalid UUID in database")
        })?;
        Ok(TemplateJawaban::reconstitute(
            row.id,
            uuid,
            row.id_template_soal,
            row.jawaban_text,
            row.jawaban_img,
        ))
    }
}

pub struct MySqlTemplateJawabanRepository {
    pool: MySqlPool,
}

impl MySqlTemplateJawabanRepository {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl TemplateJawabanRepository for MySqlTemplateJawabanRepository {
    async fn get_by_uuid(&self, uuid: Uuid) -> DomainResult<Option<TemplateJawaban>> {
        let row = sqlx::query_as::<_, TemplateJawabanRow>(
            r"SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, id_template_soal,
                     jawaban_text, jawaban_img
              FROM template_pilihan
              WHERE uuid = ?",
        )
        .bind(uuid.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(TemplateJawaban::try_from).transpose()
    }

    async fn insert(&self, entity: &TemplateJawaban) -> DomainResult<i32> {
        let res = sqlx::query(
            r"INSERT INTO template_pilihan (uuid, id_template_soal, jawaban_text, jawaban_img)
              VALUES (?, ?, ?, ?)",
        )
        .bind(entity.uuid.to_string())
        .bind(entity.id_template_soal)
        .bind(&entity.jawaban_text)
        .bind(&entity.jawaban_img)
        .execute(&self.pool)
        .await?;

        Ok(i32::try_from(res.last_insert_id()).unwrap_or(0))
    }

    async fn update(&self, entity: &TemplateJawaban) -> DomainResult<()> {
        sqlx::query(
            r"UPDATE template_pilihan
              SET id_template_soal = ?, jawaban_text = ?, jawaban_img = ?
              WHERE uuid = ?",
        )
        .bind(entity.id_template_soal)
        .bind(&entity.jawaban_text)
        .bind(&entity.jawaban_img)
        .bind(entity.uuid.to_string())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete(&self, uuid: Uuid) -> DomainResult<()> {
        sqlx::query("DELETE FROM template_pilihan WHERE uuid = ?")
            .bind(uuid.to_string())
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
