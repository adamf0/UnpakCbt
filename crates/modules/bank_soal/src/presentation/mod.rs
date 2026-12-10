use crate::application::commands::{
    CreateBankSoalCommand, CreateBankSoalCommandHandler, DeleteBankSoalCommand,
    DeleteBankSoalCommandHandler, StatusBankSoalCommand, StatusBankSoalCommandHandler,
    UpdateBankSoalCommand, UpdateBankSoalCommandHandler,
};
use crate::application::queries::{
    BankSoalResponse, GetAllBankSoalQuery, GetAllBankSoalQueryHandler,
    GetAllBankSoalWithPagingQuery, GetAllBankSoalWithPagingQueryHandler, GetBankSoalQuery,
    GetBankSoalQueryHandler,
};
use crate::infrastructure::BankSoalModuleState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use unpak_cbt_common::application::messaging::{dispatch_command, dispatch_query};
use unpak_cbt_common::application::pagination::{PagedList, PagingRequest};
use unpak_cbt_common::presentation::{AdminAuth, ApiError, parse_guid_param, sanitize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateBankSoalRequest {
    #[serde(alias = "Judul")]
    pub judul: String,
    #[serde(alias = "Rule", default)]
    pub rule: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBankSoalRequest {
    #[serde(alias = "Id")]
    pub id: String,
    #[serde(alias = "Judul")]
    pub judul: String,
    #[serde(alias = "Rule", default)]
    pub rule: Option<String>,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatusBankSoalRequest {
    #[serde(alias = "Id")]
    pub id: String,
    #[serde(alias = "Status")]
    pub status: String,
}

#[utoipa::path(
    post,
    path = "/BankSoal",
    tag = "BankSoal",
    security(("Bearer" = [])),
    request_body = CreateBankSoalRequest,
    responses((status = 200, description = "Created BankSoal UUID", body = Uuid))
)]
pub async fn create_bank_soal(
    _auth: AdminAuth,
    State(state): State<BankSoalModuleState>,
    Json(req): Json<CreateBankSoalRequest>,
) -> Result<Json<Uuid>, ApiError> {
    let handler = CreateBankSoalCommandHandler::new(state.repository.clone());
    let uuid = dispatch_command(
        &handler,
        CreateBankSoalCommand {
            judul: sanitize(&req.judul),
            rule: req.rule,
        },
    )
    .await?;
    Ok(Json(uuid))
}

#[utoipa::path(
    put,
    path = "/BankSoal",
    tag = "BankSoal",
    security(("Bearer" = [])),
    request_body = UpdateBankSoalRequest,
    responses((status = 200, description = "Updated"))
)]
pub async fn update_bank_soal(
    _auth: AdminAuth,
    State(state): State<BankSoalModuleState>,
    Json(req): Json<UpdateBankSoalRequest>,
) -> Result<StatusCode, ApiError> {
    let uuid = parse_guid_param(&req.id, "Id")?;
    let handler = UpdateBankSoalCommandHandler::new(state.repository.clone());
    // Fixed C# double-sanitization bug: sanitize once.
    dispatch_command(
        &handler,
        UpdateBankSoalCommand {
            uuid,
            judul: sanitize(&req.judul),
            rule: req.rule,
        },
    )
    .await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    put,
    path = "/BankSoal/status",
    tag = "BankSoal",
    security(("Bearer" = [])),
    request_body = StatusBankSoalRequest,
    responses((status = 200, description = "Status updated"))
)]
pub async fn status_bank_soal(
    _auth: AdminAuth,
    State(state): State<BankSoalModuleState>,
    Json(req): Json<StatusBankSoalRequest>,
) -> Result<StatusCode, ApiError> {
    let uuid = parse_guid_param(&req.id, "Id")?;
    let handler = StatusBankSoalCommandHandler::new(state.repository.clone());
    dispatch_command(
        &handler,
        StatusBankSoalCommand {
            uuid,
            status: sanitize(&req.status),
        },
    )
    .await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    delete,
    path = "/BankSoal/{id}",
    tag = "BankSoal",
    security(("Bearer" = [])),
    params(("id" = String, Path, description = "BankSoal UUID")),
    responses((status = 200, description = "Deleted"))
)]
pub async fn delete_bank_soal(
    _auth: AdminAuth,
    State(state): State<BankSoalModuleState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let uuid = parse_guid_param(&id, "Id")?;
    let handler =
        DeleteBankSoalCommandHandler::new(state.repository.clone(), state.jadwal_ujian_api.clone());
    dispatch_command(&handler, DeleteBankSoalCommand { uuid }).await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    get,
    path = "/BankSoal/{id}",
    tag = "BankSoal",
    params(("id" = String, Path, description = "BankSoal UUID")),
    responses((status = 200, description = "BankSoal detail", body = BankSoalResponse))
)]
pub async fn get_bank_soal(
    State(state): State<BankSoalModuleState>,
    Path(id): Path<String>,
) -> Result<Json<BankSoalResponse>, ApiError> {
    let uuid = parse_guid_param(&id, "Id")?;
    let handler = GetBankSoalQueryHandler::new(state.pool);
    let data = dispatch_query(&handler, GetBankSoalQuery { uuid }).await?;
    Ok(Json(data))
}

#[utoipa::path(
    get,
    path = "/BankSoal",
    tag = "BankSoal",
    security(("Bearer" = [])),
    responses((status = 200, description = "All BankSoal", body = Vec<BankSoalResponse>))
)]
pub async fn get_all_bank_soal(
    _auth: AdminAuth,
    State(state): State<BankSoalModuleState>,
) -> Result<Json<Vec<BankSoalResponse>>, ApiError> {
    let handler = GetAllBankSoalQueryHandler::new(state.pool);
    let data = dispatch_query(&handler, GetAllBankSoalQuery).await?;
    Ok(Json(data))
}

#[utoipa::path(
    post,
    path = "/BankSoals",
    tag = "BankSoal",
    security(("Bearer" = [])),
    request_body = PagingRequest,
    responses((status = 200, description = "Paged BankSoal", body = PagedList<BankSoalResponse>))
)]
pub async fn get_all_bank_soal_paging(
    _auth: AdminAuth,
    State(state): State<BankSoalModuleState>,
    Json(mut req): Json<PagingRequest>,
) -> Result<Json<PagedList<BankSoalResponse>>, ApiError> {
    req.search_term = req.search_term.map(|t| sanitize(&t));
    let handler = GetAllBankSoalWithPagingQueryHandler::new(state.pool);
    let data = dispatch_query(&handler, GetAllBankSoalWithPagingQuery { request: req }).await?;
    Ok(Json(data))
}

pub fn router(state: BankSoalModuleState) -> Router {
    Router::new()
        .route(
            "/BankSoal",
            post(create_bank_soal)
                .put(update_bank_soal)
                .get(get_all_bank_soal),
        )
        .route("/BankSoal/status", put(status_bank_soal))
        .route(
            "/BankSoal/{id}",
            get(get_bank_soal).delete(delete_bank_soal),
        )
        .route("/BankSoals", post(get_all_bank_soal_paging))
        .with_state(state)
}
