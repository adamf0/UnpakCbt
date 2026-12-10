use crate::application::password::prepare_stored_password;
use crate::domain::{Account, AccountErrors, AccountRepository};
use async_trait::async_trait;
use std::sync::Arc;
use unpak_cbt_common::application::messaging::{CommandHandler, Validate};
use unpak_cbt_common::application::validation::{has_special_char, is_uuid_v4};
use unpak_cbt_common::domain::{DomainResult, Error};
use uuid::Uuid;

// --- CreateAccount ---

#[derive(Debug)]
pub struct CreateAccountCommand {
    pub username: String,
    pub password: String,
    pub level: String,
}

impl Validate for CreateAccountCommand {
    fn validate(&self) -> Result<(), Vec<Error>> {
        let mut errs = Vec::new();
        if self.username.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'Username' tidak boleh kosong.",
            ));
        }
        if self.password.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'Password' tidak boleh kosong.",
            ));
        } else {
            if self.password.chars().count() < 8 {
                errs.push(Error::problem(
                    "MinimumLengthValidator",
                    "'Password' harus memiliki minimal 8 karakter.",
                ));
            }
            if !has_special_char(&self.password) {
                errs.push(Error::problem(
                    "RegularExpressionValidator",
                    "'Password' harus mengandung minimal satu karakter spesial.",
                ));
            }
        }
        if self.level.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'Level' tidak boleh kosong.",
            ));
        } else if self.level != "admin" {
            errs.push(Error::problem(
                "EqualValidator",
                format!("'Level' dengan nilai {} tidak dikenali sistem", self.level),
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct CreateAccountCommandHandler {
    repo: Arc<dyn AccountRepository>,
    hash_passwords: bool,
}

impl CreateAccountCommandHandler {
    pub fn new(repo: Arc<dyn AccountRepository>, hash_passwords: bool) -> Self {
        Self {
            repo,
            hash_passwords,
        }
    }
}

#[async_trait]
impl CommandHandler<CreateAccountCommand> for CreateAccountCommandHandler {
    type Response = Uuid;

    async fn handle(&self, command: CreateAccountCommand) -> DomainResult<Uuid> {
        let existing = self.repo.count_by_username(&command.username).await?;
        if existing > 0 {
            return Err(AccountErrors::not_unique(&command.username));
        }

        let stored_pw = prepare_stored_password(&command.password, self.hash_passwords)?;
        let account = Account::create(
            command.username,
            &command.password,
            stored_pw,
            command.level,
            "active".to_string(),
        )?;

        self.repo.insert(&account).await?;
        Ok(account.uuid)
    }
}

// --- UpdateAccount ---

#[derive(Debug)]
pub struct UpdateAccountCommand {
    pub uuid: Uuid,
    pub username: String,
    pub password: Option<String>,
    pub level: String,
}

impl Validate for UpdateAccountCommand {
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
        if self.username.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'Username' tidak boleh kosong.",
            ));
        }
        if self.level.trim().is_empty() {
            errs.push(Error::problem(
                "NotEmptyValidator",
                "'Level' tidak boleh kosong.",
            ));
        } else if self.level != "admin" {
            errs.push(Error::problem(
                "EqualValidator",
                format!("'Level' dengan nilai {} tidak dikenali sistem", self.level),
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct UpdateAccountCommandHandler {
    repo: Arc<dyn AccountRepository>,
    hash_passwords: bool,
}

impl UpdateAccountCommandHandler {
    pub fn new(repo: Arc<dyn AccountRepository>, hash_passwords: bool) -> Self {
        Self {
            repo,
            hash_passwords,
        }
    }
}

#[async_trait]
impl CommandHandler<UpdateAccountCommand> for UpdateAccountCommandHandler {
    type Response = ();

    async fn handle(&self, command: UpdateAccountCommand) -> DomainResult<()> {
        let mut account = self
            .repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| AccountErrors::not_found(command.uuid))?;

        let dup = self
            .repo
            .count_by_username_excluding(&command.username, command.uuid)
            .await?;
        if dup > 0 {
            return Err(AccountErrors::not_unique(&command.username));
        }

        let new_pw_raw = command.password.as_deref().filter(|p| !p.trim().is_empty());

        let prepared = match new_pw_raw {
            Some(raw) => Some((raw, prepare_stored_password(raw, self.hash_passwords)?)),
            None => None,
        };

        account.update_details(command.username, prepared, command.level)?;
        self.repo.update(&account).await
    }
}

// --- StatusAccount ---

#[derive(Debug)]
pub struct StatusAccountCommand {
    pub uuid: Uuid,
    pub status: String,
}

impl Validate for StatusAccountCommand {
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
        } else if self.status != "active" && self.status != "non-active" {
            errs.push(Error::problem(
                "PredicateValidator",
                "'Status' hanya boleh non-active dan active.",
            ));
        }
        if errs.is_empty() { Ok(()) } else { Err(errs) }
    }
}

pub struct StatusAccountCommandHandler {
    repo: Arc<dyn AccountRepository>,
}

impl StatusAccountCommandHandler {
    pub fn new(repo: Arc<dyn AccountRepository>) -> Self {
        Self { repo }
    }
}

#[async_trait]
impl CommandHandler<StatusAccountCommand> for StatusAccountCommandHandler {
    type Response = ();

    async fn handle(&self, command: StatusAccountCommand) -> DomainResult<()> {
        let mut account = self
            .repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| AccountErrors::not_found(command.uuid))?;

        account.change_status(command.status)?;
        self.repo.update(&account).await
    }
}

// --- DeleteAccount ---

#[derive(Debug)]
pub struct DeleteAccountCommand {
    pub uuid: Uuid,
}

impl Validate for DeleteAccountCommand {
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

pub struct DeleteAccountCommandHandler {
    repo: Arc<dyn AccountRepository>,
}

impl DeleteAccountCommandHandler {
    pub fn new(repo: Arc<dyn AccountRepository>) -> Self {
        Self { repo }
    }
}

#[async_trait]
impl CommandHandler<DeleteAccountCommand> for DeleteAccountCommandHandler {
    type Response = ();

    async fn handle(&self, command: DeleteAccountCommand) -> DomainResult<()> {
        let _account = self
            .repo
            .get_by_uuid(command.uuid)
            .await?
            .ok_or_else(|| AccountErrors::not_found(command.uuid))?;

        self.repo.delete(command.uuid).await
    }
}
