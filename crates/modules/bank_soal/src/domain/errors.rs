use unpak_cbt_bank_soal_public_api::bank_soal_not_found;
use unpak_cbt_common::domain::Error;
use uuid::Uuid;

pub struct BankSoalErrors;

impl BankSoalErrors {
    pub fn invalid_page() -> Error {
        Error::problem("BankSoal.InvalidPage", "Page minimum is 1")
    }

    pub fn invalid_page_size() -> Error {
        Error::problem("BankSoal.InvalidPageSize", "Page size minimun is 1")
    }

    pub fn invalid_search_registry(value: &str) -> Error {
        Error::problem(
            "BankSoal.InvalidSearchRegistry",
            format!("Search column {value} not registered in system"),
        )
    }

    pub fn invalid_sort_registry(value: &str) -> Error {
        Error::problem(
            "BankSoal.InvalidSortRegistry",
            format!("Sort column {value} not registered in system"),
        )
    }

    pub fn invalid_args(value: &str) -> Error {
        Error::problem("BankSoal.InvalidArgs", value)
    }

    pub fn empty_data() -> Error {
        Error::not_found("BankSoal.EmptyData", "Data is not found")
    }

    pub fn not_found(id: Uuid) -> Error {
        bank_soal_not_found(id)
    }

    pub fn command_abort(id: Uuid, event: &str) -> Error {
        Error::problem(
            "BankSoal.CommandAbort",
            format!("Question bank with identifier {id} has aborted event {event}"),
        )
    }

    pub fn empty_title() -> Error {
        Error::problem(
            "BankSoal.EmptyTitle",
            "Field title in question bank can't be empty",
        )
    }
}
