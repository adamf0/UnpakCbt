use crate::application::commands::{
    CreateTemplatePertanyaanCommand, CreateTemplatePertanyaanCommandHandler,
    DeleteTemplatePertanyaanCommand, DeleteTemplatePertanyaanCommandHandler,
    RemoveImageTemplatePertanyaanCommand, RemoveImageTemplatePertanyaanCommandHandler,
    UpdateTemplatePertanyaanCommand, UpdateTemplatePertanyaanCommandHandler,
};
use crate::application::queries::{
    GetAllTemplatePertanyaanByBankSoalQuery, GetAllTemplatePertanyaanByBankSoalQueryHandler,
    GetAllTemplatePertanyaanByBankSoalV2Query, GetAllTemplatePertanyaanByBankSoalV2QueryHandler,
    GetAllTemplatePertanyaanQuery, GetAllTemplatePertanyaanQueryHandler,
    GetAllTemplatePertanyaanWithPagingQuery, GetAllTemplatePertanyaanWithPagingQueryHandler,
    GetTemplatePertanyaanQuery, GetTemplatePertanyaanQueryHandler, TemplatePertanyaanResponse,
    TemplatePertanyaanResponseV2,
};
use crate::infrastructure::TemplatePertanyaanModuleState;
use axum::extract::{Multipart, Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use unpak_cbt_common::application::messaging::{dispatch_command, dispatch_query};
use unpak_cbt_common::application::pagination::{PagedList, PagingRequest};
use unpak_cbt_common::domain::Error;
use unpak_cbt_common::presentation::{AdminAuth, ApiError, parse_guid_param, sanitize};
use uuid::Uuid;

#[utoipa::path(
    post,
    path = "/TemplatePertanyaan",
    tag = "TemplatePertanyaan",
    security(("Bearer" = [])),
    responses((status = 200, description = "Created TemplatePertanyaan UUID", body = Uuid))
)]
pub async fn create_template_pertanyaan(
    _auth: AdminAuth,
    State(state): State<TemplatePertanyaanModuleState>,
    mut multipart: Multipart,
) -> Result<Json<Uuid>, ApiError> {
    let mut id_bank_soal_raw = String::new();
    let mut tipe = String::new();

    while let Some(field) = multipart.next_field().await.map_err(|e| {
        ApiError(Error::problem(
            "Request.Invalid",
            format!("Invalid multipart: {e}"),
        ))
    })? {
        let name = field.name().unwrap_or("").to_ascii_lowercase();
        match name.as_str() {
            "idbanksoal" => {
                id_bank_soal_raw = field.text().await.unwrap_or_default();
            }
            "tipe" => {
                tipe = field.text().await.unwrap_or_default();
            }
            _ => {}
        }
    }

    let id_bank_soal = parse_guid_param(&id_bank_soal_raw, "IdBankSoal")?;

    let handler = CreateTemplatePertanyaanCommandHandler::new(
        state.repository.clone(),
        state.bank_soal_api.clone(),
        state.template_jawaban_api.clone(),
    );

    let uuid = dispatch_command(
        &handler,
        CreateTemplatePertanyaanCommand {
            id_bank_soal,
            tipe: sanitize(&tipe),
            pertanyaan: None,
            gambar: None,
            jawaban: None,
            bobot: None,
            state: "init".to_string(),
        },
    )
    .await?;

    Ok(Json(uuid))
}

