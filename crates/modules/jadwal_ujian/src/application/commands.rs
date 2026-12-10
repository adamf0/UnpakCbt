use crate::domain::{JadwalUjian, JadwalUjianErrors, JadwalUjianRepository};
use async_trait::async_trait;
use chrono_tz::Tz;
use std::sync::Arc;
use std::time::Duration;
use unpak_cbt_bank_soal_public_api::{BankSoalApi, bank_soal_not_found};
use unpak_cbt_common::application::messaging::{CommandHandler, Validate};
use unpak_cbt_common::application::validation::{
    is_uuid_v4, is_valid_date_yyyy_mm_dd, is_valid_time_hh_mm,
};
use unpak_cbt_common::domain::{DomainResult, Error};
use unpak_cbt_common::infrastructure::{
    RedisCounterStore, parse_schedule_datetime, ttl_seconds_until,
};
use uuid::Uuid;

fn validate_schedule_fields(
    kuota: i32,
    tanggal: &str,
    jam_mulai: &str,
    jam_akhir: &str,
    errs: &mut Vec<Error>,
) {
    if kuota == 0 {
        errs.push(Error::problem(
            "NotEmptyValidator",
            "'Kuota' tidak boleh kosong.",
        ));
    } else if kuota < -1 {
        errs.push(Error::problem(
            "PredicateValidator",
            "'Kuota' harus lebih dari 0, kecuali -1 untuk tanpa batas.",
        ));
    }

    if tanggal.trim().is_empty() {
        errs.push(Error::problem(
            "NotEmptyValidator",
            "'Tanggal' tidak boleh kosong.",
        ));
    } else if !is_valid_date_yyyy_mm_dd(tanggal) {
        errs.push(Error::problem(
            "PredicateValidator",
            "'Tanggal' harus dalam format yyyy-MM-dd.",
        ));
    }

    if jam_mulai.trim().is_empty() {
        errs.push(Error::problem(
            "NotEmptyValidator",
            "'JamMulai' tidak boleh kosong.",
        ));
    } else if !is_valid_time_hh_mm(jam_mulai) {
        errs.push(Error::problem(
            "PredicateValidator",
            "'JamMulai' harus dalam format HH:mm.",
        ));
    }

    if jam_akhir.trim().is_empty() {
        errs.push(Error::problem(
            "NotEmptyValidator",
            "'JamAkhir' tidak boleh kosong.",
        ));
    } else if !is_valid_time_hh_mm(jam_akhir) {
        errs.push(Error::problem(
            "PredicateValidator",
            "'JamAkhir' harus dalam format HH:mm.",
        ));
    } else if jam_akhir <= jam_mulai {
        errs.push(Error::problem(
            "GreaterThanValidator",
            "'JamAkhir' harus lebih besar dari 'JamMulai'.",
        ));
    }
}

// --- CreateJadwalUjian ---

#[derive(Debug)]
pub struct CreateJadwalUjianCommand {
    pub deskripsi: Option<String>,
    pub kuota: i32,
    pub tanggal: String,
    pub jam_mulai: String,
    pub jam_akhir: String,
    pub id_bank_soal: Uuid,
}

impl Validate for CreateJadwalUjianCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        let mut errs = Vec::new();
        validate_schedule_fields(
            self.kuota,
            &self.tanggal,
            &self.jam_mulai,
            &self.jam_akhir,
            &mut errs,
        );
        if self.id_bank_soal.is_nil() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'IdBankSoal' tidak boleh kosong.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct CreateJadwalUjianCommandHandler {
    repo: Arc<dyn JadwalUjianRepository>,
    bank_soal_api: Arc<dyn BankSoalApi>,
    counter_store: RedisCounterStore,
    timezone: Tz,
}

impl CreateJadwalUjianCommandHandler {
    pub fn new(
        repo: Arc<dyn JadwalUjianRepository>,
        bank_soal_api: Arc<dyn BankSoalApi>,
        counter_store: RedisCounterStore,
        timezone: Tz,
    ) -> Self {
        Self {
            repo,
            bank_soal_api,
            counter_store,
            timezone,
        }
    }
}

#[async_trait]
impl CommandHandler<CreateJadwalUjianCommand> for CreateJadwalUjianCommandHandler {
    type Response = Uuid;

