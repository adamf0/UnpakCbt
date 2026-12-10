use crate::domain::errors::UjianErrors;
use chrono::{DateTime, Utc};
use serde::Serialize;
use unpak_cbt_common::domain::{DomainEvent, DomainResult, EntityEvents};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct UjianCreatedDomainEvent {
    id: Uuid,
    occurred_on_utc: DateTime<Utc>,
    pub event_id: Uuid,
}

impl UjianCreatedDomainEvent {
    pub fn new(uuid: Uuid) -> Self {
        Self {
            id: Uuid::new_v4(),
            occurred_on_utc: Utc::now(),
            event_id: uuid,
        }
    }
}

impl DomainEvent for UjianCreatedDomainEvent {
    fn id(&self) -> Uuid {
        self.id
    }

    fn occurred_on_utc(&self) -> DateTime<Utc> {
        self.occurred_on_utc
    }

    fn event_name(&self) -> &'static str {
        "UjianCreatedDomainEvent"
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ujian {
    pub id: Option<i32>,
    pub uuid: Uuid,
    pub no_reg: String,
    pub id_jadwal_ujian: i32,
    pub status: String,
    pub coba_ujian: i32,
    #[serde(skip)]
    events: EntityEvents,
}

impl Ujian {
    pub fn create(no_reg: String, id_jadwal_ujian: i32, status: String) -> DomainResult<Self> {
        if no_reg.trim().is_empty() {
            return Err(UjianErrors::no_reg_not_empty());
        }
        if id_jadwal_ujian <= 0 {
            return Err(UjianErrors::id_jadwal_ujian_not_found(id_jadwal_ujian));
        }
        let uuid = Uuid::new_v4();
        let mut events = EntityEvents::new();
        events.raise(UjianCreatedDomainEvent::new(uuid));

        Ok(Self {
            id: None,
            uuid,
            no_reg,
            id_jadwal_ujian,
            status,
            coba_ujian: 0,
            events,
        })
    }

    pub fn reconstitute(
        id: i32,
        uuid: Uuid,
        no_reg: String,
        id_jadwal_ujian: i32,
        status: String,
        coba_ujian: i32,
    ) -> Self {
        Self {
            id: Some(id),
            uuid,
            no_reg,
            id_jadwal_ujian,
            status,
            coba_ujian,
            events: EntityEvents::new(),
        }
    }

    pub fn update_registration(
        &mut self,
        no_reg: String,
        id_jadwal_ujian: i32,
        status: String,
    ) -> DomainResult<()> {
        if no_reg.trim().is_empty() {
            return Err(UjianErrors::no_reg_not_empty());
        }
        if id_jadwal_ujian <= 0 {
            return Err(UjianErrors::id_jadwal_ujian_not_found(id_jadwal_ujian));
        }
        self.no_reg = no_reg;
        self.id_jadwal_ujian = id_jadwal_ujian;
        self.status = status;
        Ok(())
    }

    pub fn change_status(&mut self, status: &str) {
        self.status = status.to_string();
    }

    pub fn mark_trial_done(&mut self) {
        self.coba_ujian = 1;
    }

    pub fn events(&self) -> &EntityEvents {
        &self.events
    }
}
