pub mod background_job;

pub use background_job::spawn_update_status_ujian_worker;

use crate::application::commands::{
    CancelUjianCommand, CancelUjianCommandHandler, CreateUjianCommand, CreateUjianCommandHandler,
    DeleteUjianCommand, DeleteUjianCommandHandler, DoneUjianCommand, DoneUjianCommandHandler,
    RescheduleUjianCommand, RescheduleUjianCommandHandler, StartUjianCommand,
    StartUjianCommandHandler, UpdateCbtCommand, UpdateCbtCommandHandler, UpdateUjianCommand,
    UpdateUjianCommandHandler,
};
use crate::application::queries::{
    CbtResponse, GetAllCbtByUjianQuery, GetAllCbtByUjianQueryHandler,
    GetAllUjianByJadwalUjianQuery, GetAllUjianByJadwalUjianQueryHandler, GetAllUjianQuery,
    GetAllUjianQueryHandler, GetUjianQuery, GetUjianQueryHandler, UjianDetailResponse,
    UjianResponse,
};
use crate::infrastructure::UjianModuleState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use unpak_cbt_common::application::messaging::{dispatch_command, dispatch_query};
use unpak_cbt_common::domain::Error;
use unpak_cbt_common::presentation::signalr::{negotiate_handler, ws_handler};
use unpak_cbt_common::presentation::{AdminAuth, ApiError, parse_guid_param, sanitize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateUjianRequest {
    #[serde(alias = "NoReg")]
    pub no_reg: String,
    #[serde(alias = "IdJadwalUjian")]
    pub id_jadwal_ujian: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateUjianRequest {
    #[serde(alias = "Id")]
    pub id: String,
    #[serde(alias = "NoReg")]
    pub no_reg: String,
    #[serde(alias = "IdJadwalUjian")]
    pub id_jadwal_ujian: String,
    #[serde(alias = "Status")]
    pub status: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct RescheduleUjianRequest {
    #[serde(alias = "NoReg")]
    pub no_reg: String,
    #[serde(alias = "PrevIdJadwalUjian")]
    pub prev_id_jadwal_ujian: String,
    #[serde(alias = "NewIdJadwalUjian")]
    pub new_id_jadwal_ujian: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StartUjianRequest {
    #[serde(alias = "Id")]
    pub id: String,
    #[serde(alias = "NoReg")]
    pub no_reg: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DoneUjianRequest {
    #[serde(alias = "Id")]
    pub id: String,
    #[serde(alias = "NoReg")]
    pub no_reg: String,
    #[serde(alias = "Mode", default)]
    pub mode: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateCbtRequest {
    #[serde(alias = "UuidUjian")]
    pub uuid_ujian: String,
    #[serde(alias = "NoReg")]
    pub no_reg: String,
    #[serde(alias = "UuidTemplateSoal")]
    pub uuid_template_soal: String,
    #[serde(alias = "UuidJawabanBenar")]
    pub uuid_jawaban_benar: String,
    #[serde(alias = "Mode", default)]
    pub mode: Option<String>,
}

#[utoipa::path(
    post,
    path = "/Ujian",
    tag = "Ujian",
    request_body = CreateUjianRequest,
    responses((status = 200, description = "Created Ujian UUID", body = Uuid))
)]
pub async fn create_ujian(
    State(state): State<UjianModuleState>,
    Json(req): Json<CreateUjianRequest>,
) -> Result<Json<Uuid>, ApiError> {
    if !state.enable_ujian_mutation {
        return Err(ApiError(Error::problem(
            "Request.Invalid",
            "Fitur diblock /Ujian/Create",
        )));
    }
    let id_jadwal_ujian = parse_guid_param(&req.id_jadwal_ujian, "IdJadwalUjian")?;
    let handler = CreateUjianCommandHandler::new(
        state.pool.clone(),
        state.ujian_repo.clone(),
        state.cbt_repo.clone(),
        state.jadwal_ujian_api.clone(),
        state.template_pertanyaan_api.clone(),
        state.counter_store.clone(),
        state.signalr_hub.clone(),
        state.enable_trial,
        state.id_bank_soal_trial,
        state.timezone,
    );
    let uuid = dispatch_command(
        &handler,
        CreateUjianCommand {
            no_reg: sanitize(&req.no_reg),
            id_jadwal_ujian,
        },
    )
    .await?;
    Ok(Json(uuid))
}

#[utoipa::path(
    put,
    path = "/Ujian",
    tag = "Ujian",
    request_body = UpdateUjianRequest,
    responses((status = 200, description = "Updated"))
)]
pub async fn update_ujian(
    State(state): State<UjianModuleState>,
    Json(req): Json<UpdateUjianRequest>,
) -> Result<StatusCode, ApiError> {
    let uuid = parse_guid_param(&req.id, "Id")?;
    let id_jadwal_ujian = parse_guid_param(&req.id_jadwal_ujian, "IdJadwalUjian")?;
    let handler = UpdateUjianCommandHandler::new(
        state.pool.clone(),
        state.ujian_repo.clone(),
        state.cbt_repo.clone(),
        state.jadwal_ujian_api.clone(),
        state.template_pertanyaan_api.clone(),
        state.timezone,
    );
    dispatch_command(
        &handler,
        UpdateUjianCommand {
            uuid,
            no_reg: sanitize(&req.no_reg),
            id_jadwal_ujian,
            status: sanitize(&req.status),
        },
    )
    .await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    post,
    path = "/Ujian/Reschedule",
    tag = "Ujian",
    request_body = RescheduleUjianRequest,
    responses((status = 200, description = "Rescheduled"))
)]
pub async fn reschedule_ujian(
    State(state): State<UjianModuleState>,
    Json(req): Json<RescheduleUjianRequest>,
) -> Result<StatusCode, ApiError> {
    let prev_id_jadwal_ujian = parse_guid_param(&req.prev_id_jadwal_ujian, "PrevIdJadwalUjian")?;
    let new_id_jadwal_ujian = parse_guid_param(&req.new_id_jadwal_ujian, "NewIdJadwalUjian")?;
    let handler = RescheduleUjianCommandHandler::new(
        state.pool.clone(),
        state.ujian_repo.clone(),
        state.cbt_repo.clone(),
        state.jadwal_ujian_api.clone(),
        state.template_pertanyaan_api.clone(),
        state.counter_store.clone(),
        state.signalr_hub.clone(),
        state.enable_trial,
        state.id_bank_soal_trial,
        state.timezone,
    );
    dispatch_command(
        &handler,
        RescheduleUjianCommand {
            no_reg: sanitize(&req.no_reg),
            prev_id_jadwal_ujian,
            new_id_jadwal_ujian,
        },
    )
    .await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    delete,
    path = "/Ujian/{id}/{noReg}",
    tag = "Ujian",
    params(
        ("id" = String, Path, description = "Ujian UUID"),
        ("noReg" = String, Path, description = "Registration number")
    ),
    responses((status = 200, description = "Deleted"))
)]
pub async fn delete_ujian(
    State(state): State<UjianModuleState>,
    Path((id, no_reg)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    if !state.enable_ujian_mutation {
        return Err(ApiError(Error::problem(
            "Request.Invalid",
            "Fitur diblock /Ujian/Delete",
        )));
    }
    let uuid = parse_guid_param(&id, "Id")?;
    let handler = DeleteUjianCommandHandler::new(
        state.pool.clone(),
        state.ujian_repo.clone(),
        state.cbt_repo.clone(),
        state.jadwal_ujian_api.clone(),
        state.counter_store.clone(),
    );
    dispatch_command(
        &handler,
        DeleteUjianCommand {
            uuid,
            no_reg: sanitize(&no_reg),
        },
    )
    .await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    delete,
    path = "/Ujian/Cancel/{id}/{noReg}",
    tag = "Ujian",
    params(
        ("id" = String, Path, description = "Ujian UUID"),
        ("noReg" = String, Path, description = "Registration number")
    ),
    responses((status = 200, description = "Cancelled"))
)]
pub async fn cancel_ujian(
    State(state): State<UjianModuleState>,
    Path((id, no_reg)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    if !state.enable_ujian_mutation {
        return Err(ApiError(Error::problem(
            "Request.Invalid",
            "Fitur diblock /Ujian/Cancel",
        )));
    }
    let uuid = parse_guid_param(&id, "Id")?;
    let handler = CancelUjianCommandHandler::new(
        state.pool.clone(),
        state.ujian_repo.clone(),
        state.jadwal_ujian_api.clone(),
        state.counter_store.clone(),
    );
    dispatch_command(
        &handler,
        CancelUjianCommand {
            uuid,
            no_reg: sanitize(&no_reg),
        },
    )
    .await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    put,
    path = "/Ujian/Start",
    tag = "Ujian",
    request_body = StartUjianRequest,
    responses((status = 200, description = "Started"))
)]
pub async fn start_ujian(
    State(state): State<UjianModuleState>,
    Json(req): Json<StartUjianRequest>,
) -> Result<StatusCode, ApiError> {
    let uuid = parse_guid_param(&req.id, "Id")?;
    let handler = StartUjianCommandHandler::new(
        state.pool.clone(),
        state.ujian_repo.clone(),
        state.log_repo.clone(),
        state.signalr_hub.clone(),
    );
    dispatch_command(
        &handler,
        StartUjianCommand {
            uuid,
            no_reg: sanitize(&req.no_reg),
        },
    )
    .await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    put,
    path = "/Ujian/Done",
    tag = "Ujian",
    request_body = DoneUjianRequest,
    responses((status = 200, description = "Finished"))
)]
pub async fn done_ujian(
    State(state): State<UjianModuleState>,
    Json(req): Json<DoneUjianRequest>,
) -> Result<StatusCode, ApiError> {
    let uuid = parse_guid_param(&req.id, "Id")?;
    let handler = DoneUjianCommandHandler::new(
        state.pool.clone(),
        state.ujian_repo.clone(),
        state.log_repo.clone(),
        state.signalr_hub.clone(),
    );
    dispatch_command(
        &handler,
        DoneUjianCommand {
            uuid,
            no_reg: sanitize(&req.no_reg),
            mode: req.mode,
        },
    )
    .await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    get,
    path = "/Ujian/{id}/{noReg}",
    tag = "Ujian",
    params(
        ("id" = String, Path, description = "Ujian UUID"),
        ("noReg" = String, Path, description = "Registration number")
    ),
    responses((status = 200, description = "Ujian detail", body = UjianResponse))
)]
pub async fn get_ujian(
    State(state): State<UjianModuleState>,
    Path((id, no_reg)): Path<(String, String)>,
) -> Result<Json<UjianResponse>, ApiError> {
    let uuid = parse_guid_param(&id, "Id")?;
    let handler = GetUjianQueryHandler::new(state.pool, state.enable_trial);
    let data = dispatch_query(&handler, GetUjianQuery { uuid, no_reg }).await?;
    Ok(Json(data))
}

