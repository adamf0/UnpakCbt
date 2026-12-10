use crate::domain::{
    Cbt, CbtErrors, CbtRepository, LogEvent, LogRepository, Ujian, UjianErrors, UjianRepository,
};
use async_trait::async_trait;
use chrono::NaiveDateTime;
use chrono_tz::Tz;
use serde_json::json;
use sqlx::{FromRow, MySqlPool};
use std::sync::Arc;
use unpak_cbt_common::application::data::UnitOfWork;
use unpak_cbt_common::application::messaging::{CommandHandler, Validate};
use unpak_cbt_common::application::validation::is_uuid_v4;
use unpak_cbt_common::domain::{DomainResult, Error};
use unpak_cbt_common::infrastructure::{RedisCounterStore, now_in_tz, parse_schedule_datetime};
use unpak_cbt_common::presentation::{SignalRHub, UjianDetailBroadcast};
use unpak_cbt_jadwal_ujian_public_api::{
    JadwalUjianApi, JadwalUjianPublicResponse, jadwal_ujian_id_not_found, jadwal_ujian_not_found,
};
use unpak_cbt_template_jawaban_public_api::{TemplateJawabanApi, template_jawaban_not_found};
use unpak_cbt_template_pertanyaan_public_api::TemplatePertanyaanApi;
use uuid::Uuid;

fn parse_and_validate_schedule_window(
    jadwal: &JadwalUjianPublicResponse,
) -> DomainResult<(NaiveDateTime, NaiveDateTime)> {
    if jadwal.tanggal.trim().is_empty()
        || jadwal.jam_mulai.trim().is_empty()
        || jadwal.jam_akhir.trim().is_empty()
    {
        return Err(UjianErrors::empty_data_schedule_format());
    }
    let mulai = parse_schedule_datetime(&jadwal.tanggal, &jadwal.jam_mulai)
        .ok_or_else(|| UjianErrors::invalid_schedule_format("start"))?;
    let akhir = parse_schedule_datetime(&jadwal.tanggal, &jadwal.jam_akhir)
        .ok_or_else(|| UjianErrors::invalid_schedule_format("end"))?;
    if mulai > akhir {
        return Err(UjianErrors::invalid_range_datetime());
    }
    Ok((mulai, akhir))
}

fn ensure_schedule_not_ongoing(jadwal: &JadwalUjianPublicResponse, tz: Tz) -> DomainResult<()> {
    let (mulai, akhir) = parse_and_validate_schedule_window(jadwal)?;
    let now = now_in_tz(tz);
    if now >= mulai && now <= akhir {
        return Err(UjianErrors::out_range(
            &mulai.format("%Y-%m-%d %H:%M").to_string(),
            &akhir.format("%Y-%m-%d %H:%M").to_string(),
        ));
    }
    Ok(())
}

fn ensure_not_blocked_status(status: &str) -> DomainResult<()> {
    match status {
        "cancel" => Err(UjianErrors::schedule_exam_cancel_exam()),
        "done" => Err(UjianErrors::schedule_exam_done_exam()),
        "start" => Err(UjianErrors::schedule_exam_start_exam()),
        _ => Ok(()),
    }
}

fn serialize_audit_event<T: serde::Serialize>(event_name: &str, payload: &T) -> String {
    serde_json::to_string_pretty(&json!({
        "event": event_name,
        "inputs": payload
    }))
    .unwrap_or_else(|_| format!("{{\"event\":\"{event_name}\"}}"))
}

// ============================================================================
// 1. CreateUjian
// ============================================================================

#[derive(Debug)]
pub struct CreateUjianCommand {
    pub no_reg: String,
    pub id_jadwal_ujian: Uuid,
}

impl Validate for CreateUjianCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        let mut errs = Vec::new();
        if self.id_jadwal_ujian.is_nil() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'IdJadwalUjian' tidak boleh kosong.",
            ));
        } else if !is_uuid_v4(self.id_jadwal_ujian) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'IdJadwalUjian' harus dalam format UUID v4 yang valid.",
            ));
        }
        if self.no_reg.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'NoReg' tidak boleh kosong.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct CreateUjianCommandHandler {
    pool: MySqlPool,
    ujian_repo: Arc<dyn UjianRepository>,
    cbt_repo: Arc<dyn CbtRepository>,
    jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
    template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi>,
    counter_store: RedisCounterStore,
    signalr_hub: SignalRHub,
    enable_trial: bool,
    id_bank_soal_trial: i32,
    timezone: Tz,
}

impl CreateUjianCommandHandler {
    #[expect(clippy::too_many_arguments, reason = "CQRS handler dependencies")]
    pub fn new(
        pool: MySqlPool,
        ujian_repo: Arc<dyn UjianRepository>,
        cbt_repo: Arc<dyn CbtRepository>,
        jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
        template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi>,
        counter_store: RedisCounterStore,
        signalr_hub: SignalRHub,
        enable_trial: bool,
        id_bank_soal_trial: i32,
        timezone: Tz,
    ) -> Self {
        Self {
            pool,
            ujian_repo,
            cbt_repo,
            jadwal_ujian_api,
            template_pertanyaan_api,
            counter_store,
            signalr_hub,
            enable_trial,
            id_bank_soal_trial,
            timezone,
        }
    }
}

