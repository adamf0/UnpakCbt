use unpak_cbt_common::domain::Error;
use unpak_cbt_template_jawaban_public_api::template_jawaban_not_found;
use uuid::Uuid;

pub struct TemplateJawabanErrors;

impl TemplateJawabanErrors {
    pub fn invalid_page() -> Error {
        Error::problem("TemplateJawaban.InvalidPage", "Page minimum is 1")
    }

    pub fn invalid_page_size() -> Error {
        Error::problem("TemplateJawaban.InvalidPageSize", "Page size minimun is 1")
    }

    pub fn invalid_search_registry(value: &str) -> Error {
        Error::problem(
            "TemplateJawaban.InvalidSearchRegistry",
            format!("Search column {value} not registered in system"),
        )
    }

    pub fn invalid_sort_registry(value: &str) -> Error {
        Error::problem(
            "TemplateJawaban.InvalidSortRegistry",
            format!("Sort column {value} not registered in system"),
        )
    }

    pub fn invalid_args(value: &str) -> Error {
        Error::problem("TemplateJawaban.InvalidArgs", value)
    }

    pub fn empty_data() -> Error {
        Error::not_found("TemplateJawaban.EmptyData", "Data is not found")
    }

    pub fn not_found(id: Uuid) -> Error {
        template_jawaban_not_found(id)
    }

    pub fn id_template_soal_not_found(id_template_soal: i32) -> Error {
        Error::problem(
            "TemplateJawaban.IdTemplateSoalNotFound",
            format!("Question template reference {id_template_soal} not found in answers"),
        )
    }

    pub fn img_text_not_empty() -> Error {
        Error::problem(
            "TemplateJawaban.ImgTextNotEmpty",
            "Image or text answer references in the answer cannot be empty",
        )
    }
}
