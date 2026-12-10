use crate::application::commands::{
    CreateAccountCommand, CreateAccountCommandHandler, DeleteAccountCommand,
    DeleteAccountCommandHandler, StatusAccountCommand, StatusAccountCommandHandler,
    UpdateAccountCommand, UpdateAccountCommandHandler,
};
use crate::application::queries::{
    AccountResponse, AuthenticationQuery, AuthenticationQueryHandler, GetAccountQuery,
    GetAccountQueryHandler, GetAllAccountQuery, GetAllAccountQueryHandler,
    GetAllAccountWithPagingQuery, GetAllAccountWithPagingQueryHandler,
};
use crate::infrastructure::AccountModuleState;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use unpak_cbt_common::application::messaging::{dispatch_command, dispatch_query};
use unpak_cbt_common::application::pagination::{PagedList, PagingRequest};
use unpak_cbt_common::domain::Error;
use unpak_cbt_common::presentation::{AdminAuth, ApiError, parse_guid_param, sanitize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct AuthenticationRequest {
    #[serde(alias = "Username")]
    pub username: String,
    #[serde(alias = "Password")]
    pub password: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct CreateAccountRequest {
    #[serde(alias = "Username")]
    pub username: String,
    #[serde(alias = "Password")]
    pub password: String,
    #[serde(alias = "Level")]
    pub level: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAccountRequest {
    #[serde(alias = "Id")]
    pub id: String,
    #[serde(alias = "Username")]
    pub username: String,
    #[serde(alias = "Password", default)]
    pub password: Option<String>,
    #[serde(alias = "Level")]
    pub level: String,
}

#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct StatusAccountRequest {
    #[serde(alias = "Id")]
    pub id: String,
    #[serde(alias = "Status")]
    pub status: String,
}

#[utoipa::path(
    post,
    path = "/Authentication",
    tag = "Auth",
    request_body = AuthenticationRequest,
    responses((status = 200, description = "JWT token", body = String))
)]
pub async fn authenticate(
    State(state): State<AccountModuleState>,
    Json(req): Json<AuthenticationRequest>,
) -> Result<Json<String>, ApiError> {
    if req.username.is_empty() || req.password.is_empty() {
        return Err(ApiError(Error::problem(
            "Request.Invalid",
            "Username atau password tidak boleh kosong",
        )));
    }
    let handler = AuthenticationQueryHandler::new(state.repository.clone(), state.jwt_config);
    let token = dispatch_query(
        &handler,
        AuthenticationQuery {
            username: sanitize(&req.username),
            password: req.password,
        },
    )
    .await?;
    Ok(Json(token))
}

#[utoipa::path(
    post,
    path = "/Account",
    tag = "Account",
    security(("Bearer" = [])),
    request_body = CreateAccountRequest,
    responses((status = 200, description = "Created account UUID", body = Uuid))
)]
pub async fn create_account(
    _auth: AdminAuth,
    State(state): State<AccountModuleState>,
    Json(req): Json<CreateAccountRequest>,
) -> Result<Json<Uuid>, ApiError> {
    let handler = CreateAccountCommandHandler::new(state.repository.clone(), state.hash_passwords);
    let uuid = dispatch_command(
        &handler,
        CreateAccountCommand {
            username: sanitize(&req.username),
            password: req.password,
            level: sanitize(&req.level),
        },
    )
    .await?;
    Ok(Json(uuid))
}