#[async_trait]
impl CommandHandler<CreateUjianCommand> for CreateUjianCommandHandler {
    type Response = Uuid;

    async fn handle(&self, command: CreateUjianCommand) -> DomainResult<Uuid> {
        let active_count = self
            .ujian_repo
            .count_active_by_no_reg(&command.no_reg)
            .await?;
        if active_count > 0 {
            return Err(UjianErrors::active_exam(&command.no_reg));
        }

        let jadwal = self
            .jadwal_ujian_api
            .get(command.id_jadwal_ujian)
            .await
            .ok_or_else(|| jadwal_ujian_not_found(command.id_jadwal_ujian))?;

        // Fixed C# bug: enforce schedule date/time checks rather than discarding return values.
        ensure_schedule_not_ongoing(&jadwal, self.timezone)?;

        let trial_questions = if self.enable_trial {
            if self.id_bank_soal_trial <= 0 {
                return Err(UjianErrors::not_found_question_trial());
            }
            self.template_pertanyaan_api
                .get_all_by_bank_soal(self.id_bank_soal_trial)
                .await
        } else {
            Vec::new()
        };

        let normal_questions = self
            .template_pertanyaan_api
            .get_all_by_bank_soal(jadwal.id_bank_soal)
            .await;

        let redis_key = format!("counter_{}", command.id_jadwal_ujian);
        let redis_exists = self.counter_store.key_exists(&redis_key).await;

        // Fixed C# bug: check quota inside atomic SQL transaction BEFORE committing.
        let mut uow = UnitOfWork::begin(&self.pool).await?;

        if jadwal.kuota > 0 {
            let db_count = self
                .ujian_repo
                .count_active_by_jadwal_tx(uow.tx_mut(), jadwal.id)
                .await?;
            if db_count >= i64::from(jadwal.kuota) {
                return Err(UjianErrors::quota_exhausted2(db_count + 1, jadwal.kuota));
            }
            if redis_exists {
                let post_counter = self.counter_store.get_counter(&redis_key).await + 1;
                if post_counter > i64::from(jadwal.kuota) {
                    return Err(UjianErrors::quota_exhausted(post_counter, jadwal.kuota));
                }
            }
        }

        // Remove any previously cancelled record on the same (no_reg, id_jadwal_ujian) to avoid unique key conflict.
        if let Some(old_cancelled) = self
            .ujian_repo
            .get_by_no_reg_and_jadwal_tx(uow.tx_mut(), &command.no_reg, jadwal.id)
            .await?
            && old_cancelled.status == "cancel"
            && let Some(old_id) = old_cancelled.id
        {
            self.cbt_repo
                .delete_by_ujian_tx(uow.tx_mut(), old_id)
                .await?;
            self.ujian_repo.delete_tx(uow.tx_mut(), old_id).await?;
        }

        let ujian = Ujian::create(command.no_reg.clone(), jadwal.id, "active".to_string())?;
        let inserted_id = self.ujian_repo.insert_tx(uow.tx_mut(), &ujian).await?;
        if inserted_id <= 0 {
            return Err(UjianErrors::not_found_reference());
        }

        let mut cbt_rows: Vec<Cbt> = normal_questions
            .iter()
            .map(|q| Cbt::create(inserted_id, q.id, None))
            .collect();
        cbt_rows.extend(
            trial_questions
                .iter()
                .map(|q| Cbt::create_trial(inserted_id, q.id, None)),
        );

        self.cbt_repo
            .insert_batch_tx(uow.tx_mut(), &cbt_rows)
            .await?;
        uow.commit().await?;

        if redis_exists {
            self.counter_store.increment_counter(&redis_key, None).await;
        }

        self.signalr_hub
            .broadcast_jadwal_ujian_update(UjianDetailBroadcast {
                uuid: ujian.uuid.to_string(),
                no_reg: command.no_reg,
                uuid_jadwal_ujian: None,
                status: "active".to_string(),
            });

        Ok(ujian.uuid)
    }
}

// ============================================================================
// 2. UpdateUjian
// ============================================================================

#[derive(Debug)]
pub struct UpdateUjianCommand {
    pub uuid: Uuid,
    pub no_reg: String,
    pub id_jadwal_ujian: Uuid,
    pub status: String,
}

impl Validate for UpdateUjianCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        let mut errs = Vec::new();
        if self.uuid.is_nil() {
            errs.push(Error::problem("NotEmptyValidator", "'Uuid' harus diisi."));
        } else if !is_uuid_v4(self.uuid) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'Uuid' harus dalam format UUID v4 yang valid.",
            ));
        }
        if self.no_reg.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'NoReg' tidak boleh kosong.",
            ));
        }
        if self.id_jadwal_ujian.is_nil() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'IdJadwalUjian' tidak boleh kosong.",
            ));
        } else if !is_uuid_v4(self.id_jadwal_ujian) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'IdJadwalUjian' harus dalam format UUID v4 yang valid.",
            ));
        }
        if self.status.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'Status' tidak boleh kosong.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct UpdateUjianCommandHandler {
    pool: MySqlPool,
    ujian_repo: Arc<dyn UjianRepository>,
    cbt_repo: Arc<dyn CbtRepository>,
    jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
    template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi>,
    timezone: Tz,
}