#[utoipa::path(
    get,
    path = "/Ujian",
    tag = "Ujian",
    responses((status = 200, description = "All ujian", body = Vec<UjianResponse>))
)]
pub async fn get_all_ujian(
    State(state): State<UjianModuleState>,
) -> Result<Json<Vec<UjianResponse>>, ApiError> {
    let handler = GetAllUjianQueryHandler::new(state.pool);
    let data = dispatch_query(&handler, GetAllUjianQuery).await?;
    Ok(Json(data))
}

#[utoipa::path(
    get,
    path = "/Ujian/{uuidJadwalUjian}/List",
    tag = "Ujian",
    security(("Bearer" = [])),
    params(("uuidJadwalUjian" = String, Path, description = "JadwalUjian UUID")),
    responses((status = 200, description = "Participants in schedule", body = Vec<UjianDetailResponse>))
)]
pub async fn get_all_ujian_by_jadwal(
    _auth: AdminAuth,
    State(state): State<UjianModuleState>,
    Path(uuid_jadwal_ujian): Path<String>,
) -> Result<Json<Vec<UjianDetailResponse>>, ApiError> {
    let uuid = parse_guid_param(&uuid_jadwal_ujian, "UuidJadwalUjian")?;
    let handler = GetAllUjianByJadwalUjianQueryHandler::new(state.pool);
    let data = dispatch_query(
        &handler,
        GetAllUjianByJadwalUjianQuery {
            uuid_jadwal_ujian: uuid,
        },
    )
    .await?;
    Ok(Json(data))
}