    async fn handle(&self, command: CreateJadwalUjianCommand) -> DomainResult<Uuid> {
        let bank_soal = self
            .bank_soal_api
            .get(command.id_bank_soal)
            .await
            .ok_or_else(|| bank_soal_not_found(command.id_bank_soal))?;

        let entity = JadwalUjian::create(
            command.deskripsi,
            command.kuota,
            command.tanggal.clone(),
            command.jam_mulai.clone(),
            command.jam_akhir.clone(),
            bank_soal.id,
        )?;

        self.repo.insert(&entity).await?;

        // Fixed C# timezone + expiry bug: expire Redis counter at exam end (`jam_akhir`) in WIB.
        let ttl = parse_schedule_datetime(&entity.tanggal, &entity.jam_akhir)
            .and_then(|end_dt| ttl_seconds_until(end_dt, self.timezone))
            .map(Duration::from_secs);

        let redis_key = format!("counter_{}", entity.uuid);
        self.counter_store.reset_counter(&redis_key, 0, ttl).await;

        Ok(entity.uuid)
    }
}

// --- UpdateJadwalUjian ---

#[derive(Debug)]
pub struct UpdateJadwalUjianCommand {
    pub uuid: Uuid,
    pub deskripsi: Option<String>,
    pub kuota: i32,
    pub tanggal: String,
    pub jam_mulai: String,
    pub jam_akhir: String,
}

impl Validate for UpdateJadwalUjianCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        let mut errs = Vec::new();
        if self.uuid.is_nil() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'Uuid' tidak boleh kosong.",
            ));
        } else if !is_uuid_v4(self.uuid) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'Uuid' harus dalam format UUID v4 yang valid.",
            ));
        }
        validate_schedule_fields(
            self.kuota,
            &self.tanggal,
            &self.jam_mulai,
            &self.jam_akhir,
            &mut errs,
        );
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct UpdateJadwalUjianCommandHandler {
    repo: Arc<dyn JadwalUjianRepository>,
    counter_store: RedisCounterStore,
    timezone: Tz,
}

impl UpdateJadwalUjianCommandHandler {
    pub fn new(
        repo: Arc<dyn JadwalUjianRepository>,
        counter_store: RedisCounterStore,
        timezone: Tz,
    ) -> Self {
        Self {
            repo,
            counter_store,
            timezone,
        }
    }
}

#[async_trait]
impl CommandHandler<UpdateJadwalUjianCommand> for UpdateJadwalUjianCommandHandler {
    type Response = ();

    async fn handle(&self, command: UpdateJadwalUjianCommand) -> DomainResult<()> {
        let mut entity = self
            .repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| JadwalUjianErrors::not_found(command.uuid))?;

        let time_changed = entity.update_details(
            command.deskripsi,
            command.kuota,
            command.tanggal,
            command.jam_mulai,
            command.jam_akhir,
        )?;

        self.repo.update(&entity).await?;

        if time_changed {
            let ttl = parse_schedule_datetime(&entity.tanggal, &entity.jam_akhir)
                .and_then(|end_dt| ttl_seconds_until(end_dt, self.timezone))
                .map(Duration::from_secs);
            let redis_key = format!("counter_{}", entity.uuid);
            let current_count = self.counter_store.get_counter(&redis_key).await;
            self.counter_store
                .reset_counter(&redis_key, current_count, ttl)
                .await;
        }

        Ok(())
    }
}

// --- DeleteJadwalUjian ---

#[derive(Debug)]
pub struct DeleteJadwalUjianCommand {
    pub uuid: Uuid,
}

impl Validate for DeleteJadwalUjianCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        let mut errs = Vec::new();
        if self.uuid.is_nil() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'uuid' tidak boleh kosong.",
            ));
        } else if !is_uuid_v4(self.uuid) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'Uuid' harus dalam format UUID v4 yang valid.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct DeleteJadwalUjianCommandHandler {
    repo: Arc<dyn JadwalUjianRepository>,
    counter_store: RedisCounterStore,
}

impl DeleteJadwalUjianCommandHandler {
    pub fn new(repo: Arc<dyn JadwalUjianRepository>, counter_store: RedisCounterStore) -> Self {
        Self {
            repo,
            counter_store,
        }
    }
}

#[async_trait]
impl CommandHandler<DeleteJadwalUjianCommand> for DeleteJadwalUjianCommandHandler {
    type Response = ();

    async fn handle(&self, command: DeleteJadwalUjianCommand) -> DomainResult<()> {
        let _entity = self
            .repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| JadwalUjianErrors::not_found(command.uuid))?;

        self.repo.delete(command.uuid).await?;

        let redis_key = format!("counter_{}", command.uuid);
        self.counter_store.delete_key(&redis_key).await;

        Ok(())
    }
}
