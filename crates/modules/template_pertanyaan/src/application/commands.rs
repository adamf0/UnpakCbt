use crate::domain::{TemplatePertanyaan, TemplatePertanyaanErrors, TemplatePertanyaanRepository};
use async_trait::async_trait;
use std::sync::Arc;
use unpak_cbt_bank_soal_public_api::{BankSoalApi, bank_soal_not_found};
use unpak_cbt_common::application::messaging::{CommandHandler, Validate};
use unpak_cbt_common::application::validation::is_uuid_v4;
use unpak_cbt_common::domain::{DomainResult, Error};
use unpak_cbt_common::presentation::FileProvider;
use unpak_cbt_template_jawaban_public_api::{TemplateJawabanApi, template_jawaban_not_found};
use uuid::Uuid;

// --- CreateTemplatePertanyaan ---

#[derive(Debug)]
pub struct CreateTemplatePertanyaanCommand {
    pub id_bank_soal: Uuid,
    pub tipe: String,
    pub pertanyaan: Option<String>,
    pub gambar: Option<String>,
    pub jawaban: Option<Uuid>,
    pub bobot: Option<i32>,
    pub state: String,
}

impl Validate for CreateTemplatePertanyaanCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        let mut errs = Vec::new();
        if self.id_bank_soal.is_nil() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'IdBankSoal' tidak boleh kosong.",
            ));
        } else if !is_uuid_v4(self.id_bank_soal) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'IdBankSoal' harus dalam format UUID v4 yang valid.",
            ));
        }
        if self.tipe.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'Tipe' tidak boleh kosong.",
            ));
        }
        if self.state.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'State' tidak boleh kosong.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct CreateTemplatePertanyaanCommandHandler {
    repo: Arc<dyn TemplatePertanyaanRepository>,
    bank_soal_api: Arc<dyn BankSoalApi>,
    template_jawaban_api: Arc<dyn TemplateJawabanApi>,
}

impl CreateTemplatePertanyaanCommandHandler {
    pub fn new(
        repo: Arc<dyn TemplatePertanyaanRepository>,
        bank_soal_api: Arc<dyn BankSoalApi>,
        template_jawaban_api: Arc<dyn TemplateJawabanApi>,
    ) -> Self {
        Self {
            repo,
            bank_soal_api,
            template_jawaban_api,
        }
    }
}

#[async_trait]
impl CommandHandler<CreateTemplatePertanyaanCommand> for CreateTemplatePertanyaanCommandHandler {
    type Response = Uuid;

    async fn handle(&self, command: CreateTemplatePertanyaanCommand) -> DomainResult<Uuid> {
        let bank_soal = self
            .bank_soal_api
            .get(command.id_bank_soal)
            .await
            .ok_or_else(|| bank_soal_not_found(command.id_bank_soal))?;

        let jawaban_benar = match command.jawaban {
            Some(jawaban_uuid) => {
                let tj = self
                    .template_jawaban_api
                    .get(jawaban_uuid)
                    .await
                    .ok_or_else(|| template_jawaban_not_found(jawaban_uuid))?;
                Some(tj.id)
            }
            None => None,
        };

        let entity = TemplatePertanyaan::create(
            bank_soal.id,
            command.tipe,
            command.pertanyaan,
            command.gambar,
            jawaban_benar,
            command.bobot,
            Some(command.state),
        )?;

        self.repo.insert(&entity).await?;
        Ok(entity.uuid)
    }
}

// --- UpdateTemplatePertanyaan ---

#[derive(Debug)]
pub struct UpdateTemplatePertanyaanCommand {
    pub uuid: Uuid,
    pub id_bank_soal: Uuid,
    pub tipe: String,
    pub pertanyaan: Option<String>,
    pub gambar: Option<String>,
    pub jawaban: Option<Uuid>,
    pub bobot: i32,
    pub state: Option<String>,
}

