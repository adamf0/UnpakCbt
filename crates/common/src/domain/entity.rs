use chrono::{DateTime, Utc};
use uuid::Uuid;

/// Base contract for domain events raised by DDD aggregates.
pub trait DomainEvent: Send + Sync + std::fmt::Debug {
    fn id(&self) -> Uuid;
    fn occurred_on_utc(&self) -> DateTime<Utc>;
    fn event_name(&self) -> &'static str;
}

/// Reusable domain event collector embedded in aggregate root entities.
#[derive(Debug, Default)]
pub struct EntityEvents {
    events: Vec<Box<dyn DomainEvent>>,
}

impl EntityEvents {
    pub fn new() -> Self {
        Self { events: Vec::new() }
    }

    pub fn raise<E: DomainEvent + 'static>(&mut self, event: E) {
        self.events.push(Box::new(event));
    }

    pub fn domain_events(&self) -> &[Box<dyn DomainEvent>] {
        &self.events
    }

    pub fn clear(&mut self) {
        self.events.clear();
    }
}
