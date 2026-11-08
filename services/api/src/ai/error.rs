//! Quira's AI infrastructure errors.
//!
//! These are infrastructure failures, not educational conclusions. A provider
//! error, timeout, malformed payload or contract violation never becomes a
//! learner-facing judgement by itself.

use thiserror::Error;

/// Stable adapter failure taxonomy. The taxonomy is provider-independent so
/// retry, escalation and evaluation can reason about failures consistently.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdapterErrorKind {
    Configuration,
    UnsupportedCapability,
    Authentication,
    Permission,
    RateLimited,
    Timeout,
    Transport,
    ProviderUnavailable,
    InvalidRequest,
    InvalidResponse,
    ContentFiltered,
    ContextLengthExceeded,
    Cancelled,
    Unknown,
}

impl AdapterErrorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Configuration => "configuration",
            Self::UnsupportedCapability => "unsupported_capability",
            Self::Authentication => "authentication",
            Self::Permission => "permission",
            Self::RateLimited => "rate_limited",
            Self::Timeout => "timeout",
            Self::Transport => "transport",
            Self::ProviderUnavailable => "provider_unavailable",
            Self::InvalidRequest => "invalid_request",
            Self::InvalidResponse => "invalid_response",
            Self::ContentFiltered => "content_filtered",
            Self::ContextLengthExceeded => "context_length_exceeded",
            Self::Cancelled => "cancelled",
            Self::Unknown => "unknown",
        }
    }

    /// Whether this class of failure can reasonably be retried against the
    /// same model. Contract and authentication failures are deliberately not
    /// retried blindly.
    pub fn is_retryable(self) -> bool {
        matches!(
            self,
            Self::RateLimited
                | Self::Timeout
                | Self::Transport
                | Self::ProviderUnavailable
                | Self::Unknown
        )
    }

    /// Whether the failure suggests a model/provider limitation that a
    /// different, stronger or differently-configured model might avoid.
    pub fn may_benefit_from_escalation(self) -> bool {
        matches!(
            self,
            Self::UnsupportedCapability
                | Self::InvalidResponse
                | Self::ContentFiltered
                | Self::ContextLengthExceeded
        )
    }
}

impl std::fmt::Display for AdapterErrorKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// The primary AI infrastructure error, wrapping adapter failures and
/// providing a taxonomy that works across provider adapters.
#[derive(Debug, Error)]
pub enum AiError {
    #[error("AI configuration error: {0}")]
    Configuration(String),

    #[error("unknown model: {0}")]
    UnknownModel(String),

    #[error("unsupported capability: {0}")]
    UnsupportedCapability(String),

    #[error("invalid AI input: {0}")]
    InvalidInput(String),

    #[error("contract validation failed: {0}")]
    Contract(String),

    #[error(transparent)]
    Adapter(#[from] AdapterError),

    #[error("AI execution failed: {0}")]
    Execution(String),

    #[error("execution budget exceeded: {0}")]
    BudgetExceeded(String),

    #[error("AI storage error: {0}")]
    Storage(String),

    #[error("data-handling policy violation: {0}")]
    DataPolicy(String),

    #[error("experiment error: {0}")]
    Experiment(String),

    #[error("dataset error: {0}")]
    Dataset(String),

    #[error("prompt error: {0}")]
    Prompt(String),

    #[error("agent error: {0}")]
    Agent(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

/// An adapter-level error combining a failure kind, a descriptive message and
/// operational metadata useful for retry and escalation decisions.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("adapter {kind}: {message}")]
pub struct AdapterError {
    pub kind: AdapterErrorKind,
    pub message: String,
    pub retryable: bool,
    pub retry_after_ms: Option<u64>,
    pub provider_code: Option<String>,
    pub http_status: Option<u16>,
}

impl AdapterError {
    pub fn new(kind: AdapterErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            retryable: kind.is_retryable(),
            retry_after_ms: None,
            provider_code: None,
            http_status: None,
        }
    }

    pub fn with_retryable(mut self, retryable: bool) -> Self {
        self.retryable = retryable;
        self
    }

    pub fn with_retry_after_ms(mut self, retry_after_ms: u64) -> Self {
        self.retry_after_ms = Some(retry_after_ms);
        self
    }

    pub fn with_provider_code(mut self, code: impl Into<String>) -> Self {
        self.provider_code = Some(code.into());
        self
    }

    pub fn with_http_status(mut self, status: u16) -> Self {
        self.http_status = Some(status);
        self
    }

    pub fn timeout(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::Timeout, message)
    }

    pub fn invalid_response(message: impl Into<String>) -> Self {
        Self::new(AdapterErrorKind::InvalidResponse, message)
    }
}
