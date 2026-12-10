use crate::application::commands::{
    CreateJadwalUjianCommand, CreateJadwalUjianCommandHandler, DeleteJadwalUjianCommand,
    DeleteJadwalUjianCommandHandler, UpdateJadwalUjianCommand, UpdateJadwalUjianCommandHandler,
};
use crate::application::queries::{
    GetActiveJadwalUjianQuery, GetActiveJadwalUjianQueryHandler, GetAllJadwalUjianQuery,
    GetAllJadwalUjianQueryHandler, GetAllJadwalUjianWithPagingQuery,
    GetAllJadwalUjianWithPagingQueryHandler, GetJadwalUjianQuery, GetJadwalUjianQueryHandler,
    JadwalUjianActiveResponse, JadwalUjianResponse,
};
use crate::infrastructure::JadwalUjianModuleState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::Value;
use unpak_cbt_common::application::messaging::{dispatch_command, dispatch_query};
use unpak_cbt_common::application::pagination::{PagedList, PagingRequest};
use unpak_cbt_common::presentation::{AdminAuth, ApiError, parse_guid_param, sanitize};
use utoipa::ToSchema;
use uuid::Uuid;

fn parse_kuota_value(val: &Value) -> i32 {
    match val {
        Value::Number(n) => n.as_i64().and_then(|v| i32::try_from(v).ok()).unwrap_or(0),
        Value::String(s) => s.trim().parse::<i32>().unwrap_or(0),
        _ => 0,
    }
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateJadwalUjianRequest {
    #[serde(alias = "Deskripsi", default)]
    pub deskripsi: Option<String>,
    /// Accepts `"kouta"` (C# wire typo) or `"kuota"`, as string or integer.
    #[serde(alias = "Kouta", alias = "kuota", alias = "Kuota")]
    pub kouta: Value,
    #[serde(alias = "Tanggal")]
    pub tanggal: String,
    #[serde(alias = "JamMulai")]
    pub jam_mulai: String,
    #[serde(alias = "JamAkhir")]
    pub jam_akhir: String,
    #[serde(alias = "IdBankSoal")]
    pub id_bank_soal: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateJadwalUjianRequest {
    #[serde(alias = "Id")]
    pub id: String,
    #[serde(alias = "Deskripsi", default)]
    pub deskripsi: Option<String>,
    #[serde(alias = "Kouta", alias = "kuota", alias = "Kuota")]
    pub kouta: Value,
    #[serde(alias = "Tanggal")]
    pub tanggal: String,
    #[serde(alias = "JamMulai")]
    pub jam_mulai: String,
    #[serde(alias = "JamAkhir")]
    pub jam_akhir: String,
}

#[utoipa::path(
    post,
    path = "/JadwalUjian",
    tag = "JadwalUjian",
    security(("Bearer" = [])),
    request_body = CreateJadwalUjianRequest,
    responses((status = 200, description = "Created JadwalUjian UUID", body = Uuid))
)]
pub async fn create_jadwal_ujian(
    _auth: AdminAuth,
    State(state): State<JadwalUjianModuleState>,
    Json(req): Json<CreateJadwalUjianRequest>,
) -> Result<Json<Uuid>, ApiError> {
    let id_bank_soal = parse_guid_param(&req.id_bank_soal, "IdBankSoal")?;
    let kuota = parse_kuota_value(&req.kouta);
    let handler = CreateJadwalUjianCommandHandler::new(
        state.repository.clone(),
        state.bank_soal_api.clone(),
        state.counter_store.clone(),
        state.timezone,
    );
    let uuid = dispatch_command(
        &handler,
        CreateJadwalUjianCommand {
            deskripsi: Some(sanitize(req.deskripsi.as_deref().unwrap_or(""))),
            kuota,
            tanggal: sanitize(&req.tanggal),
            jam_mulai: sanitize(&req.jam_mulai),
            jam_akhir: sanitize(&req.jam_akhir),
            id_bank_soal,
        },
    )
    .await?;
    Ok(Json(uuid))
}