impl UpdateUjianCommandHandler {
    pub fn new(
        pool: MySqlPool,
        ujian_repo: Arc<dyn UjianRepository>,
        cbt_repo: Arc<dyn CbtRepository>,
        jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
        template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi>,
        timezone: Tz,
    ) -> Self {
        Self {
            pool,
            ujian_repo,
            cbt_repo,
            jadwal_ujian_api,
            template_pertanyaan_api,
            timezone,
        }
    }
}

#[async_trait]
impl CommandHandler<UpdateUjianCommand> for UpdateUjianCommandHandler {
    type Response = ();

    async fn handle(&self, command: UpdateUjianCommand) -> DomainResult<()> {
        // Fixed C# bug: properly return NotFound error instead of dropping Result.Failure.
        let mut existing = self
            .ujian_repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| UjianErrors::not_found(command.uuid))?;

        ensure_not_blocked_status(&existing.status)?;

        let jadwal = self
            .jadwal_ujian_api
            .get(command.id_jadwal_ujian)
            .await
            .ok_or_else(|| jadwal_ujian_not_found(command.id_jadwal_ujian))?;

        ensure_schedule_not_ongoing(&jadwal, self.timezone)?;

        let questions = self
            .template_pertanyaan_api
            .get_all_by_bank_soal(jadwal.id_bank_soal)
            .await;

        let ujian_id = existing.id.ok_or_else(UjianErrors::not_found_reference)?;
        // Fixed C# bug: apply `command.status` on entity.
        existing.update_registration(command.no_reg, jadwal.id, command.status)?;

        let mut uow = UnitOfWork::begin(&self.pool).await?;
        self.cbt_repo
            .delete_by_ujian_tx(uow.tx_mut(), ujian_id)
            .await?;
        self.ujian_repo.update_tx(uow.tx_mut(), &existing).await?;

        let cbt_rows: Vec<Cbt> = questions
            .iter()
            .map(|q| Cbt::create(ujian_id, q.id, None))
            .collect();
        self.cbt_repo
            .insert_batch_tx(uow.tx_mut(), &cbt_rows)
            .await?;

        uow.commit().await
    }
}

// ============================================================================
// 3. RescheduleUjian
// ============================================================================

#[derive(Debug)]
pub struct RescheduleUjianCommand {
    pub no_reg: String,
    pub prev_id_jadwal_ujian: Uuid,
    pub new_id_jadwal_ujian: Uuid,
}

