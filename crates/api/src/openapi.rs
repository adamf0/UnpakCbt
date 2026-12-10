use unpak_cbt_account::application::queries::AccountResponse;
use unpak_cbt_account::presentation::{
    AuthenticationRequest, CreateAccountRequest, StatusAccountRequest, UpdateAccountRequest,
};
use unpak_cbt_bank_soal::application::queries::BankSoalResponse;
use unpak_cbt_bank_soal::presentation::{
    CreateBankSoalRequest, StatusBankSoalRequest, UpdateBankSoalRequest,
};
use unpak_cbt_common::application::pagination::{
    PagedList, PagingRequest, SearchColumn, SortColumn,
};
use unpak_cbt_common::domain::{Error, ErrorType};
use unpak_cbt_common::presentation::ProblemDetails;
use unpak_cbt_jadwal_ujian::application::queries::{
    JadwalUjianActiveResponse, JadwalUjianResponse,
};
use unpak_cbt_jadwal_ujian::presentation::{CreateJadwalUjianRequest, UpdateJadwalUjianRequest};
use unpak_cbt_laporan::application::{LaporanLulusResponse, LaporanLulusTotalResponse};
use unpak_cbt_laporan::presentation::GetAllLaporanLulusRequest;
use unpak_cbt_template_jawaban::application::queries::TemplateJawabanResponse;
use unpak_cbt_template_pertanyaan::application::queries::{
    TemplatePertanyaanResponse, TemplatePertanyaanResponseV2,
};
use unpak_cbt_ujian::application::queries::{CbtResponse, UjianDetailResponse, UjianResponse};
use unpak_cbt_ujian::presentation::{
    CreateUjianRequest, DoneUjianRequest, RescheduleUjianRequest, StartUjianRequest,
    UpdateCbtRequest, UpdateUjianRequest,
};
use utoipa::openapi::security::{HttpAuthScheme, HttpBuilder, SecurityScheme};
use utoipa::{Modify, OpenApi};

struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "Bearer",
            SecurityScheme::Http(
                HttpBuilder::new()
                    .scheme(HttpAuthScheme::Bearer)
                    .bearer_format("JWT")
                    .description(Some("Masukkan token JWT dengan format 'Bearer {token}'"))
                    .build(),
            ),
        );
    }
}