#[utoipa::path(
    put,
    path = "/Account",
    tag = "Account",
    security(("Bearer" = [])),
    request_body = UpdateAccountRequest,
    responses((status = 200, description = "Updated"))
)]
pub async fn update_account(
    _auth: AdminAuth,
    State(state): State<AccountModuleState>,
    Json(req): Json<UpdateAccountRequest>,
) -> Result<StatusCode, ApiError> {
    let uuid = parse_guid_param(&req.id, "Id")?;
    let handler = UpdateAccountCommandHandler::new(state.repository.clone(), state.hash_passwords);
    dispatch_command(
        &handler,
        UpdateAccountCommand {
            uuid,
            username: sanitize(&req.username),
            password: req.password,
            level: sanitize(&req.level),
        },
    )
    .await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    put,
    path = "/Account/status",
    tag = "Account",
    security(("Bearer" = [])),
    request_body = StatusAccountRequest,
    responses((status = 200, description = "Status updated"))
)]
pub async fn status_account(
    _auth: AdminAuth,
    State(state): State<AccountModuleState>,
    Json(req): Json<StatusAccountRequest>,
) -> Result<StatusCode, ApiError> {
    let uuid = parse_guid_param(&req.id, "Id")?;
    let handler = StatusAccountCommandHandler::new(state.repository.clone());
    dispatch_command(
        &handler,
        StatusAccountCommand {
            uuid,
            status: sanitize(&req.status),
        },
    )
    .await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    delete,
    path = "/Account/{id}",
    tag = "Account",
    security(("Bearer" = [])),
    params(("id" = String, Path, description = "Account UUID")),
    responses((status = 200, description = "Deleted"))
)]
pub async fn delete_account(
    _auth: AdminAuth,
    State(state): State<AccountModuleState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let uuid = parse_guid_param(&id, "Id")?;
    let handler = DeleteAccountCommandHandler::new(state.repository.clone());
    dispatch_command(&handler, DeleteAccountCommand { uuid }).await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    get,
    path = "/Account/{id}",
    tag = "Account",
    security(("Bearer" = [])),
    params(("id" = String, Path, description = "Account UUID")),
    responses((status = 200, description = "Account detail", body = AccountResponse))
)]
pub async fn get_account(
    _auth: AdminAuth,
    State(state): State<AccountModuleState>,
    Path(id): Path<String>,
) -> Result<Json<AccountResponse>, ApiError> {
    let uuid = parse_guid_param(&id, "Id")?;
    let handler = GetAccountQueryHandler::new(state.pool);
    let data = dispatch_query(&handler, GetAccountQuery { uuid }).await?;
    Ok(Json(data))
}

#[utoipa::path(
    get,
    path = "/Account",
    tag = "Account",
    security(("Bearer" = [])),
    responses((status = 200, description = "All accounts", body = Vec<AccountResponse>))
)]
pub async fn get_all_accounts(
    _auth: AdminAuth,
    State(state): State<AccountModuleState>,
) -> Result<Json<Vec<AccountResponse>>, ApiError> {
    let handler = GetAllAccountQueryHandler::new(state.pool);
    let data = dispatch_query(&handler, GetAllAccountQuery).await?;
    Ok(Json(data))
}

#[utoipa::path(
    post,
    path = "/Accounts",
    tag = "Account",
    security(("Bearer" = [])),
    request_body = PagingRequest,
    responses((status = 200, description = "Paged accounts", body = PagedList<AccountResponse>))
)]
pub async fn get_all_accounts_paging(
    _auth: AdminAuth,
    State(state): State<AccountModuleState>,
    Json(mut req): Json<PagingRequest>,
) -> Result<Json<PagedList<AccountResponse>>, ApiError> {
    req.search_term = req.search_term.map(|t| sanitize(&t));
    let handler = GetAllAccountWithPagingQueryHandler::new(state.pool);
    let data = dispatch_query(&handler, GetAllAccountWithPagingQuery { request: req }).await?;
    Ok(Json(data))
}

pub fn router(state: AccountModuleState) -> Router {
    Router::new()
        .route("/Authentication", post(authenticate))
        .route(
            "/Account",
            post(create_account)
                .put(update_account)
                .get(get_all_accounts),
        )
        .route("/Account/status", put(status_account))
        .route("/Account/{id}", get(get_account).delete(delete_account))
        .route("/Accounts", post(get_all_accounts_paging))
        .with_state(state)
}
