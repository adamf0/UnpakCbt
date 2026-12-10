use crate::domain::{Cbt, CbtRepository, LogEvent, LogRepository, Ujian, UjianRepository};
use async_trait::async_trait;
use sqlx::{FromRow, MySql, MySqlPool, QueryBuilder, Transaction};
use unpak_cbt_common::domain::{DomainResult, Error};
use uuid::Uuid;

#[derive(Debug, FromRow)]
struct UjianRow {
    id: i32,
    uuid: String,
    no_reg: String,
    id_jadwal_ujian: i32,
    status: String,
    coba_ujian: i32,
}

impl TryFrom<UjianRow> for Ujian {
    type Error = Error;

    fn try_from(row: UjianRow) -> Result<Self, Self::Error> {
        let uuid = Uuid::parse_str(&row.uuid)
            .map_err(|_| Error::failure("Ujian.InvalidUuid", "Invalid UUID in database"))?;
        Ok(Ujian::reconstitute(
            row.id,
            uuid,
            row.no_reg,
            row.id_jadwal_ujian,
            row.status,
            row.coba_ujian,
        ))
    }
}

#[derive(Debug, FromRow)]
struct CbtRow {
    id: i32,
    uuid: String,
    id_ujian: i32,
    id_template_soal: i32,
    jawaban_benar: Option<i32>,
    trial: i32,
}

impl TryFrom<CbtRow> for Cbt {
    type Error = Error;

    fn try_from(row: CbtRow) -> Result<Self, Self::Error> {
        let uuid = Uuid::parse_str(&row.uuid)
            .map_err(|_| Error::failure("Cbt.InvalidUuid", "Invalid UUID in database"))?;
        Ok(Cbt::reconstitute(
            row.id,
            uuid,
            row.id_ujian,
            row.id_template_soal,
            row.jawaban_benar,
            row.trial,
        ))
    }
}

pub struct MySqlUjianRepository {
    pool: MySqlPool,
}

impl MySqlUjianRepository {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl UjianRepository for MySqlUjianRepository {
    async fn get_by_uuid(&self, uuid: Uuid) -> DomainResult<Option<Ujian>> {
        let row = sqlx::query_as::<_, UjianRow>(
            r"SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, no_reg,
                     COALESCE(id_jadwal_ujian, 0) AS id_jadwal_ujian,
                     COALESCE(status, 'active') AS status, COALESCE(coba_ujian, 0) AS coba_ujian
              FROM ujian
              WHERE uuid = ?",
        )
        .bind(uuid.to_string())
        .fetch_optional(&self.pool)
        .await?;

        row.map(Ujian::try_from).transpose()
    }

    async fn get_by_no_reg_and_jadwal(
        &self,
        no_reg: &str,
        id_jadwal_ujian: i32,
    ) -> DomainResult<Option<Ujian>> {
        let row = sqlx::query_as::<_, UjianRow>(
            r"SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, no_reg,
                     COALESCE(id_jadwal_ujian, 0) AS id_jadwal_ujian,
                     COALESCE(status, 'active') AS status, COALESCE(coba_ujian, 0) AS coba_ujian
              FROM ujian
              WHERE no_reg = ? AND id_jadwal_ujian = ?",
        )
        .bind(no_reg)
        .bind(id_jadwal_ujian)
        .fetch_optional(&self.pool)
        .await?;

        row.map(Ujian::try_from).transpose()
    }

    async fn get_by_no_reg_and_jadwal_tx(
        &self,
        tx: &mut Transaction<'_, MySql>,
        no_reg: &str,
        id_jadwal_ujian: i32,
    ) -> DomainResult<Option<Ujian>> {
        let row = sqlx::query_as::<_, UjianRow>(
            r"SELECT id, CAST(NULLIF(uuid, '') AS CHAR(36)) AS uuid, no_reg,
                     COALESCE(id_jadwal_ujian, 0) AS id_jadwal_ujian,
                     COALESCE(status, 'active') AS status, COALESCE(coba_ujian, 0) AS coba_ujian
              FROM ujian
              WHERE no_reg = ? AND id_jadwal_ujian = ?",
        )
        .bind(no_reg)
        .bind(id_jadwal_ujian)
        .fetch_optional(&mut **tx)
        .await?;

        row.map(Ujian::try_from).transpose()
    }

    async fn count_active_by_no_reg(&self, no_reg: &str) -> DomainResult<i64> {
        let count: i64 = sqlx::query_scalar(
            "SELECT CAST(COUNT(*) AS SIGNED) FROM ujian WHERE no_reg = ? AND LOWER(COALESCE(status, '')) != 'cancel'",
        )
        .bind(no_reg)
        .fetch_one(&self.pool)
        .await?;
        Ok(count)
    }

    async fn count_active_by_jadwal_tx(
        &self,
        tx: &mut Transaction<'_, MySql>,
        id_jadwal_ujian: i32,
    ) -> DomainResult<i64> {
        // Acquire a single PK record lock on `jadwal_ujian` to serialize concurrent registrations
        // for the same schedule without InnoDB next-key gap-lock deadlocks (Error 1213) on `ujian`.
        let _ = sqlx::query_scalar::<_, i32>("SELECT id FROM jadwal_ujian WHERE id = ? FOR UPDATE")
            .bind(id_jadwal_ujian)
            .fetch_optional(&mut **tx)
            .await?;

        let count: i64 = sqlx::query_scalar(
            "SELECT CAST(COUNT(*) AS SIGNED) FROM ujian WHERE id_jadwal_ujian = ? AND LOWER(COALESCE(status, '')) != 'cancel'",
        )
        .bind(id_jadwal_ujian)
        .fetch_one(&mut **tx)
        .await?;
        Ok(count)
    }

