use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use utoipa::ToSchema;

/// Mirrors `UnpakCbt.Common.Domain.ErrorType` integer serialization (0..4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, ToSchema)]
#[repr(u8)]
pub enum ErrorType {
    Failure = 0,
    Validation = 1,
    Problem = 2,
    NotFound = 3,
    Conflict = 4,
}

impl Serialize for ErrorType {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_u8(*self as u8)
    }
}

impl<'de> Deserialize<'de> for ErrorType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let value = u8::deserialize(deserializer)?;
        match value {
            0 => Ok(Self::Failure),
            1 => Ok(Self::Validation),
            2 => Ok(Self::Problem),
            3 => Ok(Self::NotFound),
            4 => Ok(Self::Conflict),
            other => Err(serde::de::Error::custom(format!(
                "invalid ErrorType discriminant: {other}"
            ))),
        }
    }
}

/// Domain error value object matching C# `Error` and `ValidationError`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct Error {
    pub code: String,
    pub description: String,
    #[serde(rename = "type")]
    pub error_type: ErrorType,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(no_recursion)]
    pub errors: Option<Vec<Error>>,
}

impl Error {
    pub fn new(
        code: impl Into<String>,
        description: impl Into<String>,
        error_type: ErrorType,
    ) -> Self {
        Self {
            code: code.into(),
            description: description.into(),
            error_type,
            errors: None,
        }
    }

    pub fn failure(code: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(code, description, ErrorType::Failure)
    }

    pub fn not_found(code: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(code, description, ErrorType::NotFound)
    }

    pub fn problem(code: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(code, description, ErrorType::Problem)
    }

    pub fn conflict(code: impl Into<String>, description: impl Into<String>) -> Self {
        Self::new(code, description, ErrorType::Conflict)
    }

    pub fn validation(errors: Vec<Error>) -> Self {
        Self {
            code: "General.Validation".to_string(),
            description: "One or more validation errors occurred".to_string(),
            error_type: ErrorType::Validation,
            errors: Some(errors),
        }
    }

    pub fn null_value() -> Self {
        Self::failure("General.Null", "Null value was provided")
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.description)
    }
}

impl std::error::Error for Error {}

impl From<sqlx::Error> for Error {
    fn from(err: sqlx::Error) -> Self {
        tracing::error!(error = %err, "Database operation failed");
        Self::failure("Database.Error", "An unexpected database error occurred")
    }
}
