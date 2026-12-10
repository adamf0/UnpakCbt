use crate::domain::errors::TemplateJawabanErrors;
use chrono::{DateTime, Utc};
use unpak_cbt_common::domain::{DomainEvent, DomainResult, EntityEvents};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct TemplateJawabanCreatedDomainEvent {
    id: Uuid,
    occurred_on_utc: DateTime<Utc>,
    pub event_id: Uuid,
}

impl TemplateJawabanCreatedDomainEvent {
    pub fn new(uuid: Uuid) -> Self {
        Self {
            id: Uuid::new_v4(),
            occurred_on_utc: Utc::now(),
            event_id: uuid,
        }
    }
}

impl DomainEvent for TemplateJawabanCreatedDomainEvent {
    fn id(&self) -> Uuid {
        self.id
    }

    fn occurred_on_utc(&self) -> DateTime<Utc> {
        self.occurred_on_utc
    }

    fn event_name(&self) -> &'static str {
        "TemplateJawabanCreatedDomainEvent"
    }
}

#[derive(Debug)]
pub struct TemplateJawaban {
    pub id: Option<i32>,
    pub uuid: Uuid,
    pub id_template_soal: i32,
    pub jawaban_text: Option<String>,
    pub jawaban_img: Option<String>,
    events: EntityEvents,
}

impl TemplateJawaban {
    pub fn create(
        id_template_soal: i32,
        jawaban_text: Option<String>,
        jawaban_img: Option<String>,
    ) -> DomainResult<Self> {
        if id_template_soal <= 0 {
            return Err(TemplateJawabanErrors::id_template_soal_not_found(
                id_template_soal,
            ));
        }

        let text_empty = jawaban_text.as_deref().map(str::is_empty).unwrap_or(true);
        let img_empty = jawaban_img.as_deref().map(str::is_empty).unwrap_or(true);
        if text_empty && img_empty {
            return Err(TemplateJawabanErrors::img_text_not_empty());
        }

        let uuid = Uuid::new_v4();
        let mut events = EntityEvents::new();
        events.raise(TemplateJawabanCreatedDomainEvent::new(uuid));

        Ok(Self {
            id: None,
            uuid,
            id_template_soal,
            jawaban_text,
            jawaban_img,
            events,
        })
    }

    pub fn reconstitute(
        id: i32,
        uuid: Uuid,
        id_template_soal: i32,
        jawaban_text: Option<String>,
        jawaban_img: Option<String>,
    ) -> Self {
        Self {
            id: Some(id),
            uuid,
            id_template_soal,
            jawaban_text,
            jawaban_img,
            events: EntityEvents::new(),
        }
    }

    /// Updates answer option details, preserving existing `jawaban_img` if `new_img` is `None`.
    /// Returns the old image path when a new image replaces it.
    pub fn update_details(
        &mut self,
        id_template_soal: i32,
        jawaban_text: Option<String>,
        new_img: Option<String>,
    ) -> DomainResult<Option<String>> {
        if id_template_soal <= 0 {
            return Err(TemplateJawabanErrors::id_template_soal_not_found(
                id_template_soal,
            ));
        }

        let effective_img = new_img.as_deref().or(self.jawaban_img.as_deref());
        let text_empty = jawaban_text
            .as_deref()
            .map(|s| s.trim().is_empty())
            .unwrap_or(true);
        let img_empty = effective_img.map(|s| s.trim().is_empty()).unwrap_or(true);
        if text_empty && img_empty {
            return Err(TemplateJawabanErrors::img_text_not_empty());
        }

        let replaced_old_img = if let Some(img) = new_img {
            self.jawaban_img.replace(img)
        } else {
            None
        };

        self.id_template_soal = id_template_soal;
        self.jawaban_text = jawaban_text;
        Ok(replaced_old_img)
    }

    pub fn events(&self) -> &EntityEvents {
        &self.events
    }
}
