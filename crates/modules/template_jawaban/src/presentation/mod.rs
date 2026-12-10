use crate::application::commands::{
    CreateTemplateJawabanCommand, CreateTemplateJawabanCommandHandler,
    DeleteTemplateJawabanCommand, DeleteTemplateJawabanCommandHandler,
    UpdateTemplateJawabanCommand, UpdateTemplateJawabanCommandHandler,
};
use crate::application::queries::{
    GetAllTemplateJawabanByBankSoalQuery, GetAllTemplateJawabanByBankSoalQueryHandler,
    GetAllTemplateJawabanByBankSoalV2Query, GetAllTemplateJawabanByBankSoalV2QueryHandler,
    GetAllTemplateJawabanQuery, GetAllTemplateJawabanQueryHandler,
    GetAllTemplateJawabanWithPagingQuery, GetAllTemplateJawabanWithPagingQueryHandler,
    GetTemplateJawabanQuery, GetTemplateJawabanQueryHandler, TemplateJawabanResponse,
};
use crate::infrastructure::TemplateJawabanModuleState;
use axum::extract::{Multipart, Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use unpak_cbt_common::application::messaging::{dispatch_command, dispatch_query};
use unpak_cbt_common::application::pagination::{PagedList, PagingRequest};
use unpak_cbt_common::domain::Error;
use unpak_cbt_common::presentation::{AdminAuth, ApiError, parse_guid_param};
use uuid::Uuid;

#[utoipa::path(
    post,
    path = "/TemplateJawaban",
    tag = "TemplateJawaban",
    security(("Bearer" = [])),
    responses((status = 200, description = "Created TemplateJawaban UUID", body = Uuid))
)]
pub async fn create_template_jawaban(
    _auth: AdminAuth,
    State(state): State<TemplateJawabanModuleState>,
    mut multipart: Multipart,
) -> Result<Json<Uuid>, ApiError> {
    let mut id_template_soal_raw = String::new();
    let mut jawaban_text: Option<String> = None;
    let mut uploaded_file: Option<(String, Option<String>, Vec<u8>)> = None;

    while let Some(field) = multipart.next_field().await.map_err(|e| {
        ApiError(Error::problem(
            "Request.Invalid",
            format!("Invalid multipart: {e}"),
        ))
    })? {
        let name = field.name().unwrap_or("").to_ascii_lowercase();
        match name.as_str() {
            "idtemplatesoal" => id_template_soal_raw = field.text().await.unwrap_or_default(),
            "jawabantext" => jawaban_text = Some(field.text().await.unwrap_or_default()),
            "jawabanimg" => {
                let filename = field.file_name().unwrap_or("").to_string();
                let content_type = field.content_type().map(ToString::to_string);
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| {
                        ApiError(Error::problem(
                            "Request.Invalid",
                            format!("Failed reading uploaded file: {e}"),
                        ))
                    })?
                    .to_vec();
                if !bytes.is_empty() && !filename.is_empty() {
                    uploaded_file = Some((filename, content_type, bytes));
                }
            }
            _ => {}
        }
    }

    let id_template_soal = parse_guid_param(&id_template_soal_raw, "IdTemplateSoal")?;

    let saved_img = match uploaded_file {
        Some((filename, content_type, bytes)) => Some(
            state
                .file_provider
                .save_image("jawaban_img", &filename, content_type.as_deref(), &bytes)
                .await?,
        ),
        None => None,
    };

    let handler = CreateTemplateJawabanCommandHandler::new(
        state.repository.clone(),
        state.template_pertanyaan_api.clone(),
    );

    let cmd_result = dispatch_command(
        &handler,
        CreateTemplateJawabanCommand {
            id_template_soal,
            jawaban_text,
            jawaban_img: saved_img.clone(),
        },
    )
    .await;

    match cmd_result {
        Ok(uuid) => Ok(Json(uuid)),
        Err(err) => {
            if let Some(ref path) = saved_img {
                state.file_provider.delete_relative_file(path).await;
            }
            Err(ApiError(err))
        }
    }
}