impl Validate for UpdateTemplatePertanyaanCommand {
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
        if self.id_bank_soal.is_nil() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'IdBankSoal' tidak boleh kosong.",
            ));
        } else if !is_uuid_v4(self.id_bank_soal) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'IdBankSoal' harus dalam format UUID v4 yang valid.",
            ));
        }
        if self.tipe.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'Tipe' tidak boleh kosong.",
            ));
        }
        if self.bobot == 0 {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'Bobot' tidak boleh kosong.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct UpdateTemplatePertanyaanCommandHandler {
    repo: Arc<dyn TemplatePertanyaanRepository>,
    bank_soal_api: Arc<dyn BankSoalApi>,
    template_jawaban_api: Arc<dyn TemplateJawabanApi>,
    file_provider: FileProvider,
}

impl UpdateTemplatePertanyaanCommandHandler {
    pub fn new(
        repo: Arc<dyn TemplatePertanyaanRepository>,
        bank_soal_api: Arc<dyn BankSoalApi>,
        template_jawaban_api: Arc<dyn TemplateJawabanApi>,
        file_provider: FileProvider,
    ) -> Self {
        Self {
            repo,
            bank_soal_api,
            template_jawaban_api,
            file_provider,
        }
    }
}

#[async_trait]
impl CommandHandler<UpdateTemplatePertanyaanCommand> for UpdateTemplatePertanyaanCommandHandler {
    type Response = ();

    async fn handle(&self, command: UpdateTemplatePertanyaanCommand) -> DomainResult<()> {
        let mut entity = self
            .repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| TemplatePertanyaanErrors::not_found(command.uuid))?;

        let bank_soal = self
            .bank_soal_api
            .get(command.id_bank_soal)
            .await
            .ok_or_else(|| bank_soal_not_found(command.id_bank_soal))?;

        let jawaban_benar = match command.jawaban {
            Some(jawaban_uuid) => {
                let tj = self
                    .template_jawaban_api
                    .get(jawaban_uuid)
                    .await
                    .ok_or_else(|| template_jawaban_not_found(jawaban_uuid))?;
                Some(tj.id)
            }
            None => None,
        };

        let replaced_old_img = entity.update_details(
            bank_soal.id,
            command.tipe,
            command.pertanyaan,
            command.gambar,
            jawaban_benar,
            command.bobot,
            command.state,
        )?;

        self.repo.update(&entity).await?;

        // Clean up previous image file if replaced.
        if let Some(old_path) = replaced_old_img {
            self.file_provider.delete_relative_file(&old_path).await;
        }

        Ok(())
    }
}

// --- DeleteTemplatePertanyaan ---

#[derive(Debug)]
pub struct DeleteTemplatePertanyaanCommand {
    pub uuid: Uuid,
}

impl Validate for DeleteTemplatePertanyaanCommand {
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

pub struct DeleteTemplatePertanyaanCommandHandler {
    repo: Arc<dyn TemplatePertanyaanRepository>,
    file_provider: FileProvider,
}

impl DeleteTemplatePertanyaanCommandHandler {
    pub fn new(repo: Arc<dyn TemplatePertanyaanRepository>, file_provider: FileProvider) -> Self {
        Self {
            repo,
            file_provider,
        }
    }
}

#[async_trait]
impl CommandHandler<DeleteTemplatePertanyaanCommand> for DeleteTemplatePertanyaanCommandHandler {
    type Response = ();

    async fn handle(&self, command: DeleteTemplatePertanyaanCommand) -> DomainResult<()> {
        let entity = self
            .repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| TemplatePertanyaanErrors::not_found(command.uuid))?;

        self.repo.delete(command.uuid).await?;

        if let Some(img_path) = entity.pertanyaan_img.as_deref() {
            self.file_provider.delete_relative_file(img_path).await;
        }

        Ok(())
    }
}

// --- RemoveImageTemplatePertanyaan ---

#[derive(Debug)]
pub struct RemoveImageTemplatePertanyaanCommand {
    pub uuid: Uuid,
}

impl Validate for RemoveImageTemplatePertanyaanCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        if self.uuid.is_nil() {
            return Err(vec![Error::problem(
                "NotEmptyValidator",
                "'Uuid' harus diisi.",
            )]);
        }
        Ok(())
    }
}

pub struct RemoveImageTemplatePertanyaanCommandHandler {
    repo: Arc<dyn TemplatePertanyaanRepository>,
    file_provider: FileProvider,
}

impl RemoveImageTemplatePertanyaanCommandHandler {
    pub fn new(repo: Arc<dyn TemplatePertanyaanRepository>, file_provider: FileProvider) -> Self {
        Self {
            repo,
            file_provider,
        }
    }
}

#[async_trait]
impl CommandHandler<RemoveImageTemplatePertanyaanCommand>
    for RemoveImageTemplatePertanyaanCommandHandler
{
    type Response = ();

    async fn handle(&self, command: RemoveImageTemplatePertanyaanCommand) -> DomainResult<()> {
        let mut entity = self
            .repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| TemplatePertanyaanErrors::not_found(command.uuid))?;

        let old_img = entity.remove_image();
        self.repo.update(&entity).await?;

        if let Some(path) = old_img {
            self.file_provider.delete_relative_file(&path).await;
        }

        Ok(())
    }
}