#[utoipa::path(
    put,
    path = "/JadwalUjian",
    tag = "JadwalUjian",
    security(("Bearer" = [])),
    request_body = UpdateJadwalUjianRequest,
    responses((status = 200, description = "Updated"))
)]
pub async fn update_jadwal_ujian(
    _auth: AdminAuth,
    State(state): State<JadwalUjianModuleState>,
    Json(req): Json<UpdateJadwalUjianRequest>,
) -> Result<StatusCode, ApiError> {
    let uuid = parse_guid_param(&req.id, "Id")?;
    let kuota = parse_kuota_value(&req.kouta);
    let handler = UpdateJadwalUjianCommandHandler::new(
        state.repository.clone(),
        state.counter_store.clone(),
        state.timezone,
    );
    dispatch_command(
        &handler,
        UpdateJadwalUjianCommand {
            uuid,
            deskripsi: Some(sanitize(req.deskripsi.as_deref().unwrap_or(""))),
            kuota,
            tanggal: sanitize(&req.tanggal),
            jam_mulai: sanitize(&req.jam_mulai),
            jam_akhir: sanitize(&req.jam_akhir),
        },
    )
    .await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    delete,
    path = "/JadwalUjian/{id}",
    tag = "JadwalUjian",
    security(("Bearer" = [])),
    params(("id" = String, Path, description = "JadwalUjian UUID")),
    responses((status = 200, description = "Deleted"))
)]
pub async fn delete_jadwal_ujian(
    _auth: AdminAuth,
    State(state): State<JadwalUjianModuleState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let uuid = parse_guid_param(&id, "Id")?;
    let handler =
        DeleteJadwalUjianCommandHandler::new(state.repository.clone(), state.counter_store.clone());
    dispatch_command(&handler, DeleteJadwalUjianCommand { uuid }).await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    get,
    path = "/JadwalUjian/{id}",
    tag = "JadwalUjian",
    params(("id" = String, Path, description = "JadwalUjian UUID")),
    responses((status = 200, description = "Schedule detail", body = JadwalUjianResponse))
)]
pub async fn get_jadwal_ujian(
    State(state): State<JadwalUjianModuleState>,
    Path(id): Path<String>,
) -> Result<Json<JadwalUjianResponse>, ApiError> {
    let uuid = parse_guid_param(&id, "Id")?;
    let handler =
        GetJadwalUjianQueryHandler::new(state.pool, state.enable_trial, state.id_bank_soal_trial);
    let data = dispatch_query(&handler, GetJadwalUjianQuery { uuid }).await?;
    Ok(Json(data))
}

#[utoipa::path(
    get,
    path = "/JadwalUjian",
    tag = "JadwalUjian",
    security(("Bearer" = [])),
    responses((status = 200, description = "All schedules", body = Vec<JadwalUjianResponse>))
)]
pub async fn get_all_jadwal_ujian(
    _auth: AdminAuth,
    State(state): State<JadwalUjianModuleState>,
) -> Result<Json<Vec<JadwalUjianResponse>>, ApiError> {
    let handler = GetAllJadwalUjianQueryHandler::new(state.pool);
    let data = dispatch_query(&handler, GetAllJadwalUjianQuery).await?;
    Ok(Json(data))
}

#[utoipa::path(
    get,
    path = "/JadwalUjian/active",
    tag = "JadwalUjian",
    security(("Bearer" = [])),
    responses((status = 200, description = "Today's schedules", body = Vec<JadwalUjianActiveResponse>))
)]
pub async fn get_active_jadwal_ujian(
    _auth: AdminAuth,
    State(state): State<JadwalUjianModuleState>,
) -> Result<Json<Vec<JadwalUjianActiveResponse>>, ApiError> {
    let handler = GetActiveJadwalUjianQueryHandler::new(state.pool, state.timezone);
    let data = dispatch_query(&handler, GetActiveJadwalUjianQuery).await?;
    Ok(Json(data))
}

#[utoipa::path(
    post,
    path = "/JadwalUjians",
    tag = "JadwalUjian",
    security(("Bearer" = [])),
    request_body = PagingRequest,
    responses((status = 200, description = "Paged schedules", body = PagedList<JadwalUjianResponse>))
)]
pub async fn get_all_jadwal_ujian_paging(
    _auth: AdminAuth,
    State(state): State<JadwalUjianModuleState>,
    Json(mut req): Json<PagingRequest>,
) -> Result<Json<PagedList<JadwalUjianResponse>>, ApiError> {
    req.search_term = req.search_term.map(|t| sanitize(&t));
    let handler = GetAllJadwalUjianWithPagingQueryHandler::new(state.pool);
    let data = dispatch_query(&handler, GetAllJadwalUjianWithPagingQuery { request: req }).await?;
    Ok(Json(data))
}

pub fn router(state: JadwalUjianModuleState) -> Router {
    Router::new()
        .route(
            "/JadwalUjian",
            post(create_jadwal_ujian)
                .put(update_jadwal_ujian)
                .get(get_all_jadwal_ujian),
        )
        .route("/JadwalUjian/active", get(get_active_jadwal_ujian))
        .route(
            "/JadwalUjian/{id}",
            get(get_jadwal_ujian).delete(delete_jadwal_ujian),
        )
        .route("/JadwalUjians", post(get_all_jadwal_ujian_paging))
        .with_state(state)
}
