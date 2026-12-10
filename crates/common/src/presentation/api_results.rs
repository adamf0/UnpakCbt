use crate::domain::{Error, ErrorType};
use axum::Json;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// RFC 7231 / ASP.NET Core compatible ProblemDetails JSON payload.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ProblemDetails {
    #[serde(rename = "type")]
    pub problem_type: String,
    pub title: String,
    pub status: u16,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub errors: Option<Vec<Error>>,
}

/// Wrapper implementing `axum::response::IntoResponse` matching `UnpakCbt.Common.Presentation.ApiResults.Problem`.
#[derive(Debug, Clone)]
pub struct ApiError(pub Error);

impl From<Error> for ApiError {
    fn from(error: Error) -> Self {
        Self(error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let error = self.0;
        let (status, problem_type, title, detail, errors) = match error.error_type {
            ErrorType::Validation => (
                StatusCode::BAD_REQUEST,
                "https://tools.ietf.org/html/rfc7231#section-6.5.1",
                error.code,
                error.description,
                error.errors,
            ),
            ErrorType::Problem => (
                StatusCode::BAD_REQUEST,
                "https://tools.ietf.org/html/rfc7231#section-6.5.1",
                error.code,
                error.description,
                None,
            ),
            ErrorType::NotFound => (
                StatusCode::NOT_FOUND,
                "https://tools.ietf.org/html/rfc7231#section-6.5.4",
                error.code,
                error.description,
                None,
            ),
            ErrorType::Conflict => (
                StatusCode::CONFLICT,
                "https://tools.ietf.org/html/rfc7231#section-6.5.8",
                error.code,
                error.description,
                None,
            ),
            ErrorType::Failure => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "https://tools.ietf.org/html/rfc7231#section-6.6.1",
                "Server failure".to_string(),
                "An unexpected error occurred".to_string(),
                None,
            ),
        };

        let body = ProblemDetails {
            problem_type: problem_type.to_string(),
            title,
            status: status.as_u16(),
            detail,
            errors,
        };

        (
            status,
            [(
                header::CONTENT_TYPE,
                "application/problem+json; charset=utf-8",
            )],
            Json(body),
        )
            .into_response()
    }
}

/// Constructs an RFC 7231 ProblemDetails response directly (used by middleware & auth).
pub fn problem_response(status: StatusCode, title: &str, detail: &str) -> Response {
    let problem_type = match status {
        StatusCode::BAD_REQUEST => "https://tools.ietf.org/html/rfc7231#section-6.5.1",
        StatusCode::UNAUTHORIZED => "https://tools.ietf.org/html/rfc7235#section-3.1",
        StatusCode::NOT_FOUND => "https://tools.ietf.org/html/rfc7231#section-6.5.4",
        StatusCode::CONFLICT => "https://tools.ietf.org/html/rfc7231#section-6.5.8",
        StatusCode::EXPECTATION_FAILED => "https://tools.ietf.org/html/rfc7231#section-6.5.14",
        _ => "https://datatracker.ietf.org/doc/html/rfc7231#section-6.6.1",
    };

    let body = ProblemDetails {
        problem_type: problem_type.to_string(),
        title: title.to_string(),
        status: status.as_u16(),
        detail: detail.to_string(),
        errors: None,
    };

    (
        status,
        [(
            header::CONTENT_TYPE,
            "application/problem+json; charset=utf-8",
        )],
        Json(body),
    )
        .into_response()
}
