use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;

use crate::{auth::AuthError, db::DbError, learning::LearningError, repository::RepositoryError};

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
    #[error("authentication required")]
    Unauthenticated,
    #[error("not permitted")]
    Forbidden,
    #[error("conflict: {message}")]
    Conflict { message: String },
    #[error("invalid reset token")]
    InvalidResetToken,
    #[error("rate limit exceeded")]
    RateLimited { retry_after_seconds: i64 },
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
        let retry_after = match &self {
            Self::RateLimited {
                retry_after_seconds,
            } => Some(*retry_after_seconds),
            _ => None,
        };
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
            Self::Unauthenticated => (
                StatusCode::UNAUTHORIZED,
                "unauthenticated".to_owned(),
                "Authentication required",
                "A valid session is required to access this resource.".to_owned(),
                None,
            ),
            Self::Forbidden => (
                StatusCode::FORBIDDEN,
                "forbidden".to_owned(),
                "Forbidden",
                "This session is not permitted to perform that action.".to_owned(),
                None,
            ),
            Self::Conflict { message } => (
                StatusCode::CONFLICT,
                "conflict".to_owned(),
                "Conflict",
                message,
                None,
            ),
            Self::InvalidResetToken => (
                StatusCode::BAD_REQUEST,
                "invalid_reset_token".to_owned(),
                "Invalid reset token",
                "The reset token is invalid, expired or already used.".to_owned(),
                None,
            ),
            Self::RateLimited {
                retry_after_seconds,
            } => (
                StatusCode::TOO_MANY_REQUESTS,
                "too_many_requests".to_owned(),
                "Too many requests",
                format!("Retry after {retry_after_seconds} seconds."),
                None,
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
        if let Some(seconds) = retry_after {
            if let Ok(value) = header::HeaderValue::from_str(&seconds.max(1).to_string()) {
                response.headers_mut().insert(header::RETRY_AFTER, value);
            }
        }
        if status == StatusCode::UNAUTHORIZED {
            response.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                header::HeaderValue::from_static("Bearer"),
            );
        }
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

impl From<LearningError> for ApiError {
    fn from(error: LearningError) -> Self {
        match error {
            LearningError::SessionNotFound => Self::ResourceNotFound {
                resource: "lesson_session",
            },
            LearningError::StepNotFound(_) => Self::ResourceNotFound {
                resource: "lesson_step",
            },
            LearningError::Forbidden => Self::Forbidden,
            LearningError::Invalid { field, reason } => Self::Validation { field, reason },
            LearningError::Conflict(message) => Self::Conflict { message },
            LearningError::NotActive => Self::Conflict {
                message: "The lesson session is not active.".to_owned(),
            },
            LearningError::StepNotReady(_) => Self::Conflict {
                message: "The lesson step is not ready for that action.".to_owned(),
            },
            LearningError::ContentUnavailable(message) => Self::Conflict { message },
            LearningError::AnswerKeyUnavailable => Self::Conflict {
                message: "The pinned lesson question is incomplete.".to_owned(),
            },
            LearningError::Unavailable(message) => {
                tracing::error!(error = %message, "learning store unavailable");
                Self::Unavailable
            }
            LearningError::Content(error) => Self::from(error),
            LearningError::Storage(message) => {
                tracing::error!(error = %message, "learning store operation failed");
                Self::Conflict {
                    message: "The lesson could not be updated.".to_owned(),
                }
            }
        }
    }
}

impl From<crate::content::ContentError> for ApiError {
    fn from(error: crate::content::ContentError) -> Self {
        use crate::content::ContentError;
        match error {
            ContentError::NotFound { .. } => Self::ResourceNotFound {
                resource: "content_package",
            },
            ContentError::Invalid(message) => Self::Validation {
                field: "content",
                reason: message,
            },
            ContentError::Conflict(message) => Self::Conflict { message },
            ContentError::Incomplete(message) => Self::Conflict { message },
            ContentError::Unauthorized { .. } => Self::Forbidden,
            ContentError::Repository(message) => {
                tracing::error!(error = %message, "content repository failed");
                Self::Unavailable
            }
            ContentError::Lifecycle(message) => Self::Conflict { message },
            ContentError::ValidationFailed { errors } => Self::Validation {
                field: "content",
                reason: format!("content validation failed with {errors} error(s)"),
            },
            ContentError::HashMismatch { .. } => Self::Conflict {
                message: "Content hash mismatch.".to_owned(),
            },
        }
    }
}

impl From<AuthError> for ApiError {
    fn from(error: AuthError) -> Self {
        match error {
            AuthError::InvalidCredentials => Self::Unauthenticated,
            AuthError::Unauthenticated => Self::Unauthenticated,
            AuthError::Forbidden => Self::Forbidden,
            AuthError::InvalidResetToken => Self::InvalidResetToken,
            AuthError::Validation { field, reason } => Self::Validation { field, reason },
            AuthError::Conflict(message) => Self::Conflict {
                message: message.to_owned(),
            },
            AuthError::RateLimited {
                retry_after_seconds,
            } => Self::RateLimited {
                retry_after_seconds,
            },
            AuthError::Unavailable => Self::Unavailable,
            AuthError::Internal(message) => {
                tracing::error!(error = %message, "authentication operation failed");
                Self::Unavailable
            }
        }
    }
}