#[utoipa::path(
    put,
    path = "/TemplateJawaban",
    tag = "TemplateJawaban",
    security(("Bearer" = [])),
    responses((status = 200, description = "Updated"))
)]
pub async fn update_template_jawaban(
    _auth: AdminAuth,
    State(state): State<TemplateJawabanModuleState>,
    mut multipart: Multipart,
) -> Result<StatusCode, ApiError> {
    let mut id_raw = String::new();
    let mut id_template_soal_raw = String::new();
    let mut jawaban_text: Option<String> = None;
    let mut uploaded_file: Option<(String, Option<String>, Vec<u8>)> = None;

    while let Some(field) = multipart.next_field().await.map_err(|e| {
        ApiError(Error::problem(
            "Request.Invalid",
            format!("Invalid multipart: {e}"),
        ))
    })? {
        let name = field.name().unwrap_or("").to_ascii_lowercase();
        match name.as_str() {
            "id" => id_raw = field.text().await.unwrap_or_default(),
            "idtemplatesoal" => id_template_soal_raw = field.text().await.unwrap_or_default(),
            "jawabantext" => jawaban_text = Some(field.text().await.unwrap_or_default()),
            "jawabanimg" => {
                let filename = field.file_name().unwrap_or("").to_string();
                let content_type = field.content_type().map(ToString::to_string);
                let bytes = field
                    .bytes()
                    .await
                    .map_err(|e| {
                        ApiError(Error::problem(
                            "Request.Invalid",
                            format!("Failed reading uploaded file: {e}"),
                        ))
                    })?
                    .to_vec();
                if !bytes.is_empty() && !filename.is_empty() {
                    uploaded_file = Some((filename, content_type, bytes));
                }
            }
            _ => {}
        }
    }

    let uuid = parse_guid_param(&id_raw, "Id")?;
    let id_template_soal = parse_guid_param(&id_template_soal_raw, "IdTemplateSoal")?;

    let saved_img = match uploaded_file {
        Some((filename, content_type, bytes)) => Some(
            state
                .file_provider
                .save_image("jawaban_img", &filename, content_type.as_deref(), &bytes)
                .await?,
        ),
        None => None,
    };

    let handler = UpdateTemplateJawabanCommandHandler::new(
        state.repository.clone(),
        state.template_pertanyaan_api.clone(),
        state.file_provider.clone(),
    );

    let cmd_result = dispatch_command(
        &handler,
        UpdateTemplateJawabanCommand {
            uuid,
            id_template_soal,
            jawaban_text,
            jawaban_img: saved_img.clone(),
        },
    )
    .await;

    if let Err(err) = cmd_result {
        if let Some(ref path) = saved_img {
            state.file_provider.delete_relative_file(path).await;
        }
        return Err(ApiError(err));
    }

    Ok(StatusCode::OK)
}

#[utoipa::path(
    delete,
    path = "/TemplateJawaban/{id}",
    tag = "TemplateJawaban",
    security(("Bearer" = [])),
    params(("id" = String, Path, description = "TemplateJawaban UUID")),
    responses((status = 200, description = "Deleted"))
)]
pub async fn delete_template_jawaban(
    _auth: AdminAuth,
    State(state): State<TemplateJawabanModuleState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let uuid = parse_guid_param(&id, "Id")?;
    let handler = DeleteTemplateJawabanCommandHandler::new(
        state.repository.clone(),
        state.file_provider.clone(),
    );
    dispatch_command(&handler, DeleteTemplateJawabanCommand { uuid }).await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    get,
    path = "/TemplateJawaban/{id}",
    tag = "TemplateJawaban",
    security(("Bearer" = [])),
    params(("id" = String, Path, description = "TemplateJawaban UUID")),
    responses((status = 200, description = "Detail", body = TemplateJawabanResponse))
)]
pub async fn get_template_jawaban(
    _auth: AdminAuth,
    State(state): State<TemplateJawabanModuleState>,
    Path(id): Path<String>,
) -> Result<Json<TemplateJawabanResponse>, ApiError> {
    let uuid = parse_guid_param(&id, "Id")?;
    let handler = GetTemplateJawabanQueryHandler::new(state.pool);
    let data = dispatch_query(&handler, GetTemplateJawabanQuery { uuid }).await?;
    Ok(Json(data))
}