impl Validate for RescheduleUjianCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        let mut errs = Vec::new();
        if self.no_reg.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'NoReg' tidak boleh kosong.",
            ));
        }
        if self.prev_id_jadwal_ujian.is_nil() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'prevIdJadwalUjian' tidak boleh kosong.",
            ));
        } else if !is_uuid_v4(self.prev_id_jadwal_ujian) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'prevIdJadwalUjian' harus dalam format UUID v4 yang valid.",
            ));
        }
        if self.new_id_jadwal_ujian.is_nil() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'newIdJadwalUjian' tidak boleh kosong.",
            ));
        } else if !is_uuid_v4(self.new_id_jadwal_ujian) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'newIdJadwalUjian' harus dalam format UUID v4 yang valid.",
            ));
        }
        if !self.prev_id_jadwal_ujian.is_nil()
            && self.prev_id_jadwal_ujian == self.new_id_jadwal_ujian
        {
            errs.push(Error::problem(
                "NotEqualValidator",
                "'prevIdJadwalUjian' dan 'newIdJadwalUjian' tidak boleh sama.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct RescheduleUjianCommandHandler {
    pool: MySqlPool,
    ujian_repo: Arc<dyn UjianRepository>,
    cbt_repo: Arc<dyn CbtRepository>,
    jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
    template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi>,
    counter_store: RedisCounterStore,
    signalr_hub: SignalRHub,
    enable_trial: bool,
    id_bank_soal_trial: i32,
    timezone: Tz,
}

impl RescheduleUjianCommandHandler {
    #[expect(clippy::too_many_arguments, reason = "CQRS handler dependencies")]
    pub fn new(
        pool: MySqlPool,
        ujian_repo: Arc<dyn UjianRepository>,
        cbt_repo: Arc<dyn CbtRepository>,
        jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
        template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi>,
        counter_store: RedisCounterStore,
        signalr_hub: SignalRHub,
        enable_trial: bool,
        id_bank_soal_trial: i32,
        timezone: Tz,
    ) -> Self {
        Self {
            pool,
            ujian_repo,
            cbt_repo,
            jadwal_ujian_api,
            template_pertanyaan_api,
            counter_store,
            signalr_hub,
            enable_trial,
            id_bank_soal_trial,
            timezone,
        }
    }
}

#[async_trait]
impl CommandHandler<RescheduleUjianCommand> for RescheduleUjianCommandHandler {
    type Response = ();

    async fn handle(&self, command: RescheduleUjianCommand) -> DomainResult<()> {
        let prev_jadwal = self
            .jadwal_ujian_api
            .get(command.prev_id_jadwal_ujian)
            .await
            .ok_or_else(|| jadwal_ujian_not_found(command.prev_id_jadwal_ujian))?;

        let new_jadwal = self
            .jadwal_ujian_api
            .get(command.new_id_jadwal_ujian)
            .await
            .ok_or_else(|| jadwal_ujian_not_found(command.new_id_jadwal_ujian))?;

        let mut existing = self
            .ujian_repo
            .get_by_no_reg_and_jadwal(&command.no_reg, prev_jadwal.id)
            .await?
            .ok_or_else(|| {
                UjianErrors::incorrect_reference_no_reg(
                    command.prev_id_jadwal_ujian,
                    &command.no_reg,
                )
            })?;

        ensure_not_blocked_status(&existing.status)?;
        // Fixed C# bug: enforce date/time validation on new schedule.
        ensure_schedule_not_ongoing(&new_jadwal, self.timezone)?;

        let new_questions = self
            .template_pertanyaan_api
            .get_all_by_bank_soal(new_jadwal.id_bank_soal)
            .await;

        let trial_questions = if self.enable_trial && self.id_bank_soal_trial > 0 {
            self.template_pertanyaan_api
                .get_all_by_bank_soal(self.id_bank_soal_trial)
                .await
        } else {
            Vec::new()
        };

        let old_key = format!("counter_{}", command.prev_id_jadwal_ujian);
        let new_key = format!("counter_{}", command.new_id_jadwal_ujian);
        let old_key_exists = self.counter_store.key_exists(&old_key).await;
        let new_key_exists = self.counter_store.key_exists(&new_key).await;

        let mut uow = UnitOfWork::begin(&self.pool).await?;

        // Fixed C# off-by-one quota check (`>=` instead of `>` before insert).
        if new_jadwal.kuota > 0 {
            let db_count = self
                .ujian_repo
                .count_active_by_jadwal_tx(uow.tx_mut(), new_jadwal.id)
                .await?;
            if db_count >= i64::from(new_jadwal.kuota) {
                return Err(UjianErrors::quota_exhausted2(
                    db_count + 1,
                    new_jadwal.kuota,
                ));
            }
            if new_key_exists {
                let post_counter = self.counter_store.get_counter(&new_key).await + 1;
                if post_counter > i64::from(new_jadwal.kuota) {
                    return Err(UjianErrors::quota_exhausted(post_counter, new_jadwal.kuota));
                }
            }
        }

        // Cancel previous registration.
        existing.change_status("cancel");
        self.ujian_repo.update_tx(uow.tx_mut(), &existing).await?;

        // Clean up any prior cancelled record on `new_jadwal` so UNIQUE(no_reg, id_jadwal_ujian) never fails.
        if let Some(old_on_target) = self
            .ujian_repo
            .get_by_no_reg_and_jadwal_tx(uow.tx_mut(), &command.no_reg, new_jadwal.id)
            .await?
            && old_on_target.status == "cancel"
            && let Some(old_id) = old_on_target.id
        {
            self.cbt_repo
                .delete_by_ujian_tx(uow.tx_mut(), old_id)
                .await?;
            self.ujian_repo.delete_tx(uow.tx_mut(), old_id).await?;
        }

        let new_ujian = Ujian::create(command.no_reg.clone(), new_jadwal.id, "active".to_string())?;
        let new_ujian_id = self.ujian_repo.insert_tx(uow.tx_mut(), &new_ujian).await?;

        let mut cbt_rows: Vec<Cbt> = new_questions
            .iter()
            .map(|q| Cbt::create(new_ujian_id, q.id, None))
            .collect();
        cbt_rows.extend(
            trial_questions
                .iter()
                .map(|q| Cbt::create_trial(new_ujian_id, q.id, None)),
        );
        self.cbt_repo
            .insert_batch_tx(uow.tx_mut(), &cbt_rows)
            .await?;

        uow.commit().await?;

        // Fixed C# Redis bugs: check `old_key` (not `new_key`) before decrementing, and INCREMENT `new_key` (not reset to 0).
        if old_key_exists && self.counter_store.get_counter(&old_key).await > 0 {
            self.counter_store.decrement_counter(&old_key, None).await;
        }
        if new_key_exists {
            self.counter_store.increment_counter(&new_key, None).await;
        }

        self.signalr_hub
            .broadcast_jadwal_ujian_update(UjianDetailBroadcast {
                uuid: command.prev_id_jadwal_ujian.to_string(),
                no_reg: command.no_reg.clone(),
                uuid_jadwal_ujian: None,
                status: "cancel".to_string(),
            });
        self.signalr_hub
            .broadcast_jadwal_ujian_update(UjianDetailBroadcast {
                uuid: command.new_id_jadwal_ujian.to_string(),
                no_reg: command.no_reg,
                uuid_jadwal_ujian: None,
                status: "active".to_string(),
            });

        Ok(())
    }
}

// ============================================================================
// 4. DeleteUjian
// ============================================================================

#[derive(Debug)]
pub struct DeleteUjianCommand {
    pub uuid: Uuid,
    pub no_reg: String,
}

impl Validate for DeleteUjianCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        let mut errs = Vec::new();
        if self.uuid.is_nil() {
            errs.push(Error::problem("NotEmptyValidator", "'Uuid' harus diisi."));
        } else if !is_uuid_v4(self.uuid) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'Uuid' harus dalam format UUID v4 yang valid.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct DeleteUjianCommandHandler {
    pool: MySqlPool,
    ujian_repo: Arc<dyn UjianRepository>,
    cbt_repo: Arc<dyn CbtRepository>,
    jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
    counter_store: RedisCounterStore,
}

impl DeleteUjianCommandHandler {
    pub fn new(
        pool: MySqlPool,
        ujian_repo: Arc<dyn UjianRepository>,
        cbt_repo: Arc<dyn CbtRepository>,
        jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
        counter_store: RedisCounterStore,
    ) -> Self {
        Self {
            pool,
            ujian_repo,
            cbt_repo,
            jadwal_ujian_api,
            counter_store,
        }
    }
}

#[async_trait]
impl CommandHandler<DeleteUjianCommand> for DeleteUjianCommandHandler {
    type Response = ();

    async fn handle(&self, command: DeleteUjianCommand) -> DomainResult<()> {
        let existing = self
            .ujian_repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| UjianErrors::not_found(command.uuid))?;

        if existing.no_reg != command.no_reg {
            return Err(UjianErrors::incorrect_reference_no_reg(
                command.uuid,
                &command.no_reg,
            ));
        }

        let ujian_id = existing.id.ok_or_else(UjianErrors::not_found_reference)?;
        let jadwal = self
            .jadwal_ujian_api
            .get_by_id(existing.id_jadwal_ujian)
            .await;

        let mut uow = UnitOfWork::begin(&self.pool).await?;
        self.cbt_repo
            .delete_by_ujian_tx(uow.tx_mut(), ujian_id)
            .await?;
        self.ujian_repo.delete_tx(uow.tx_mut(), ujian_id).await?;
        uow.commit().await?;

        // Fixed C# Redis bugs: use `jadwal.uuid` (not `ujian.uuid`), allow decrementing 1->0, and await.
        if existing.status != "cancel"
            && let Some(j) = jadwal
        {
            let redis_key = format!("counter_{}", j.uuid);
            if self.counter_store.key_exists(&redis_key).await
                && self.counter_store.get_counter(&redis_key).await > 0
            {
                self.counter_store.decrement_counter(&redis_key, None).await;
            }
        }

        Ok(())
    }
}

// ============================================================================
// 5. CancelUjian
// ============================================================================

#[derive(Debug)]
pub struct CancelUjianCommand {
    pub uuid: Uuid,
    pub no_reg: String,
}

impl Validate for CancelUjianCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        let mut errs = Vec::new();
        if self.uuid.is_nil() {
            errs.push(Error::problem("NotEmptyValidator", "'Uuid' harus diisi."));
        } else if !is_uuid_v4(self.uuid) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'Uuid' harus dalam format UUID v4 yang valid.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct CancelUjianCommandHandler {
    pool: MySqlPool,
    ujian_repo: Arc<dyn UjianRepository>,
    jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
    counter_store: RedisCounterStore,
}

impl CancelUjianCommandHandler {
    pub fn new(
        pool: MySqlPool,
        ujian_repo: Arc<dyn UjianRepository>,
        jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
        counter_store: RedisCounterStore,
    ) -> Self {
        Self {
            pool,
            ujian_repo,
            jadwal_ujian_api,
            counter_store,
        }
    }
}

#[async_trait]
impl CommandHandler<CancelUjianCommand> for CancelUjianCommandHandler {
    type Response = ();

    async fn handle(&self, command: CancelUjianCommand) -> DomainResult<()> {
        let mut existing = self
            .ujian_repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| UjianErrors::not_found(command.uuid))?;

        if existing.no_reg != command.no_reg {
            return Err(UjianErrors::incorrect_reference_no_reg(
                command.uuid,
                &command.no_reg,
            ));
        }

        // Fixed C# NRE bug: cleanly return JadwalUjian IdNotFound if schedule is missing.
        let jadwal = self
            .jadwal_ujian_api
            .get_by_id(existing.id_jadwal_ujian)
            .await
            .ok_or_else(|| jadwal_ujian_id_not_found(existing.id_jadwal_ujian))?;

        ensure_not_blocked_status(&existing.status)?;

        existing.change_status("cancel");
        let mut uow = UnitOfWork::begin(&self.pool).await?;
        self.ujian_repo.update_tx(uow.tx_mut(), &existing).await?;
        uow.commit().await?;

        let redis_key = format!("counter_{}", jadwal.uuid);
        if self.counter_store.key_exists(&redis_key).await
            && self.counter_store.get_counter(&redis_key).await > 0
        {
            self.counter_store.decrement_counter(&redis_key, None).await;
        }

        Ok(())
    }
}

