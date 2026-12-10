use crate::domain::{TemplateJawaban, TemplateJawabanErrors, TemplateJawabanRepository};
use async_trait::async_trait;
use std::sync::Arc;
use unpak_cbt_common::application::messaging::{CommandHandler, Validate};
use unpak_cbt_common::application::validation::is_uuid_v4;
use unpak_cbt_common::domain::{DomainResult, Error};
use unpak_cbt_common::presentation::FileProvider;
use unpak_cbt_template_pertanyaan_public_api::{
    TemplatePertanyaanApi, template_pertanyaan_not_found,
};
use uuid::Uuid;

// --- CreateTemplateJawaban ---

#[derive(Debug)]
pub struct CreateTemplateJawabanCommand {
    pub id_template_soal: Uuid,
    pub jawaban_text: Option<String>,
    pub jawaban_img: Option<String>,
}

impl Validate for CreateTemplateJawabanCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        let mut errs = Vec::new();
        if self.id_template_soal.is_nil() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'IdTemplateSoal' tidak boleh kosong.",
            ));
        }
        let has_text = self
            .jawaban_text
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        let has_img = self
            .jawaban_img
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if !has_text && !has_img {
            errs.push(Error::problem(
                "PredicateValidator",
                "Minimal satu dari 'JawabanText' atau 'JawabanImg' harus diisi.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct CreateTemplateJawabanCommandHandler {
    repo: Arc<dyn TemplateJawabanRepository>,
    template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi>,
}

impl CreateTemplateJawabanCommandHandler {
    pub fn new(
        repo: Arc<dyn TemplateJawabanRepository>,
        template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi>,
    ) -> Self {
        Self {
            repo,
            template_pertanyaan_api,
        }
    }
}

#[async_trait]
impl CommandHandler<CreateTemplateJawabanCommand> for CreateTemplateJawabanCommandHandler {
    type Response = Uuid;

    async fn handle(&self, command: CreateTemplateJawabanCommand) -> DomainResult<Uuid> {
        let pertanyaan = self
            .template_pertanyaan_api
            .get(command.id_template_soal)
            .await
            .ok_or_else(|| template_pertanyaan_not_found(command.id_template_soal))?;

        let entity =
            TemplateJawaban::create(pertanyaan.id, command.jawaban_text, command.jawaban_img)?;
        self.repo.insert(&entity).await?;
        Ok(entity.uuid)
    }
}

// --- UpdateTemplateJawaban ---

#[derive(Debug)]
pub struct UpdateTemplateJawabanCommand {
    pub uuid: Uuid,
    pub id_template_soal: Uuid,
    pub jawaban_text: Option<String>,
    pub jawaban_img: Option<String>,
}

impl Validate for UpdateTemplateJawabanCommand {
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
        if self.id_template_soal.is_nil() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'IdTemplateSoal' tidak boleh kosong.",
            ));
        } else if !is_uuid_v4(self.id_template_soal) {
            errs.push(Error::problem(
                "PredicateValidator",
                "'IdTemplateSoal' harus dalam format UUID v4 yang valid.",
            ));
        }
        // Note: text-or-image invariant is checked on the aggregate in handler so existing
        // image-only rows can update `id_template_soal` without re-uploading the image.
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct UpdateTemplateJawabanCommandHandler {
    repo: Arc<dyn TemplateJawabanRepository>,
    template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi>,
    file_provider: FileProvider,
}

impl UpdateTemplateJawabanCommandHandler {
    pub fn new(
        repo: Arc<dyn TemplateJawabanRepository>,
        template_pertanyaan_api: Arc<dyn TemplatePertanyaanApi>,
        file_provider: FileProvider,
    ) -> Self {
        Self {
            repo,
            template_pertanyaan_api,
            file_provider,
        }
    }
}

#[async_trait]
impl CommandHandler<UpdateTemplateJawabanCommand> for UpdateTemplateJawabanCommandHandler {
    type Response = ();

    async fn handle(&self, command: UpdateTemplateJawabanCommand) -> DomainResult<()> {
        let mut entity = self
            .repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| TemplateJawabanErrors::not_found(command.uuid))?;

        let pertanyaan = self
            .template_pertanyaan_api
            .get(command.id_template_soal)
            .await
            .ok_or_else(|| template_pertanyaan_not_found(command.id_template_soal))?;

        let replaced_old_img =
            entity.update_details(pertanyaan.id, command.jawaban_text, command.jawaban_img)?;

        self.repo.update(&entity).await?;

        if let Some(old_path) = replaced_old_img {
            self.file_provider.delete_relative_file(&old_path).await;
        }

        Ok(())
    }
}

// --- DeleteTemplateJawaban ---

#[derive(Debug)]
pub struct DeleteTemplateJawabanCommand {
    pub uuid: Uuid,
}

impl Validate for DeleteTemplateJawabanCommand {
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

pub struct DeleteTemplateJawabanCommandHandler {
    repo: Arc<dyn TemplateJawabanRepository>,
    file_provider: FileProvider,
}

impl DeleteTemplateJawabanCommandHandler {
    pub fn new(repo: Arc<dyn TemplateJawabanRepository>, file_provider: FileProvider) -> Self {
        Self {
            repo,
            file_provider,
        }
    }
}

#[async_trait]
impl CommandHandler<DeleteTemplateJawabanCommand> for DeleteTemplateJawabanCommandHandler {
    type Response = ();

    async fn handle(&self, command: DeleteTemplateJawabanCommand) -> DomainResult<()> {
        let entity = self
            .repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| TemplateJawabanErrors::not_found(command.uuid))?;

        self.repo.delete(command.uuid).await?;

        if let Some(img_path) = entity.jawaban_img.as_deref() {
            self.file_provider.delete_relative_file(img_path).await;
        }

        Ok(())
    }
}
