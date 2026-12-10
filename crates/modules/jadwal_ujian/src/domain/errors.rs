use unpak_cbt_common::domain::Error;
use unpak_cbt_jadwal_ujian_public_api::{jadwal_ujian_id_not_found, jadwal_ujian_not_found};
use uuid::Uuid;

pub struct JadwalUjianErrors;

impl JadwalUjianErrors {
    pub fn invalid_page() -> Error {
        Error::problem("JadwalUjian.InvalidPage", "Page minimum is 1")
    }

    pub fn invalid_page_size() -> Error {
        Error::problem("JadwalUjian.InvalidPageSize", "Page size minimun is 1")
    }

    pub fn invalid_search_registry(value: &str) -> Error {
        Error::problem(
            "JadwalUjian.InvalidSearchRegistry",
            format!("Search column {value} not registered in system"),
        )
    }

    pub fn invalid_sort_registry(value: &str) -> Error {
        Error::problem(
            "JadwalUjian.InvalidSortRegistry",
            format!("Sort column {value} not registered in system"),
        )
    }

    pub fn invalid_args(value: &str) -> Error {
        Error::problem("JadwalUjian.InvalidArgs", value)
    }

    pub fn empty_data() -> Error {
        Error::not_found("JadwalUjianErrors.EmptyData", "Data is not found")
    }

    pub fn not_found(id: Uuid) -> Error {
        jadwal_ujian_not_found(id)
    }

    pub fn id_not_found(id: i32) -> Error {
        jadwal_ujian_id_not_found(id)
    }

    pub fn not_found_active() -> Error {
        Error::problem(
            "JadwalUjianErrors.NotFoundActive",
            "No active exam schedule found",
        )
    }

    pub fn id_bank_soal_not_found(id_bank_soal: i32) -> Error {
        Error::problem(
            "JadwalUjianErrors.IdBankSoalNotFound",
            format!("Exam schedule with refference BankSoal {id_bank_soal} not found"),
        )
    }

    pub fn kuota_invalid() -> Error {
        Error::problem(
            "JadwalUjianErrors.KuotaInvalid",
            "Quota value on Exam schedule is invalid",
        )
    }

    pub fn invalid_schedule_format(kind: &str) -> Error {
        Error::problem(
            "JadwalUjianErrors.InvalidScheduleFormat",
            format!("error occurred parsing {kind} exam schedule time"),
        )
    }
}
