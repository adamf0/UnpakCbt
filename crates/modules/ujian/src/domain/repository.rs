use crate::domain::{Cbt, LogEvent, Ujian};
use async_trait::async_trait;
use sqlx::{MySql, Transaction};
use unpak_cbt_common::domain::DomainResult;
use uuid::Uuid;

#[async_trait]
pub trait UjianRepository: Send + Sync {
    async fn get_by_uuid(&self, uuid: Uuid) -> DomainResult<Option<Ujian>>;
    async fn get_by_no_reg_and_jadwal(
        &self,
        no_reg: &str,
        id_jadwal_ujian: i32,
    ) -> DomainResult<Option<Ujian>>;
    async fn get_by_no_reg_and_jadwal_tx(
        &self,
        tx: &mut Transaction<'_, MySql>,
        no_reg: &str,
        id_jadwal_ujian: i32,
    ) -> DomainResult<Option<Ujian>>;
    async fn count_active_by_no_reg(&self, no_reg: &str) -> DomainResult<i64>;
    async fn count_active_by_jadwal_tx(
        &self,
        tx: &mut Transaction<'_, MySql>,
        id_jadwal_ujian: i32,
    ) -> DomainResult<i64>;
    async fn insert_tx(&self, tx: &mut Transaction<'_, MySql>, ujian: &Ujian) -> DomainResult<i32>;
    async fn update_tx(&self, tx: &mut Transaction<'_, MySql>, ujian: &Ujian) -> DomainResult<()>;
    async fn delete_tx(&self, tx: &mut Transaction<'_, MySql>, id: i32) -> DomainResult<()>;
}

#[async_trait]
pub trait CbtRepository: Send + Sync {
    async fn find_by_ujian_question_noreg(
        &self,
        uuid_ujian: Uuid,
        uuid_template_soal: Uuid,
        no_reg: &str,
        trial: i32,
    ) -> DomainResult<Option<Cbt>>;
    async fn insert_batch_tx(
        &self,
        tx: &mut Transaction<'_, MySql>,
        items: &[Cbt],
    ) -> DomainResult<()>;
    async fn update_answer_tx(
        &self,
        tx: &mut Transaction<'_, MySql>,
        cbt: &Cbt,
    ) -> DomainResult<()>;
    async fn delete_by_ujian_tx(
        &self,
        tx: &mut Transaction<'_, MySql>,
        id_ujian: i32,
    ) -> DomainResult<()>;
}

#[async_trait]
pub trait LogRepository: Send + Sync {
    async fn insert_tx(&self, tx: &mut Transaction<'_, MySql>, log: &LogEvent) -> DomainResult<()>;
}
