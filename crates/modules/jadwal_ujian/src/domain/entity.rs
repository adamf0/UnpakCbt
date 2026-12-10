use crate::domain::errors::JadwalUjianErrors;
use chrono::{DateTime, Utc};
use unpak_cbt_common::domain::{DomainEvent, DomainResult, EntityEvents};
use unpak_cbt_common::infrastructure::parse_schedule_datetime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct JadwalUjianCreatedDomainEvent {
    id: Uuid,
    occurred_on_utc: DateTime<Utc>,
    pub event_id: Uuid,
}

impl JadwalUjianCreatedDomainEvent {
    pub fn new(uuid: Uuid) -> Self {
        Self {
            id: Uuid::new_v4(),
            occurred_on_utc: Utc::now(),
            event_id: uuid,
        }
    }
}

impl DomainEvent for JadwalUjianCreatedDomainEvent {
    fn id(&self) -> Uuid {
        self.id
    }

    fn occurred_on_utc(&self) -> DateTime<Utc> {
        self.occurred_on_utc
    }

    fn event_name(&self) -> &'static str {
        "JadwalUjianCreatedDomainEvent"
    }
}

#[derive(Debug)]
pub struct JadwalUjian {
    pub id: Option<i32>,
    pub uuid: Uuid,
    pub deskripsi: Option<String>,
    pub kuota: i32,
    pub tanggal: String,
    pub jam_mulai: String,
    pub jam_akhir: String,
    pub id_bank_soal: i32,
    events: EntityEvents,
}

impl JadwalUjian {
    pub fn create(
        deskripsi: Option<String>,
        kuota: i32,
        tanggal: String,
        jam_mulai: String,
        jam_akhir: String,
        id_bank_soal: i32,
    ) -> DomainResult<Self> {
        if parse_schedule_datetime(&tanggal, &jam_mulai).is_none() {
            return Err(JadwalUjianErrors::invalid_schedule_format("start"));
        }
        if parse_schedule_datetime(&tanggal, &jam_akhir).is_none() {
            return Err(JadwalUjianErrors::invalid_schedule_format("end"));
        }
        if id_bank_soal <= 0 {
            return Err(JadwalUjianErrors::id_bank_soal_not_found(id_bank_soal));
        }
        if kuota < -1 {
            return Err(JadwalUjianErrors::kuota_invalid());
        }

        let uuid = Uuid::new_v4();
        let mut events = EntityEvents::new();
        events.raise(JadwalUjianCreatedDomainEvent::new(uuid));

        Ok(Self {
            id: None,
            uuid,
            deskripsi,
            kuota,
            tanggal,
            jam_mulai,
            jam_akhir,
            id_bank_soal,
            events,
        })
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "Reconstitutes all persisted columns of jadwal_ujian"
    )]
    pub fn reconstitute(
        id: i32,
        uuid: Uuid,
        deskripsi: Option<String>,
        kuota: i32,
        tanggal: String,
        jam_mulai: String,
        jam_akhir: String,
        id_bank_soal: i32,
    ) -> Self {
        Self {
            id: Some(id),
            uuid,
            deskripsi,
            kuota,
            tanggal,
            jam_mulai,
            jam_akhir,
            id_bank_soal,
            events: EntityEvents::new(),
        }
    }

    /// Updates schedule details and returns `true` if date or time changed (checked BEFORE mutation,
    /// fixing the C# dead-code bug where `isTimeChanged` ran after mutating in place).
    pub fn update_details(
        &mut self,
        deskripsi: Option<String>,
        kuota: i32,
        tanggal: String,
        jam_mulai: String,
        jam_akhir: String,
    ) -> DomainResult<bool> {
        if parse_schedule_datetime(&tanggal, &jam_mulai).is_none() {
            return Err(JadwalUjianErrors::invalid_schedule_format("start"));
        }
        if parse_schedule_datetime(&tanggal, &jam_akhir).is_none() {
            return Err(JadwalUjianErrors::invalid_schedule_format("end"));
        }
        if self.id_bank_soal <= 0 {
            return Err(JadwalUjianErrors::id_bank_soal_not_found(self.id_bank_soal));
        }
        if kuota < -1 {
            return Err(JadwalUjianErrors::kuota_invalid());
        }

        let time_changed =
            self.tanggal != tanggal || self.jam_mulai != jam_mulai || self.jam_akhir != jam_akhir;

        self.deskripsi = deskripsi;
        self.kuota = kuota;
        self.tanggal = tanggal;
        self.jam_mulai = jam_mulai;
        self.jam_akhir = jam_akhir;

        Ok(time_changed)
    }

    pub fn events(&self) -> &EntityEvents {
        &self.events
    }
}