#[utoipa::path(
    put,
    path = "/Ujian/Cbt",
    tag = "Ujian",
    request_body = UpdateCbtRequest,
    responses((status = 200, description = "Answer recorded"))
)]
pub async fn update_ujian_cbt(
    State(state): State<UjianModuleState>,
    Json(req): Json<UpdateCbtRequest>,
) -> Result<StatusCode, ApiError> {
    let uuid_ujian = parse_guid_param(&req.uuid_ujian, "UuidUjian")?;
    let uuid_template_soal = parse_guid_param(&req.uuid_template_soal, "UuidTemplateSoal")?;
    let uuid_jawaban_benar = parse_guid_param(&req.uuid_jawaban_benar, "UuidJawabanBenar")?;
    let handler = UpdateCbtCommandHandler::new(
        state.pool.clone(),
        state.ujian_repo.clone(),
        state.cbt_repo.clone(),
        state.log_repo.clone(),
        state.jadwal_ujian_api.clone(),
        state.template_jawaban_api.clone(),
        state.timezone,
    );
    dispatch_command(
        &handler,
        UpdateCbtCommand {
            uuid_ujian,
            no_reg: sanitize(&req.no_reg),
            uuid_template_soal,
            uuid_jawaban_benar,
            mode: req.mode,
        },
    )
    .await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    get,
    path = "/Ujian/Cbt/{uuidUjian}",
    tag = "Ujian",
    params(("uuidUjian" = String, Path, description = "Ujian UUID")),
    responses((status = 200, description = "CBT questions & selections", body = Vec<CbtResponse>))
)]
pub async fn get_all_cbt_by_ujian(
    State(state): State<UjianModuleState>,
    Path(uuid_ujian): Path<String>,
) -> Result<Json<Vec<CbtResponse>>, ApiError> {
    let uuid = parse_guid_param(&uuid_ujian, "UuidUjian")?;
    let handler = GetAllCbtByUjianQueryHandler::new(state.pool);
    let data = dispatch_query(&handler, GetAllCbtByUjianQuery { uuid_ujian: uuid }).await?;
    Ok(Json(data))
}

pub fn router(state: UjianModuleState) -> Router {
    Router::new()
        .route(
            "/Ujian",
            post(create_ujian).put(update_ujian).get(get_all_ujian),
        )
        .route("/Ujian/Reschedule", post(reschedule_ujian))
        .route("/Ujian/Start", put(start_ujian))
        .route("/Ujian/Done", put(done_ujian))
        .route("/Ujian/Cbt", put(update_ujian_cbt))
        .route("/Ujian/Cbt/{uuidUjian}", get(get_all_cbt_by_ujian))
        .route("/Ujian/Cancel/{id}/{noReg}", delete(cancel_ujian))
        .route(
            "/Ujian/{uuidJadwalUjian}/List",
            get(get_all_ujian_by_jadwal),
        )
        .route("/Ujian/{id}/{noReg}", get(get_ujian).delete(delete_ujian))
        .route("/JadwalUjianHub/negotiate", post(negotiate_handler))
        .route("/JadwalUjianHub", get(ws_handler))
        .with_state(state)
}