// ============================================================================
// 6. StartUjian
// ============================================================================

#[derive(Debug)]
pub struct StartUjianCommand {
    pub uuid: Uuid,
    pub no_reg: String,
}

impl Validate for StartUjianCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        let mut errs = Vec::new();
        if self.no_reg.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'NoReg' tidak boleh kosong.",
            ));
        }
        if self.uuid.is_nil() {
            errs.push(Error::problem("NotEmptyValidator", "'Uuid' harus diisi."));
        } else if !is_uuid_v4(self.uuid) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'Uuid' harus dalam format UUID v4 yang valid.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct StartUjianCommandHandler {
    pool: MySqlPool,
    ujian_repo: Arc<dyn UjianRepository>,
    log_repo: Arc<dyn LogRepository>,
    signalr_hub: SignalRHub,
}

impl StartUjianCommandHandler {
    pub fn new(
        pool: MySqlPool,
        ujian_repo: Arc<dyn UjianRepository>,
        log_repo: Arc<dyn LogRepository>,
        signalr_hub: SignalRHub,
    ) -> Self {
        Self {
            pool,
            ujian_repo,
            log_repo,
            signalr_hub,
        }
    }
}

#[async_trait]
impl CommandHandler<StartUjianCommand> for StartUjianCommandHandler {
    type Response = ();

