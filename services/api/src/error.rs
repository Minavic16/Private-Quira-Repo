use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;

use crate::{db::DbError, repository::RepositoryError};

/// Errors that can cross the HTTP boundary. Internal details are logged, never
/// returned to the client. Problem Details bodies use stable machine-readable
/// codes so clients do not parse human-facing prose.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    /// The requested route does not exist.
    #[error("endpoint not found")]
    NotFound,
    /// A known resource was requested but does not exist.
    #[error("{resource} not found")]
    ResourceNotFound { resource: &'static str },
    /// The request shape is wrong: malformed identifier, unsupported method.
    #[error("invalid request: {field}: {reason}")]
    InvalidRequest { field: &'static str, reason: String },
    /// Well-formed input violated a domain rule.
    #[error("validation failed: {field}: {reason}")]
    Validation { field: &'static str, reason: String },
    #[error("service is not ready")]
    Unavailable,
    #[error("database operation failed")]
    Database(#[from] DbError),
    #[error("repository operation failed")]
    Repository(#[from] RepositoryError),
}

impl ApiError {
    pub fn invalid_request(field: &'static str, reason: impl Into<String>) -> Self {
        Self::InvalidRequest {
            field,
            reason: reason.into(),
        }
    }

    pub fn validation(field: &'static str, reason: impl Into<String>) -> Self {
        Self::Validation {
            field,
            reason: reason.into(),
        }
    }
}

#[derive(Debug, Serialize)]
struct ProblemDetails {
    #[serde(rename = "type")]
    type_uri: &'static str,
    title: &'static str,
    status: u16,
    detail: String,
    code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    field: Option<&'static str>,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, title, detail, field) = match self {
            Self::NotFound => (
                StatusCode::NOT_FOUND,
                "not_found".to_owned(),
                "Not found",
                "The requested endpoint does not exist.".to_owned(),
                None,
            ),
            Self::ResourceNotFound { resource } => (
                StatusCode::NOT_FOUND,
                format!("{resource}_not_found"),
                "Not found",
                format!("The requested {resource} does not exist."),
                None,
            ),
            Self::InvalidRequest { field, reason } => (
                StatusCode::BAD_REQUEST,
                "invalid_request".to_owned(),
                "Invalid request",
                reason,
                Some(field),
            ),
            Self::Validation { field, reason } => (
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation_failed".to_owned(),
                "Validation failed",
                reason,
                Some(field),
            ),
            Self::Unavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "service_unavailable".to_owned(),
                "Service unavailable",
                "The service is not ready to handle this request.".to_owned(),
                None,
            ),
            Self::Database(error) => {
                tracing::error!(error = %error, "database operation failed");
                internal_error()
            }
            Self::Repository(error) => {
                if matches!(error, RepositoryError::Unavailable) {
                    (
                        StatusCode::SERVICE_UNAVAILABLE,
                        "service_unavailable".to_owned(),
                        "Service unavailable",
                        "The service is not ready to handle this request.".to_owned(),
                        None,
                    )
                } else {
                    tracing::error!(error = %error, "repository operation failed");
                    internal_error()
                }
            }
        };

        let problem = ProblemDetails {
            // RFC 9457 permits about:blank when no specific problem type is
            // published. The stable machine-readable code is in `code`.
            type_uri: "about:blank",
            title,
            status: status.as_u16(),
            detail,
            code,
            field,
        };

        let mut response = Json(problem).into_response();
        *response.status_mut() = status;
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            header::HeaderValue::from_static("application/problem+json"),
        );
        response
    }
}

fn internal_error() -> (
    StatusCode,
    String,
    &'static str,
    String,
    Option<&'static str>,
) {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "internal_error".to_owned(),
        "Internal server error",
        "An unexpected error occurred.".to_owned(),
        None,
    )
}
