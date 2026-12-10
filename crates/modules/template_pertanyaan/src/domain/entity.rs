use crate::domain::errors::TemplatePertanyaanErrors;
use chrono::{DateTime, Utc};
use unpak_cbt_common::domain::{DomainEvent, DomainResult, EntityEvents};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct TemplatePertanyaanCreatedDomainEvent {
    id: Uuid,
    occurred_on_utc: DateTime<Utc>,
    pub event_id: Uuid,
}

impl TemplatePertanyaanCreatedDomainEvent {
    pub fn new(uuid: Uuid) -> Self {
        Self {
            id: Uuid::new_v4(),
            occurred_on_utc: Utc::now(),
            event_id: uuid,
        }
    }
}

impl DomainEvent for TemplatePertanyaanCreatedDomainEvent {
    fn id(&self) -> Uuid {
        self.id
    }

    fn occurred_on_utc(&self) -> DateTime<Utc> {
        self.occurred_on_utc
    }

    fn event_name(&self) -> &'static str {
        "TemplatePertanyaanCreatedDomainEvent"
    }
}

#[derive(Debug)]
pub struct TemplatePertanyaan {
    pub id: Option<i32>,
    pub uuid: Uuid,
    pub id_bank_soal: i32,
    pub tipe: String,
    pub pertanyaan_text: Option<String>,
    pub pertanyaan_img: Option<String>,
    pub jawaban_benar: Option<i32>,
    pub bobot: Option<i32>,
    pub state: Option<String>,
    events: EntityEvents,
}

impl TemplatePertanyaan {
    pub fn create(
        id_bank_soal: i32,
        tipe: String,
        pertanyaan_text: Option<String>,
        pertanyaan_img: Option<String>,
        jawaban_benar: Option<i32>,
        bobot: Option<i32>,
        state: Option<String>,
    ) -> DomainResult<Self> {
        if id_bank_soal <= 0 {
            return Err(TemplatePertanyaanErrors::id_bank_soal_not_found(
                id_bank_soal,
            ));
        }
        if tipe.trim().is_empty() {
            return Err(TemplatePertanyaanErrors::tipe_not_found(&tipe));
        }

        let uuid = Uuid::new_v4();
        let mut events = EntityEvents::new();
        events.raise(TemplatePertanyaanCreatedDomainEvent::new(uuid));

        Ok(Self {
            id: None,
            uuid,
            id_bank_soal,
            tipe,
            pertanyaan_text,
            pertanyaan_img,
            jawaban_benar,
            bobot,
            state,
            events,
        })
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "Reconstitutes all persisted columns of template_soal"
    )]
    pub fn reconstitute(
        id: i32,
        uuid: Uuid,
        id_bank_soal: i32,
        tipe: String,
        pertanyaan_text: Option<String>,
        pertanyaan_img: Option<String>,
        jawaban_benar: Option<i32>,
        bobot: Option<i32>,
        state: Option<String>,
    ) -> Self {
        Self {
            id: Some(id),
            uuid,
            id_bank_soal,
            tipe,
            pertanyaan_text,
            pertanyaan_img,
            jawaban_benar,
            bobot,
            state,
            events: EntityEvents::new(),
        }
    }

    /// Updates question details. Preserves existing `pertanyaan_img` when `new_img` is `None`
    /// (fixing the C# bug that wiped existing images on updates without re-upload).
    #[expect(
        clippy::too_many_arguments,
        reason = "Mirrors C# TemplatePertanyaanBuilder update fields"
    )]
    pub fn update_details(
        &mut self,
        id_bank_soal: i32,
        tipe: String,
        pertanyaan_text: Option<String>,
        new_img: Option<String>,
        jawaban_benar: Option<i32>,
        bobot: i32,
        state: Option<String>,
    ) -> DomainResult<Option<String>> {
        if id_bank_soal <= 0 {
            return Err(TemplatePertanyaanErrors::id_bank_soal_not_found(
                id_bank_soal,
            ));
        }
        if tipe.trim().is_empty() {
            return Err(TemplatePertanyaanErrors::tipe_not_found(&tipe));
        }

        let final_img = new_img.as_deref().or(self.pertanyaan_img.as_deref());
        let text_empty = pertanyaan_text
            .as_deref()
            .map(|s| s.is_empty())
            .unwrap_or(true);
        let img_empty = final_img.map(str::is_empty).unwrap_or(true);
        if text_empty && img_empty {
            return Err(TemplatePertanyaanErrors::img_text_not_empty());
        }

        if jawaban_benar.unwrap_or(0) <= 0 {
            return Err(TemplatePertanyaanErrors::jawaban_benar_not_empty());
        }
        if bobot <= 0 {
            return Err(TemplatePertanyaanErrors::bobot_not_empty());
        }

        let replaced_old_img = if let Some(img) = new_img {
            self.pertanyaan_img.replace(img)
        } else {
            None
        };

        self.id_bank_soal = id_bank_soal;
        self.tipe = tipe;
        self.pertanyaan_text = pertanyaan_text;
        self.jawaban_benar = jawaban_benar;
        self.bobot = Some(bobot);
        self.state = state;

        Ok(replaced_old_img)
    }

    /// Removes the image reference and returns the old path so the caller can delete it from disk.
    pub fn remove_image(&mut self) -> Option<String> {
        self.pertanyaan_img.take()
    }

    pub fn events(&self) -> &EntityEvents {
        &self.events
    }
}