    async fn handle(&self, command: StartUjianCommand) -> DomainResult<()> {
        let mut existing = self
            .ujian_repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| UjianErrors::not_found(command.uuid))?;

        if existing.no_reg != command.no_reg {
            return Err(UjianErrors::incorrect_reference_no_reg(
                command.uuid,
                &command.no_reg,
            ));
        }

        ensure_not_blocked_status(&existing.status)?;

        if existing.status == "active" {
            existing.change_status("start");
            let log = LogEvent::create(
                command.no_reg.clone(),
                serialize_audit_event("start ujian", &existing),
            );

            // Atomic UnitOfWork: exam start and audit log commit together (zero lost log_ujian).
            let mut uow = UnitOfWork::begin(&self.pool).await?;
            self.ujian_repo.update_tx(uow.tx_mut(), &existing).await?;
            self.log_repo.insert_tx(uow.tx_mut(), &log).await?;
            uow.commit().await?;

            self.signalr_hub
                .broadcast_jadwal_ujian_update(UjianDetailBroadcast {
                    uuid: command.uuid.to_string(),
                    no_reg: command.no_reg,
                    uuid_jadwal_ujian: None,
                    status: "start".to_string(),
                });
        }

        Ok(())
    }
}

// ============================================================================
// 7. DoneUjian
// ============================================================================

#[derive(Debug)]
pub struct DoneUjianCommand {
    pub uuid: Uuid,
    pub no_reg: String,
    pub mode: Option<String>,
}

impl Validate for DoneUjianCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        let mut errs = Vec::new();
        if self.uuid.is_nil() {
            errs.push(Error::problem("NotEmptyValidator", "'Uuid' harus diisi."));
        } else if !is_uuid_v4(self.uuid) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'Uuid' harus dalam format UUID v4 yang valid.",
            ));
        }
        if self.no_reg.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'NoReg' tidak boleh kosong.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct DoneUjianCommandHandler {
    pool: MySqlPool,
    ujian_repo: Arc<dyn UjianRepository>,
    log_repo: Arc<dyn LogRepository>,
    signalr_hub: SignalRHub,
}

impl DoneUjianCommandHandler {
    pub fn new(
        pool: MySqlPool,
        ujian_repo: Arc<dyn UjianRepository>,
        log_repo: Arc<dyn LogRepository>,
        signalr_hub: SignalRHub,
    ) -> Self {
        Self {
            pool,
            ujian_repo,
            log_repo,
            signalr_hub,
        }
    }
}

#[async_trait]
impl CommandHandler<DoneUjianCommand> for DoneUjianCommandHandler {
    type Response = ();

    async fn handle(&self, command: DoneUjianCommand) -> DomainResult<()> {
        let mut existing = self
            .ujian_repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| UjianErrors::not_found(command.uuid))?;

        if existing.no_reg != command.no_reg {
            return Err(UjianErrors::incorrect_reference_no_reg(
                command.uuid,
                &command.no_reg,
            ));
        }

        if command.mode.as_deref() == Some("trial") {
            existing.mark_trial_done();
            let log = LogEvent::create(
                command.no_reg.clone(),
                serialize_audit_event("done ujian", &existing),
            );
            let mut uow = UnitOfWork::begin(&self.pool).await?;
            self.ujian_repo.update_tx(uow.tx_mut(), &existing).await?;
            self.log_repo.insert_tx(uow.tx_mut(), &log).await?;
            uow.commit().await?;
            return Ok(());
        }

