use chrono::{DateTime, Utc};
use unpak_cbt_common::domain::{DomainEvent, EntityEvents};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct LogCreatedDomainEvent {
    id: Uuid,
    occurred_on_utc: DateTime<Utc>,
    pub event_id: Uuid,
}

impl LogCreatedDomainEvent {
    pub fn new(uuid: Uuid) -> Self {
        Self {
            id: Uuid::new_v4(),
            occurred_on_utc: Utc::now(),
            event_id: uuid,
        }
    }
}

impl DomainEvent for LogCreatedDomainEvent {
    fn id(&self) -> Uuid {
        self.id
    }

    fn occurred_on_utc(&self) -> DateTime<Utc> {
        self.occurred_on_utc
    }

    fn event_name(&self) -> &'static str {
        "LogCreatedDomainEvent"
    }
}

#[derive(Debug)]
pub struct LogEvent {
    pub uuid: Uuid,
    pub no_reg: String,
    pub events_json: String,
    pub created_at: DateTime<Utc>,
    events: EntityEvents,
}

impl LogEvent {
    pub fn create(no_reg: String, events_json: String) -> Self {
        let uuid = Uuid::new_v4();
        let mut events = EntityEvents::new();
        events.raise(LogCreatedDomainEvent::new(uuid));
        Self {
            uuid,
            no_reg,
            events_json,
            created_at: Utc::now(),
            events,
        }
    }

    pub fn events(&self) -> &EntityEvents {
        &self.events
    }
}
