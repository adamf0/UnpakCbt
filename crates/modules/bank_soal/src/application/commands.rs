use crate::domain::{BankSoal, BankSoalErrors, BankSoalRepository};
use async_trait::async_trait;
use std::sync::Arc;
use unpak_cbt_common::application::messaging::{CommandHandler, Validate};
use unpak_cbt_common::application::validation::is_uuid_v4;
use unpak_cbt_common::domain::{DomainResult, Error};
use unpak_cbt_jadwal_ujian_public_api::JadwalUjianApi;
use uuid::Uuid;

// --- CreateBankSoal ---

#[derive(Debug)]
pub struct CreateBankSoalCommand {
    pub judul: String,
    pub rule: Option<String>,
}

impl Validate for CreateBankSoalCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        if self.judul.trim().is_empty() {
            return Err(vec![Error::problem(
                "NotEmptyValidator",
                "'Judul' tidak boleh kosong.",
            )]);
        }
        Ok(())
    }
}

pub struct CreateBankSoalCommandHandler {
    repo: Arc<dyn BankSoalRepository>,
}

impl CreateBankSoalCommandHandler {
    pub fn new(repo: Arc<dyn BankSoalRepository>) -> Self {
        Self { repo }
    }
}

#[async_trait]
impl CommandHandler<CreateBankSoalCommand> for CreateBankSoalCommandHandler {
    type Response = Uuid;

    async fn handle(&self, command: CreateBankSoalCommand) -> DomainResult<Uuid> {
        let entity = BankSoal::create(command.judul, command.rule, Some("non-active".to_string()))?;
        self.repo.insert(&entity).await?;
        Ok(entity.uuid)
    }
}

// --- UpdateBankSoal ---

#[derive(Debug)]
pub struct UpdateBankSoalCommand {
    pub uuid: Uuid,
    pub judul: String,
    pub rule: Option<String>,
}

impl Validate for UpdateBankSoalCommand {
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
        if self.judul.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'Judul' tidak boleh kosong.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct UpdateBankSoalCommandHandler {
    repo: Arc<dyn BankSoalRepository>,
}

impl UpdateBankSoalCommandHandler {
    pub fn new(repo: Arc<dyn BankSoalRepository>) -> Self {
        Self { repo }
    }
}

#[async_trait]
impl CommandHandler<UpdateBankSoalCommand> for UpdateBankSoalCommandHandler {
    type Response = ();

    async fn handle(&self, command: UpdateBankSoalCommand) -> DomainResult<()> {
        let mut entity = self
            .repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| BankSoalErrors::not_found(command.uuid))?;

        entity.update_details(command.judul, command.rule)?;
        self.repo.update(&entity).await
    }
}

// --- StatusBankSoal ---

#[derive(Debug)]
pub struct StatusBankSoalCommand {
    pub uuid: Uuid,
    pub status: String,
}

impl Validate for StatusBankSoalCommand {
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
        if self.status.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'Status' tidak boleh kosong.",
            ));
        } else if self.status != "non-active" && self.status != "active" {
            errs.push(Error::problem(
                "PredicateValidator",
                "'Status' hanya boleh non-active dan active.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct StatusBankSoalCommandHandler {
    repo: Arc<dyn BankSoalRepository>,
}

impl StatusBankSoalCommandHandler {
    pub fn new(repo: Arc<dyn BankSoalRepository>) -> Self {
        Self { repo }
    }
}

#[async_trait]
impl CommandHandler<StatusBankSoalCommand> for StatusBankSoalCommandHandler {
    type Response = ();

    async fn handle(&self, command: StatusBankSoalCommand) -> DomainResult<()> {
        let mut entity = self
            .repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| BankSoalErrors::not_found(command.uuid))?;

        entity.change_status(command.status)?;
        self.repo.update(&entity).await
    }
}

// --- DeleteBankSoal ---

#[derive(Debug)]
pub struct DeleteBankSoalCommand {
    pub uuid: Uuid,
}

impl Validate for DeleteBankSoalCommand {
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

pub struct DeleteBankSoalCommandHandler {
    repo: Arc<dyn BankSoalRepository>,
    jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
}

impl DeleteBankSoalCommandHandler {
    pub fn new(
        repo: Arc<dyn BankSoalRepository>,
        jadwal_ujian_api: Arc<dyn JadwalUjianApi>,
    ) -> Self {
        Self {
            repo,
            jadwal_ujian_api,
        }
    }
}

#[async_trait]
impl CommandHandler<DeleteBankSoalCommand> for DeleteBankSoalCommandHandler {
    type Response = ();

    async fn handle(&self, command: DeleteBankSoalCommand) -> DomainResult<()> {
        let _entity = self
            .repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| BankSoalErrors::not_found(command.uuid))?;

        let registered = self
            .jadwal_ujian_api
            .count_by_bank_soal_has_registered_maba(command.uuid)
            .await;

        if registered > 0 {
            return Err(BankSoalErrors::command_abort(command.uuid, "Delete"));
        }

        self.repo.delete(command.uuid).await
    }
}
