use unpak_cbt_common::domain::Error;

pub struct LaporanErrors;

impl LaporanErrors {
    pub fn empty_data() -> Error {
        Error::not_found("Laporan.EmptyData", "Data is not found")
    }

    pub fn invalid_request(msg: impl Into<String>) -> Error {
        Error::problem("Request.Invalid", msg)
    }
}
