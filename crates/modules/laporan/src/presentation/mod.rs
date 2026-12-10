use crate::application::{
    GetAllLaporanLulusQuery, GetAllLaporanLulusQueryHandler, GetAllLaporanLulusTotalQuery,
    GetAllLaporanLulusTotalQueryHandler, LaporanLulusResponse, LaporanLulusTotalResponse,
};
use crate::domain::LaporanErrors;
use crate::infrastructure::LaporanModuleState;
use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use serde::Deserialize;
use unpak_cbt_common::application::messaging::dispatch_query;
use unpak_cbt_common::presentation::{AdminAuth, ApiError, not_contain_invalid_characters};
use utoipa::ToSchema;

fn default_report_type() -> String {
    "total".to_string()
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct GetAllLaporanLulusRequest {
    #[serde(alias = "UuidJadwalUjian", default)]
    pub uuid_jadwal_ujian: Option<String>,
    #[serde(alias = "TanggalMulai", default)]
    pub tanggal_mulai: Option<String>,
    #[serde(alias = "TanggalAkhir", default)]
    pub tanggal_akhir: Option<String>,
    #[serde(rename = "type", alias = "Type", default = "default_report_type")]
    pub report_type: String,
}

#[utoipa::path(
    post,
    path = "/Laporan/lulus",
    tag = "Laporan",
    security(("Bearer" = [])),
    request_body = GetAllLaporanLulusRequest,
    responses(
        (status = 200, description = "Total report or list report", body = LaporanLulusTotalResponse),
        (status = 200, description = "List report", body = Vec<LaporanLulusResponse>)
    )
)]
pub async fn get_laporan_lulus(
    _auth: AdminAuth,
    State(state): State<LaporanModuleState>,
    Json(req): Json<GetAllLaporanLulusRequest>,
) -> Result<Response, ApiError> {
    if let Some(ref uuid) = req.uuid_jadwal_ujian
        && !not_contain_invalid_characters(uuid)
    {
        return Err(ApiError(LaporanErrors::invalid_request(
            "request UuidJadwalUjian mengandung karakter berbahaya",
        )));
    }

    if req.report_type.is_empty() {
        return Err(ApiError(LaporanErrors::invalid_request(
            "request type wajib ada",
        )));
    }

    let kind = req.report_type.to_ascii_lowercase();
    match kind.as_str() {
        "total" => {
            let handler = GetAllLaporanLulusTotalQueryHandler::new(state.pool);
            let data = dispatch_query(
                &handler,
                GetAllLaporanLulusTotalQuery {
                    uuid_jadwal_ujian: req.uuid_jadwal_ujian,
                    tanggal_mulai: req.tanggal_mulai,
                    tanggal_akhir: req.tanggal_akhir,
                },
            )
            .await?;
            Ok(Json(data).into_response())
        }
        "list" => {
            let handler = GetAllLaporanLulusQueryHandler::new(state.pool);
            let data = dispatch_query(
                &handler,
                GetAllLaporanLulusQuery {
                    uuid_jadwal_ujian: req.uuid_jadwal_ujian,
                    tanggal_mulai: req.tanggal_mulai,
                    tanggal_akhir: req.tanggal_akhir,
                },
            )
            .await?;
            Ok(Json(data).into_response())
        }
        _ => Err(ApiError(LaporanErrors::invalid_request(
            "request type hanya menerima 'total' dan 'list'",
        ))),
    }
}

pub fn router(state: LaporanModuleState) -> Router {
    Router::new()
        .route("/Laporan/lulus", post(get_laporan_lulus))
        .with_state(state)
}