#[utoipa::path(
    put,
    path = "/TemplatePertanyaan",
    tag = "TemplatePertanyaan",
    security(("Bearer" = [])),
    responses((status = 200, description = "Updated"))
)]
pub async fn update_template_pertanyaan(
    _auth: AdminAuth,
    State(state): State<TemplatePertanyaanModuleState>,
    mut multipart: Multipart,
) -> Result<StatusCode, ApiError> {
    let mut id_raw = String::new();
    let mut id_bank_soal_raw = String::new();
    let mut tipe = String::new();
    let mut pertanyaan: Option<String> = None;
    let mut jawaban_raw = String::new();
    let mut bobot_raw = String::new();
    let mut state_val: Option<String> = None;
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
            "idbanksoal" => id_bank_soal_raw = field.text().await.unwrap_or_default(),
            "tipe" => tipe = field.text().await.unwrap_or_default(),
            "pertanyaan" => pertanyaan = Some(field.text().await.unwrap_or_default()),
            "jawaban" => jawaban_raw = field.text().await.unwrap_or_default(),
            "bobot" => bobot_raw = field.text().await.unwrap_or_default(),
            "state" => state_val = Some(field.text().await.unwrap_or_default()),
            "gambar" => {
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
    let id_bank_soal = parse_guid_param(&id_bank_soal_raw, "IdBankSoal")?;
    let jawaban = parse_guid_param(&jawaban_raw, "Jawaban")?;

    let bobot: i32 = bobot_raw.trim().parse().map_err(|_| {
        ApiError(Error::problem(
            "Request.Invalid",
            "Bobot harus berupa angka bulat",
        ))
    })?;

    let saved_img = match uploaded_file {
        Some((filename, content_type, bytes)) => Some(
            state
                .file_provider
                .save_image("pertanyaan_img", &filename, content_type.as_deref(), &bytes)
                .await?,
        ),
        None => None,
    };

    let handler = UpdateTemplatePertanyaanCommandHandler::new(
        state.repository.clone(),
        state.bank_soal_api.clone(),
        state.template_jawaban_api.clone(),
        state.file_provider.clone(),
    );

    let cmd_result = dispatch_command(
        &handler,
        UpdateTemplatePertanyaanCommand {
            uuid,
            id_bank_soal,
            tipe: sanitize(&tipe),
            pertanyaan,
            gambar: saved_img.clone(),
            jawaban: Some(jawaban),
            bobot,
            state: Some(sanitize(state_val.as_deref().unwrap_or(""))),
        },
    )
    .await;

    // Rollback orphaned upload if command fails.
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
    path = "/TemplatePertanyaan/{id}",
    tag = "TemplatePertanyaan",
    security(("Bearer" = [])),
    params(("id" = String, Path, description = "TemplatePertanyaan UUID")),
    responses((status = 200, description = "Deleted"))
)]
pub async fn delete_template_pertanyaan(
    _auth: AdminAuth,
    State(state): State<TemplatePertanyaanModuleState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let uuid = parse_guid_param(&id, "Id")?;
    let handler = DeleteTemplatePertanyaanCommandHandler::new(
        state.repository.clone(),
        state.file_provider.clone(),
    );
    dispatch_command(&handler, DeleteTemplatePertanyaanCommand { uuid }).await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    get,
    path = "/TemplatePertanyaan/{id}/RemoveImage",
    tag = "TemplatePertanyaan",
    security(("Bearer" = [])),
    params(("id" = String, Path, description = "TemplatePertanyaan UUID")),
    responses((status = 200, description = "Image removed"))
)]
pub async fn remove_image_template_pertanyaan(
    _auth: AdminAuth,
    State(state): State<TemplatePertanyaanModuleState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    let uuid = parse_guid_param(&id, "Id")?;
    let handler = RemoveImageTemplatePertanyaanCommandHandler::new(
        state.repository.clone(),
        state.file_provider.clone(),
    );
    dispatch_command(&handler, RemoveImageTemplatePertanyaanCommand { uuid }).await?;
    Ok(StatusCode::OK)
}

#[utoipa::path(
    get,
    path = "/TemplatePertanyaan/{id}",
    tag = "TemplatePertanyaan",
    security(("Bearer" = [])),
    params(("id" = String, Path, description = "TemplatePertanyaan UUID")),
    responses((status = 200, description = "Detail", body = TemplatePertanyaanResponse))
)]
pub async fn get_template_pertanyaan(
    _auth: AdminAuth,
    State(state): State<TemplatePertanyaanModuleState>,
    Path(id): Path<String>,
) -> Result<Json<TemplatePertanyaanResponse>, ApiError> {
    let uuid = parse_guid_param(&id, "Id")?;
    let handler = GetTemplatePertanyaanQueryHandler::new(state.pool);
    let data = dispatch_query(&handler, GetTemplatePertanyaanQuery { uuid }).await?;
    Ok(Json(data))
}

#[utoipa::path(
    get,
    path = "/TemplatePertanyaan",
    tag = "TemplatePertanyaan",
    security(("Bearer" = [])),
    responses((status = 200, description = "All questions", body = Vec<TemplatePertanyaanResponse>))
)]
pub async fn get_all_template_pertanyaan(
    _auth: AdminAuth,
    State(state): State<TemplatePertanyaanModuleState>,
) -> Result<Json<Vec<TemplatePertanyaanResponse>>, ApiError> {
    let handler = GetAllTemplatePertanyaanQueryHandler::new(state.pool);
    let data = dispatch_query(&handler, GetAllTemplatePertanyaanQuery).await?;
    Ok(Json(data))
}

