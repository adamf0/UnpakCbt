use unpak_cbt_common::domain::Error;
use unpak_cbt_template_pertanyaan_public_api::template_pertanyaan_not_found;
use uuid::Uuid;

pub struct TemplatePertanyaanErrors;

impl TemplatePertanyaanErrors {
    pub fn invalid_page() -> Error {
        Error::problem("TemplatePertanyaan.InvalidPage", "Page minimum is 1")
    }

    pub fn invalid_page_size() -> Error {
        Error::problem(
            "TemplatePertanyaan.InvalidPageSize",
            "Page size minimun is 1",
        )
    }

    pub fn invalid_search_registry(value: &str) -> Error {
        Error::problem(
            "TemplatePertanyaan.InvalidSearchRegistry",
            format!("Search column {value} not registered in system"),
        )
    }

    pub fn invalid_sort_registry(value: &str) -> Error {
        Error::problem(
            "TemplatePertanyaan.InvalidSortRegistry",
            format!("Sort column {value} not registered in system"),
        )
    }

    pub fn invalid_args(value: &str) -> Error {
        Error::problem("TemplatePertanyaan.InvalidArgs", value)
    }

    pub fn empty_data() -> Error {
        Error::not_found("TemplatePertanyaan.EmptyData", "Data is not found")
    }

    pub fn not_found(id: Uuid) -> Error {
        template_pertanyaan_not_found(id)
    }

    pub fn id_bank_soal_not_found(id_bank_soal: i32) -> Error {
        Error::problem(
            "TemplatePertanyaan.IdBankSoalNotFound",
            format!("Questions with reference IdBankSoal {id_bank_soal} (int) not found"),
        )
    }

    pub fn tipe_not_found(tipe: &str) -> Error {
        Error::problem(
            "TemplatePertanyaan.TipeNotFound",
            format!("Questions with reference Tipe {tipe} not found"),
        )
    }

    pub fn img_text_not_empty() -> Error {
        Error::problem(
            "TemplatePertanyaan.ImgTextNotEmpty",
            "Image or text question references in the question cannot be empty",
        )
    }

    pub fn jawaban_benar_not_empty() -> Error {
        Error::problem(
            "TemplatePertanyaan.JawabanBenarNotEmpty",
            "Correct answer question references in the question not found",
        )
    }

    pub fn bobot_not_empty() -> Error {
        Error::problem(
            "TemplatePertanyaan.BobotNotEmpty",
            "Weight question references in the question not found",
        )
    }
}