    async fn insert_tx(&self, tx: &mut Transaction<'_, MySql>, ujian: &Ujian) -> DomainResult<i32> {
        let res = sqlx::query(
            r"INSERT INTO ujian (uuid, no_reg, id_jadwal_ujian, status, coba_ujian)
              VALUES (?, ?, ?, ?, ?)",
        )
        .bind(ujian.uuid.to_string())
        .bind(&ujian.no_reg)
        .bind(ujian.id_jadwal_ujian)
        .bind(&ujian.status)
        .bind(ujian.coba_ujian)
        .execute(&mut **tx)
        .await?;

        Ok(i32::try_from(res.last_insert_id()).unwrap_or(0))
    }

    async fn update_tx(&self, tx: &mut Transaction<'_, MySql>, ujian: &Ujian) -> DomainResult<()> {
        sqlx::query(
            r"UPDATE ujian
              SET no_reg = ?, id_jadwal_ujian = ?, status = ?, coba_ujian = ?
              WHERE uuid = ?",
        )
        .bind(&ujian.no_reg)
        .bind(ujian.id_jadwal_ujian)
        .bind(&ujian.status)
        .bind(ujian.coba_ujian)
        .bind(ujian.uuid.to_string())
        .execute(&mut **tx)
        .await?;
        Ok(())
    }

    async fn delete_tx(&self, tx: &mut Transaction<'_, MySql>, id: i32) -> DomainResult<()> {
        sqlx::query("DELETE FROM ujian WHERE id = ?")
            .bind(id)
            .execute(&mut **tx)
            .await?;
        Ok(())
    }
}

pub struct MySqlCbtRepository {
    pool: MySqlPool,
}

impl MySqlCbtRepository {
    pub fn new(pool: MySqlPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl CbtRepository for MySqlCbtRepository {
    async fn find_by_ujian_question_noreg(
        &self,
        uuid_ujian: Uuid,
        uuid_template_soal: Uuid,
        no_reg: &str,
        trial: i32,
    ) -> DomainResult<Option<Cbt>> {
        let row = sqlx::query_as::<_, CbtRow>(
            r"SELECT
                uc.id,
                CAST(NULLIF(uc.uuid, '') AS CHAR(36)) AS uuid,
                uc.id_ujian,
                COALESCE(uc.id_template_soal, 0) AS id_template_soal,
                uc.jawaban_benar,
                COALESCE(uc.trial, 0) AS trial
              FROM ujian_cbt uc
              INNER JOIN ujian u ON uc.id_ujian = u.id
              INNER JOIN jadwal_ujian ju ON u.id_jadwal_ujian = ju.id
              INNER JOIN template_soal ts ON uc.id_template_soal = ts.id
              WHERE u.uuid = ? AND ts.uuid = ? AND u.no_reg = ? AND COALESCE(uc.trial, 0) = ?
              LIMIT 1",
        )
        .bind(uuid_ujian.to_string())
        .bind(uuid_template_soal.to_string())
        .bind(no_reg)
        .bind(trial)
        .fetch_optional(&self.pool)
        .await?;

        row.map(Cbt::try_from).transpose()
    }

    async fn insert_batch_tx(
        &self,
        tx: &mut Transaction<'_, MySql>,
        items: &[Cbt],
    ) -> DomainResult<()> {
        // Multi-row bulk INSERT in chunks of 100 (replaces N single-row roundtrips during mass registration).
        for chunk in items.chunks(100) {
            if chunk.is_empty() {
                continue;
            }
            let mut qb: QueryBuilder<'_, MySql> = QueryBuilder::new(
                "INSERT INTO ujian_cbt (uuid, id_ujian, id_template_soal, jawaban_benar, trial) ",
            );
            qb.push_values(chunk, |mut b, item| {
                b.push_bind(item.uuid.to_string())
                    .push_bind(item.id_ujian)
                    .push_bind(item.id_template_soal)
                    .push_bind(item.jawaban_benar)
                    .push_bind(item.trial);
            });
            qb.build().execute(&mut **tx).await?;
        }
        Ok(())
    }

    async fn update_answer_tx(
        &self,
        tx: &mut Transaction<'_, MySql>,
        cbt: &Cbt,
    ) -> DomainResult<()> {
        sqlx::query("UPDATE ujian_cbt SET jawaban_benar = ? WHERE id = ?")
            .bind(cbt.jawaban_benar)
            .bind(cbt.id)
            .execute(&mut **tx)
            .await?;
        Ok(())
    }

    async fn delete_by_ujian_tx(
        &self,
        tx: &mut Transaction<'_, MySql>,
        id_ujian: i32,
    ) -> DomainResult<()> {
        sqlx::query("DELETE FROM ujian_cbt WHERE id_ujian = ?")
            .bind(id_ujian)
            .execute(&mut **tx)
            .await?;
        Ok(())
    }
}

pub struct MySqlLogRepository;

impl MySqlLogRepository {
    pub fn new() -> Self {
        Self
    }
}

impl Default for MySqlLogRepository {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl LogRepository for MySqlLogRepository {
    async fn insert_tx(&self, tx: &mut Transaction<'_, MySql>, log: &LogEvent) -> DomainResult<()> {
        sqlx::query("INSERT INTO log_ujian (uuid, noreg, event, created_at) VALUES (?, ?, ?, ?)")
            .bind(log.uuid.to_string())
            .bind(&log.no_reg)
            .bind(&log.events_json)
            .bind(log.created_at.naive_utc())
            .execute(&mut **tx)
            .await?;
        Ok(())
    }
}
