use chrono::{DateTime, Utc};
use serde::Serialize;
use unpak_cbt_common::domain::{DomainEvent, EntityEvents};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct CbtCreatedDomainEvent {
    id: Uuid,
    occurred_on_utc: DateTime<Utc>,
    pub event_id: Uuid,
}

impl CbtCreatedDomainEvent {
    pub fn new(uuid: Uuid) -> Self {
        Self {
            id: Uuid::new_v4(),
            occurred_on_utc: Utc::now(),
            event_id: uuid,
        }
    }
}

impl DomainEvent for CbtCreatedDomainEvent {
    fn id(&self) -> Uuid {
        self.id
    }

    fn occurred_on_utc(&self) -> DateTime<Utc> {
        self.occurred_on_utc
    }

    fn event_name(&self) -> &'static str {
        "CbtCreatedDomainEvent"
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cbt {
    pub id: Option<i32>,
    pub uuid: Uuid,
    pub id_ujian: i32,
    pub id_template_soal: i32,
    pub jawaban_benar: Option<i32>,
    pub trial: i32,
    #[serde(skip)]
    events: EntityEvents,
}

impl Cbt {
    pub fn create(id_ujian: i32, id_template_soal: i32, jawaban_benar: Option<i32>) -> Self {
        let uuid = Uuid::new_v4();
        let mut events = EntityEvents::new();
        events.raise(CbtCreatedDomainEvent::new(uuid));
        Self {
            id: None,
            uuid,
            id_ujian,
            id_template_soal,
            jawaban_benar,
            trial: 0,
            events,
        }
    }

    pub fn create_trial(id_ujian: i32, id_template_soal: i32, jawaban_benar: Option<i32>) -> Self {
        let uuid = Uuid::new_v4();
        let mut events = EntityEvents::new();
        events.raise(CbtCreatedDomainEvent::new(uuid));
        Self {
            id: None,
            uuid,
            id_ujian,
            id_template_soal,
            jawaban_benar,
            trial: 1,
            events,
        }
    }

    pub fn reconstitute(
        id: i32,
        uuid: Uuid,
        id_ujian: i32,
        id_template_soal: i32,
        jawaban_benar: Option<i32>,
        trial: i32,
    ) -> Self {
        Self {
            id: Some(id),
            uuid,
            id_ujian,
            id_template_soal,
            jawaban_benar,
            trial,
            events: EntityEvents::new(),
        }
    }

    pub fn select_answer(&mut self, id_template_pilihan: i32) {
        self.jawaban_benar = Some(id_template_pilihan);
    }

    pub fn events(&self) -> &EntityEvents {
        &self.events
    }
}