        match existing.status.as_str() {
            "active" => return Err(UjianErrors::schedule_exam_not_started_exam()),
            "cancel" => return Err(UjianErrors::schedule_exam_cancel_exam()),
            "done" => return Err(UjianErrors::schedule_exam_done_exam()),
            "start" => {
                existing.change_status("done");
                let log = LogEvent::create(
                    command.no_reg.clone(),
                    serialize_audit_event("done ujian", &existing),
                );
                let mut uow = UnitOfWork::begin(&self.pool).await?;
                self.ujian_repo.update_tx(uow.tx_mut(), &existing).await?;
                self.log_repo.insert_tx(uow.tx_mut(), &log).await?;
                uow.commit().await?;

                self.signalr_hub
                    .broadcast_jadwal_ujian_update(UjianDetailBroadcast {
                        uuid: command.uuid.to_string(),
                        no_reg: command.no_reg,
                        uuid_jadwal_ujian: None,
                        status: "done".to_string(),
                    });
            }
            _ => {}
        }

        Ok(())
    }
}

// ============================================================================
// 8. UpdateCbt (Submit Answer)
// ============================================================================

#[derive(Debug)]
pub struct UpdateCbtCommand {
    pub uuid_ujian: Uuid,
    pub no_reg: String,
    pub uuid_template_soal: Uuid,
    pub uuid_jawaban_benar: Uuid,
    pub mode: Option<String>,
}

impl Validate for UpdateCbtCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        let mut errs = Vec::new();
        if self.uuid_template_soal.is_nil() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'uuidTemplateSoal' tidak boleh kosong.",
            ));
        } else if !is_uuid_v4(self.uuid_template_soal) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'uuidTemplateSoal' harus dalam format UUID v4 yang valid.",
            ));
        }
        if self.uuid_ujian.is_nil() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'UuidUjian' tidak boleh kosong.",
            ));
        } else if !is_uuid_v4(self.uuid_ujian) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'UuidUjian' harus dalam format UUID v4 yang valid.",
            ));
        }
        if self.uuid_jawaban_benar.is_nil() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'uuidJawabanBenar' tidak boleh kosong.",
            ));
        } else if !is_uuid_v4(self.uuid_jawaban_benar) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'uuidJawabanBenar' harus dalam format UUID v4 yang valid.",
            ));
        }
        if self.no_reg.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'NoReg' tidak boleh kosong.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct UpdateCbtCommandHandler {
    pool: MySqlPool,
    ujian_repo: Arc<dyn UjianRepository>,
    cbt_repo: Arc<dyn CbtRepository>,
    log_repo: Arc<dyn LogRepository>,
    jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
    template_jawaban_api: Arc<dyn TemplateJawabanApi>,
    timezone: Tz,
}

impl UpdateCbtCommandHandler {
    pub fn new(
        pool: MySqlPool,
        ujian_repo: Arc<dyn UjianRepository>,
        cbt_repo: Arc<dyn CbtRepository>,
        log_repo: Arc<dyn LogRepository>,
        jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
        template_jawaban_api: Arc<dyn TemplateJawabanApi>,
        timezone: Tz,
    ) -> Self {
        Self {
            pool,
            ujian_repo,
            cbt_repo,
            log_repo,
            jadwal_ujian_api,
            template_jawaban_api,
            timezone,
        }
    }
}

#[async_trait]
impl CommandHandler<UpdateCbtCommand> for UpdateCbtCommandHandler {
    type Response = ();

