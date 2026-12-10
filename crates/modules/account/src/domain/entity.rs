use crate::domain::errors::AccountErrors;
use chrono::{DateTime, Utc};
use unpak_cbt_common::application::validation::has_special_char;
use unpak_cbt_common::domain::{DomainEvent, DomainResult, EntityEvents};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct AccountCreatedDomainEvent {
    id: Uuid,
    occurred_on_utc: DateTime<Utc>,
    pub event_id: Uuid,
}

impl AccountCreatedDomainEvent {
    pub fn new(account_uuid: Uuid) -> Self {
        Self {
            id: Uuid::new_v4(),
            occurred_on_utc: Utc::now(),
            event_id: account_uuid,
        }
    }
}

impl DomainEvent for AccountCreatedDomainEvent {
    fn id(&self) -> Uuid {
        self.id
    }

    fn occurred_on_utc(&self) -> DateTime<Utc> {
        self.occurred_on_utc
    }

    fn event_name(&self) -> &'static str {
        "AccountCreatedDomainEvent"
    }
}

#[derive(Debug)]
pub struct Account {
    pub id: Option<i32>,
    pub uuid: Uuid,
    pub username: String,
    pub password: String,
    pub level: String,
    pub status: String,
    events: EntityEvents,
}

impl Account {
    pub fn validate_password_policy(raw_password: &str) -> DomainResult<()> {
        if raw_password.trim().is_empty() {
            return Err(AccountErrors::empty_password());
        }
        if raw_password.chars().count() < 8 {
            return Err(AccountErrors::min_password());
        }
        if !has_special_char(raw_password) {
            return Err(AccountErrors::special_charcter_password());
        }
        Ok(())
    }

    pub fn create(
        username: String,
        raw_password: &str,
        stored_password: String,
        level: String,
        status: String,
    ) -> DomainResult<Self> {
        if username.trim().is_empty() {
            return Err(AccountErrors::empty_username());
        }
        Self::validate_password_policy(raw_password)?;
        if level.trim().is_empty() {
            return Err(AccountErrors::empty_level());
        }
        if level != "admin" {
            return Err(AccountErrors::invalid_level(&level));
        }

        let uuid = Uuid::new_v4();
        let mut events = EntityEvents::new();
        events.raise(AccountCreatedDomainEvent::new(uuid));

        Ok(Self {
            id: None,
            uuid,
            username,
            password: stored_password,
            level,
            status,
            events,
        })
    }

    pub fn reconstitute(
        id: i32,
        uuid: Uuid,
        username: String,
        password: String,
        level: String,
        status: String,
    ) -> Self {
        Self {
            id: Some(id),
            uuid,
            username,
            password,
            level,
            status,
            events: EntityEvents::new(),
        }
    }

    pub fn update_details(
        &mut self,
        username: String,
        new_password: Option<(&str, String)>,
        level: String,
    ) -> DomainResult<()> {
        if username.trim().is_empty() {
            return Err(AccountErrors::empty_username());
        }
        if let Some((raw, stored)) = new_password {
            Self::validate_password_policy(raw)?;
            self.password = stored;
        }
        if level.trim().is_empty() {
            return Err(AccountErrors::empty_level());
        }
        if level != "admin" {
            return Err(AccountErrors::invalid_level(&level));
        }
        self.username = username;
        self.level = level;
        Ok(())
    }

    pub fn change_status(&mut self, status: String) -> DomainResult<()> {
        if status != "active" && status != "non-active" {
            return Err(AccountErrors::invalid_args(
                "'Status' hanya boleh non-active dan active.",
            ));
        }
        self.status = status;
        Ok(())
    }

    pub fn events(&self) -> &EntityEvents {
        &self.events
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_account_enforces_domain_rules() {
        assert!(
            Account::create(
                "".into(),
                "Admin@123",
                "Admin@123".into(),
                "admin".into(),
                "active".into()
            )
            .is_err()
        );
        assert!(
            Account::create(
                "admin".into(),
                "short!",
                "short!".into(),
                "admin".into(),
                "active".into()
            )
            .is_err()
        );
        assert!(
            Account::create(
                "admin".into(),
                "Admin1234",
                "Admin1234".into(),
                "admin".into(),
                "active".into()
            )
            .is_err()
        );
        assert!(
            Account::create(
                "admin".into(),
                "Admin@123",
                "Admin@123".into(),
                "student".into(),
                "active".into()
            )
            .is_err()
        );
        let ok = Account::create(
            "admin".into(),
            "Admin@123",
            "Admin@123".into(),
            "admin".into(),
            "active".into(),
        );
        assert!(ok.is_ok());
        if let Ok(acc) = ok {
            assert_eq!(acc.events().domain_events().len(), 1);
        }
    }
}