#[utoipa::path(
    post,
    path = "/TemplatePertanyaans",
    tag = "TemplatePertanyaan",
    security(("Bearer" = [])),
    request_body = PagingRequest,
    responses((status = 200, description = "Paged questions", body = PagedList<TemplatePertanyaanResponse>))
)]
pub async fn get_all_template_pertanyaan_paging(
    _auth: AdminAuth,
    State(state): State<TemplatePertanyaanModuleState>,
    Json(req): Json<PagingRequest>,
) -> Result<Json<PagedList<TemplatePertanyaanResponse>>, ApiError> {
    let handler = GetAllTemplatePertanyaanWithPagingQueryHandler::new(state.pool);
    let data = dispatch_query(
        &handler,
        GetAllTemplatePertanyaanWithPagingQuery { request: req },
    )
    .await?;
    Ok(Json(data))
}

#[utoipa::path(
    get,
    path = "/TemplatePertanyaan/BankSoal/{uuidBankSoal}",
    tag = "TemplatePertanyaan",
    params(("uuidBankSoal" = String, Path, description = "BankSoal UUID")),
    responses((status = 200, description = "Questions by BankSoal", body = Vec<TemplatePertanyaanResponse>))
)]
pub async fn get_template_pertanyaan_by_bank_soal(
    State(state): State<TemplatePertanyaanModuleState>,
    Path(uuid_bank_soal): Path<String>,
) -> Result<Json<Vec<TemplatePertanyaanResponse>>, ApiError> {
    let bank_soal_uuid = parse_guid_param(&uuid_bank_soal, "UuidBankSoal")?;
    let handler = GetAllTemplatePertanyaanByBankSoalQueryHandler::new(state.pool);
    let data = dispatch_query(
        &handler,
        GetAllTemplatePertanyaanByBankSoalQuery { bank_soal_uuid },
    )
    .await?;
    Ok(Json(data))
}

#[utoipa::path(
    get,
    path = "/TemplatePertanyaan/BankSoalV2/{uuidBankSoal}",
    tag = "TemplatePertanyaan",
    params(("uuidBankSoal" = String, Path, description = "BankSoal UUID")),
    responses((status = 200, description = "Randomized active questions by BankSoal", body = Vec<TemplatePertanyaanResponseV2>))
)]
pub async fn get_template_pertanyaan_by_bank_soal_v2(
    State(state): State<TemplatePertanyaanModuleState>,
    Path(uuid_bank_soal): Path<String>,
) -> Result<Json<Vec<TemplatePertanyaanResponseV2>>, ApiError> {
    let bank_soal_uuid = parse_guid_param(&uuid_bank_soal, "UuidBankSoal")?;
    let handler = GetAllTemplatePertanyaanByBankSoalV2QueryHandler::new(state.pool);
    let data = dispatch_query(
        &handler,
        GetAllTemplatePertanyaanByBankSoalV2Query { bank_soal_uuid },
    )
    .await?;
    Ok(Json(data))
}

pub fn router(state: TemplatePertanyaanModuleState) -> Router {
    Router::new()
        .route(
            "/TemplatePertanyaan",
            post(create_template_pertanyaan)
                .put(update_template_pertanyaan)
                .get(get_all_template_pertanyaan),
        )
        .route(
            "/TemplatePertanyaan/{id}",
            get(get_template_pertanyaan).delete(delete_template_pertanyaan),
        )
        .route(
            "/TemplatePertanyaan/{id}/RemoveImage",
            get(remove_image_template_pertanyaan),
        )
        .route(
            "/TemplatePertanyaans",
            post(get_all_template_pertanyaan_paging),
        )
        .route(
            "/TemplatePertanyaan/BankSoal/{uuidBankSoal}",
            get(get_template_pertanyaan_by_bank_soal),
        )
        .route(
            "/TemplatePertanyaan/BankSoalV2/{uuidBankSoal}",
            get(get_template_pertanyaan_by_bank_soal_v2),
        )
        .with_state(state)
}