#[utoipa::path(
    get,
    path = "/TemplateJawaban",
    tag = "TemplateJawaban",
    security(("Bearer" = [])),
    responses((status = 200, description = "All answers", body = Vec<TemplateJawabanResponse>))
)]
pub async fn get_all_template_jawaban(
    _auth: AdminAuth,
    State(state): State<TemplateJawabanModuleState>,
) -> Result<Json<Vec<TemplateJawabanResponse>>, ApiError> {
    let handler = GetAllTemplateJawabanQueryHandler::new(state.pool);
    let data = dispatch_query(&handler, GetAllTemplateJawabanQuery).await?;
    Ok(Json(data))
}

#[utoipa::path(
    post,
    path = "/TemplateJawabans",
    tag = "TemplateJawaban",
    security(("Bearer" = [])),
    request_body = PagingRequest,
    responses((status = 200, description = "Paged answers", body = PagedList<TemplateJawabanResponse>))
)]
pub async fn get_all_template_jawaban_paging(
    _auth: AdminAuth,
    State(state): State<TemplateJawabanModuleState>,
    Json(req): Json<PagingRequest>,
) -> Result<Json<PagedList<TemplateJawabanResponse>>, ApiError> {
    let handler = GetAllTemplateJawabanWithPagingQueryHandler::new(state.pool);
    let data = dispatch_query(
        &handler,
        GetAllTemplateJawabanWithPagingQuery { request: req },
    )
    .await?;
    Ok(Json(data))
}

#[utoipa::path(
    get,
    path = "/TemplateJawaban/BankSoal/{uuidBankSoal}",
    tag = "TemplateJawaban",
    params(("uuidBankSoal" = String, Path, description = "BankSoal UUID")),
    responses((status = 200, description = "Answers by BankSoal", body = Vec<TemplateJawabanResponse>))
)]
pub async fn get_template_jawaban_by_bank_soal(
    State(state): State<TemplateJawabanModuleState>,
    Path(uuid_bank_soal): Path<String>,
) -> Result<Json<Vec<TemplateJawabanResponse>>, ApiError> {
    let bank_soal_uuid = parse_guid_param(&uuid_bank_soal, "UuidBankSoal")?;
    let handler = GetAllTemplateJawabanByBankSoalQueryHandler::new(state.pool);
    let data = dispatch_query(
        &handler,
        GetAllTemplateJawabanByBankSoalQuery { bank_soal_uuid },
    )
    .await?;
    Ok(Json(data))
}

#[utoipa::path(
    get,
    path = "/TemplateJawaban/BankSoalV2/{uuidBankSoal}",
    tag = "TemplateJawaban",
    params(("uuidBankSoal" = String, Path, description = "BankSoal UUID")),
    responses((status = 200, description = "Randomized answers by BankSoal", body = Vec<TemplateJawabanResponse>))
)]
pub async fn get_template_jawaban_by_bank_soal_v2(
    State(state): State<TemplateJawabanModuleState>,
    Path(uuid_bank_soal): Path<String>,
) -> Result<Json<Vec<TemplateJawabanResponse>>, ApiError> {
    let bank_soal_uuid = parse_guid_param(&uuid_bank_soal, "UuidBankSoal")?;
    let handler = GetAllTemplateJawabanByBankSoalV2QueryHandler::new(state.pool);
    let data = dispatch_query(
        &handler,
        GetAllTemplateJawabanByBankSoalV2Query { bank_soal_uuid },
    )
    .await?;
    Ok(Json(data))
}

pub fn router(state: TemplateJawabanModuleState) -> Router {
    Router::new()
        .route(
            "/TemplateJawaban",
            post(create_template_jawaban)
                .put(update_template_jawaban)
                .get(get_all_template_jawaban),
        )
        .route(
            "/TemplateJawaban/{id}",
            get(get_template_jawaban).delete(delete_template_jawaban),
        )
        .route("/TemplateJawabans", post(get_all_template_jawaban_paging))
        .route(
            "/TemplateJawaban/BankSoal/{uuidBankSoal}",
            get(get_template_jawaban_by_bank_soal),
        )
        .route(
            "/TemplateJawaban/BankSoalV2/{uuidBankSoal}",
            get(get_template_jawaban_by_bank_soal_v2),
        )
        .with_state(state)
}