    async fn handle(&self, command: UpdateCbtCommand) -> DomainResult<()> {
        // Fixed C# NRE bug: handle missing `existing_ujian`.
        let existing_ujian = self
            .ujian_repo
            .get_by_uuid(command.uuid_ujian)
            .await?
            .ok_or_else(|| UjianErrors::not_found(command.uuid_ujian))?;

        if existing_ujian.no_reg != command.no_reg {
            return Err(UjianErrors::incorrect_reference_no_reg(
                command.uuid_ujian,
                &command.no_reg,
            ));
        }

        let is_trial = command.mode.as_deref() == Some("trial");

        if !is_trial {
            match existing_ujian.status.as_str() {
                "active" => return Err(UjianErrors::schedule_exam_no_start_exam()),
                "done" => return Err(UjianErrors::schedule_exam_done_exam()),
                "cancel" => return Err(UjianErrors::schedule_exam_cancel_exam()),
                _ => {}
            }
        }

        // Fetch schedule, selected answer, and student CBT row concurrently (cuts sequential DB roundtrips).
        let expected_trial = i32::from(is_trial);
        let (jadwal_opt, jawaban_opt, cbt_res) = tokio::join!(
            self.jadwal_ujian_api
                .get_by_id(existing_ujian.id_jadwal_ujian),
            self.template_jawaban_api.get(command.uuid_jawaban_benar),
            self.cbt_repo.find_by_ujian_question_noreg(
                command.uuid_ujian,
                command.uuid_template_soal,
                &command.no_reg,
                expected_trial,
            )
        );

        let jadwal =
            jadwal_opt.ok_or_else(|| jadwal_ujian_id_not_found(existing_ujian.id_jadwal_ujian))?;

        let (mulai, akhir) = parse_and_validate_schedule_window(&jadwal)?;

        // Fixed C# impossible time window (`now < mulai && now > akhir` -> `now < mulai || now > akhir`),
        // enforced in WIB timezone for real (non-trial) exams.
        if !is_trial {
            let now = now_in_tz(self.timezone);
            if now < mulai || now > akhir {
                return Err(UjianErrors::out_range_exam(
                    &mulai.format("%Y-%m-%d %H:%M").to_string(),
                    &akhir.format("%Y-%m-%d %H:%M").to_string(),
                ));
            }
        }

        let jawaban =
            jawaban_opt.ok_or_else(|| template_jawaban_not_found(command.uuid_jawaban_benar))?;

        if jawaban.id <= 0 {
            return Err(UjianErrors::id_jawaban_benar_not_found(
                command.uuid_jawaban_benar,
            ));
        }

        let mut existing_cbt = cbt_res?.ok_or_else(|| {
            CbtErrors::not_found(
                command.uuid_ujian,
                command.uuid_template_soal,
                &command.no_reg,
            )
        })?;

        // Fixed C# `[PR][BUG]`: verify submitted answer belongs to the referenced question!
        if jawaban.id_template_soal != existing_cbt.id_template_soal {
            return Err(UjianErrors::id_jawaban_benar_not_found(
                command.uuid_jawaban_benar,
            ));
        }

        existing_cbt.select_answer(jawaban.id);
        let log = LogEvent::create(
            command.no_reg.clone(),
            serialize_audit_event("update cbt", &existing_cbt),
        );

        // Atomic UnitOfWork: answer update and log_ujian audit row commit together in a single
        // transaction (zero lost audit logs, single InnoDB fsync, single pool connection).
        let mut uow = UnitOfWork::begin(&self.pool).await?;
        self.cbt_repo
            .update_answer_tx(uow.tx_mut(), &existing_cbt)
            .await?;
        self.log_repo.insert_tx(uow.tx_mut(), &log).await?;
        uow.commit().await
    }
}

// ============================================================================
// 9. AllDoneUjian (Background Worker Command)
// ============================================================================

#[derive(Debug)]
pub struct AllDoneUjianCommand;

impl Validate for AllDoneUjianCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        Ok(())
    }
}

#[derive(Debug, FromRow)]
struct ExpiredUjianRow {
    uuid_jadwal_ujian: String,
    no_reg: String,
}

pub struct AllDoneUjianCommandHandler {
    pool: MySqlPool,
    signalr_hub: SignalRHub,
    timezone: Tz,
}

impl AllDoneUjianCommandHandler {
    pub fn new(pool: MySqlPool, signalr_hub: SignalRHub, timezone: Tz) -> Self {
        Self {
            pool,
            signalr_hub,
            timezone,
        }
    }
}

#[async_trait]
impl CommandHandler<AllDoneUjianCommand> for AllDoneUjianCommandHandler {
    type Response = u64;

    async fn handle(&self, _command: AllDoneUjianCommand) -> DomainResult<u64> {
        let now_str = now_in_tz(self.timezone)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string();

        // Fixed C# bugs:
        // 1. Only transitions `'active'` and `'start'` exams — NEVER overwrites `'cancel'`!
        // 2. Single-quoted SQL literals + WIB timestamp parameter.
        // 3. Atomic transaction so selected rows match updated rows.
        let mut uow = UnitOfWork::begin(&self.pool).await?;

        let expired: Vec<ExpiredUjianRow> = sqlx::query_as(
            r"SELECT
                CAST(NULLIF(ju.uuid, '') AS CHAR(36)) AS uuid_jadwal_ujian,
                u.no_reg AS no_reg
              FROM ujian u
              JOIN jadwal_ujian ju ON u.id_jadwal_ujian = ju.id
              WHERE CAST(? AS DATETIME) > TIMESTAMP(ju.tanggal, ju.jam_akhir_ujian)
                AND u.status IN ('active', 'start')",
        )
        .bind(&now_str)
        .fetch_all(&mut **uow.tx_mut())
        .await?;

        if expired.is_empty() {
            uow.commit().await?;
            return Ok(0);
        }

        let update_res = sqlx::query(
            r"UPDATE ujian u
              JOIN jadwal_ujian ju ON u.id_jadwal_ujian = ju.id
              SET u.status = 'done'
              WHERE CAST(? AS DATETIME) > TIMESTAMP(ju.tanggal, ju.jam_akhir_ujian)
                AND u.status IN ('active', 'start')",
        )
        .bind(&now_str)
        .execute(&mut **uow.tx_mut())
        .await?;

        uow.commit().await?;

        let affected = update_res.rows_affected();
        if affected > 0 {
            for row in expired {
                self.signalr_hub
                    .broadcast_jadwal_ujian_update(UjianDetailBroadcast {
                        uuid: row.uuid_jadwal_ujian,
                        no_reg: row.no_reg,
                        uuid_jadwal_ujian: None,
                        status: "done".to_string(),
                    });
            }
        }

        Ok(affected)
    }
}
