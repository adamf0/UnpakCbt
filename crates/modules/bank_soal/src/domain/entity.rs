use crate::domain::errors::BankSoalErrors;
use chrono::{DateTime, Utc};
use unpak_cbt_common::domain::{DomainEvent, DomainResult, EntityEvents};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct BankSoalCreatedDomainEvent {
    id: Uuid,
    occurred_on_utc: DateTime<Utc>,
    pub event_id: Uuid,
}

impl BankSoalCreatedDomainEvent {
    pub fn new(bank_soal_uuid: Uuid) -> Self {
        Self {
            id: Uuid::new_v4(),
            occurred_on_utc: Utc::now(),
            event_id: bank_soal_uuid,
        }
    }
}

impl DomainEvent for BankSoalCreatedDomainEvent {
    fn id(&self) -> Uuid {
        self.id
    }

    fn occurred_on_utc(&self) -> DateTime<Utc> {
        self.occurred_on_utc
    }

    fn event_name(&self) -> &'static str {
        "BankSoalCreatedDomainEvent"
    }
}

#[derive(Debug)]
pub struct BankSoal {
    pub id: Option<i32>,
    pub uuid: Uuid,
    pub judul: String,
    pub rule: Option<String>,
    pub status: Option<String>,
    events: EntityEvents,
}

impl BankSoal {
    pub fn create(
        judul: String,
        rule: Option<String>,
        status: Option<String>,
    ) -> DomainResult<Self> {
        if judul.trim().is_empty() {
            return Err(BankSoalErrors::empty_title());
        }
        let uuid = Uuid::new_v4();
        let mut events = EntityEvents::new();
        events.raise(BankSoalCreatedDomainEvent::new(uuid));

        Ok(Self {
            id: None,
            uuid,
            judul,
            rule,
            status,
            events,
        })
    }

    pub fn reconstitute(
        id: i32,
        uuid: Uuid,
        judul: String,
        rule: Option<String>,
        status: Option<String>,
    ) -> Self {
        Self {
            id: Some(id),
            uuid,
            judul,
            rule,
            status,
            events: EntityEvents::new(),
        }
    }

    pub fn update_details(&mut self, judul: String, rule: Option<String>) -> DomainResult<()> {
        if judul.trim().is_empty() {
            return Err(BankSoalErrors::empty_title());
        }
        self.judul = judul;
        self.rule = rule;
        Ok(())
    }

    pub fn change_status(&mut self, status: String) -> DomainResult<()> {
        if self.judul.trim().is_empty() {
            return Err(BankSoalErrors::empty_title());
        }
        self.status = Some(status);
        Ok(())
    }

    pub fn events(&self) -> &EntityEvents {
        &self.events
    }
}