#[derive(OpenApi)]
#[openapi(
    info(title = "UnpakCbt API", version = "v1"),
    modifiers(&SecurityAddon),
    paths(
        unpak_cbt_account::presentation::authenticate,
        unpak_cbt_account::presentation::create_account,
        unpak_cbt_account::presentation::update_account,
        unpak_cbt_account::presentation::status_account,
        unpak_cbt_account::presentation::delete_account,
        unpak_cbt_account::presentation::get_account,
        unpak_cbt_account::presentation::get_all_accounts,
        unpak_cbt_account::presentation::get_all_accounts_paging,

        unpak_cbt_bank_soal::presentation::create_bank_soal,
        unpak_cbt_bank_soal::presentation::update_bank_soal,
        unpak_cbt_bank_soal::presentation::status_bank_soal,
        unpak_cbt_bank_soal::presentation::delete_bank_soal,
        unpak_cbt_bank_soal::presentation::get_bank_soal,
        unpak_cbt_bank_soal::presentation::get_all_bank_soal,
        unpak_cbt_bank_soal::presentation::get_all_bank_soal_paging,

        unpak_cbt_template_pertanyaan::presentation::create_template_pertanyaan,
        unpak_cbt_template_pertanyaan::presentation::update_template_pertanyaan,
        unpak_cbt_template_pertanyaan::presentation::delete_template_pertanyaan,
        unpak_cbt_template_pertanyaan::presentation::remove_image_template_pertanyaan,
        unpak_cbt_template_pertanyaan::presentation::get_template_pertanyaan,
        unpak_cbt_template_pertanyaan::presentation::get_all_template_pertanyaan,
        unpak_cbt_template_pertanyaan::presentation::get_all_template_pertanyaan_paging,
        unpak_cbt_template_pertanyaan::presentation::get_template_pertanyaan_by_bank_soal,
        unpak_cbt_template_pertanyaan::presentation::get_template_pertanyaan_by_bank_soal_v2,

        unpak_cbt_template_jawaban::presentation::create_template_jawaban,
        unpak_cbt_template_jawaban::presentation::update_template_jawaban,
        unpak_cbt_template_jawaban::presentation::delete_template_jawaban,
        unpak_cbt_template_jawaban::presentation::get_template_jawaban,
        unpak_cbt_template_jawaban::presentation::get_all_template_jawaban,
        unpak_cbt_template_jawaban::presentation::get_all_template_jawaban_paging,
        unpak_cbt_template_jawaban::presentation::get_template_jawaban_by_bank_soal,
        unpak_cbt_template_jawaban::presentation::get_template_jawaban_by_bank_soal_v2,

        unpak_cbt_jadwal_ujian::presentation::create_jadwal_ujian,
        unpak_cbt_jadwal_ujian::presentation::update_jadwal_ujian,
        unpak_cbt_jadwal_ujian::presentation::delete_jadwal_ujian,
        unpak_cbt_jadwal_ujian::presentation::get_jadwal_ujian,
        unpak_cbt_jadwal_ujian::presentation::get_all_jadwal_ujian,
        unpak_cbt_jadwal_ujian::presentation::get_active_jadwal_ujian,
        unpak_cbt_jadwal_ujian::presentation::get_all_jadwal_ujian_paging,

        unpak_cbt_ujian::presentation::create_ujian,
        unpak_cbt_ujian::presentation::update_ujian,
        unpak_cbt_ujian::presentation::reschedule_ujian,
        unpak_cbt_ujian::presentation::delete_ujian,
        unpak_cbt_ujian::presentation::cancel_ujian,
        unpak_cbt_ujian::presentation::start_ujian,
        unpak_cbt_ujian::presentation::done_ujian,
        unpak_cbt_ujian::presentation::get_ujian,
        unpak_cbt_ujian::presentation::get_all_ujian,
        unpak_cbt_ujian::presentation::get_all_ujian_by_jadwal,
        unpak_cbt_ujian::presentation::update_ujian_cbt,
        unpak_cbt_ujian::presentation::get_all_cbt_by_ujian,

        unpak_cbt_laporan::presentation::get_laporan_lulus,
    ),
    components(schemas(
        Error,
        ErrorType,
        ProblemDetails,
        SearchColumn,
        SortColumn,
        PagingRequest,
        PagedList<AccountResponse>,
        PagedList<BankSoalResponse>,
        PagedList<TemplatePertanyaanResponse>,
        PagedList<TemplateJawabanResponse>,
        PagedList<JadwalUjianResponse>,
        AuthenticationRequest,
        CreateAccountRequest,
        UpdateAccountRequest,
        StatusAccountRequest,
        AccountResponse,
        CreateBankSoalRequest,
        UpdateBankSoalRequest,
        StatusBankSoalRequest,
        BankSoalResponse,
        TemplatePertanyaanResponse,
        TemplatePertanyaanResponseV2,
        TemplateJawabanResponse,
        CreateJadwalUjianRequest,
        UpdateJadwalUjianRequest,
        JadwalUjianResponse,
        JadwalUjianActiveResponse,
        CreateUjianRequest,
        UpdateUjianRequest,
        RescheduleUjianRequest,
        StartUjianRequest,
        DoneUjianRequest,
        UpdateCbtRequest,
        UjianResponse,
        UjianDetailResponse,
        CbtResponse,
        GetAllLaporanLulusRequest,
        LaporanLulusResponse,
        LaporanLulusTotalResponse,
    ))
)]
pub struct ApiDoc;

/// Builds OpenAPI spec; mirrors `SwaggerAddApiPrefixDocumentFilter` by prepending `/api`
/// to every path when `Mode == "prod"`.
pub fn build_openapi(is_prod: bool) -> utoipa::openapi::OpenApi {
    let mut doc = ApiDoc::openapi();
    if is_prod {
        let prefixed = doc
            .paths
            .paths
            .into_iter()
            .map(|(path, item)| (format!("/api{path}"), item))
            .collect();
        doc.paths.paths = prefixed;
    }
    doc
}
