//! Model adapter interface and mock provider.
//!
//! This module defines the common adapter contract that all provider integrations
//! must satisfy. Provider-specific code (HTTP details, authentication, request
//! building, response parsing) stays inside concrete adapter implementations.
//! Educational contracts and domain invariants remain provider-independent.

use serde::{Deserialize, Serialize};
use std::time::Duration;

use crate::ai::{AdapterError, AiError, TokenUsage};

/// The common interface every model adapter must satisfy.
///
/// Educational domain contracts and evaluation criteria must not depend on a
/// particular provider's request/response format. They depend only on this
/// trait's methods and the shared types it produces/consumes.
#[async_trait::async_trait]
pub trait ModelAdapter: Send + Sync + 'static {
    /// Provider identity, used in provenance records so consumers know which
    /// model generated the output.
    fn provider(&self) -> &'static str;

    /// Model identifier as configured for this adapter.
    fn model(&self) -> &'static str;

    /// Capability metadata. The harness and orchestration use these fields to
    /// decide whether a model is appropriate for a task. Implementations should
    /// only expose capabilities the model actually supports; do not advertise
    /// features that would mislead the router.
    fn capabilities(&self) -> AdapterCapabilities;

    /// Construct a chat-completion request from a prompt and optional
    /// conversation history. The caller guarantees the prompt and history are
    /// valid; the adapter is responsible for converting them into the
    /// provider's request format.
    async fn build_request(
        &self,
        prompt: &str,
        history: &[(&str, Option<&str>)],
        temperature: Option<f32>,
        max_tokens: u32,
    ) -> Result<AdapterRequest, AiError>;

    /// Parse the provider's raw response into a structured output. The result
    /// contains the generated text and token usage. The adapter is also
    /// responsible for translating provider-specific errors into quiet
    /// infrastructure errors (AdapterError / AiError) rather than propagating
    /// provider HTTP details.
    async fn parse_response(&self, raw: &str) -> Result<AdapterResponse, (AiError, AdapterError)>;

    /// Execute a request against the provider. An adapter supplies its own
    /// provider transport and translates provider-specific failures into the
    /// shared error taxonomy.
    async fn execute(
        &self,
        request: &AdapterRequest,
    ) -> Result<AdapterResponse, (AiError, AdapterError)>;

    /// Estimated cost for a given token usage, derived from the pricing the
    /// adapter was configured with. Returns `None` if pricing is unknown.
    fn estimate_cost(&self, usage: TokenUsage) -> Option<f64>;

    /// Optional: classify whether a failure is retryable. The default uses
    /// `is_retryable()` on AdapterErrorKind, but some providers classify
    /// differently.
    fn is_retryable_error(&self, error: &AiError) -> bool {
        match error {
            AiError::Adapter(e) => e.retryable,
            _ => false,
        }
    }

    /// Optional timeout for requests. Defaults to 60 seconds if not set.
    fn request_timeout(&self) -> Duration {
        Duration::from_secs(60)
    }
}

/// Provider capability metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdapterCapabilities {
    /// The model supports structured outputs conforming to a JSON schema.
    pub structured_outputs: bool,

    /// The model supports tool/function calling.
    pub tool_calling: bool,

    /// The model supports streaming output.
    pub streaming: bool,

    /// Maximum context window in tokens.
    pub max_context_tokens: u32,

    /// Maximum output tokens in a single request.
    pub max_output_tokens: u32,

    /// The model can return confidence scores with its responses.
    pub confidence: bool,

    /// The model can emit a thinking/chain-of-thought trace.
    pub thinking_trace: bool,
}

impl Default for AdapterCapabilities {
    fn default() -> Self {
        Self {
            structured_outputs: false,
            tool_calling: false,
            streaming: false,
            max_context_tokens: 1_000_000,
            max_output_tokens: 8192,
            confidence: false,
            thinking_trace: false,
        }
    }
}

/// A request prepared for a model provider.
#[derive(Debug, Clone)]
pub struct AdapterRequest {
    /// Raw prompt text (may include system instructions and conversation
    /// history condensed into the provider's expected format).
    pub prompt: String,

    /// Optional model-specific configuration.
    pub config: AdapterRequestConfig,
}

/// Configuration for a single request.
#[derive(Debug, Clone, Default)]
pub struct AdapterRequestConfig {
    /// Temperature in [0, 1]. Higher = more creative/ stochastic output.
    pub temperature: Option<f32>,

    /// Maximum tokens to generate. The provider may truncate if exceeded.
    pub max_tokens: Option<u32>,

    /// Optional top-p or nucleus sampling parameter.
    pub top_p: Option<f32>,

    /// Optional frequency/presence penalty.
    pub penalty: Option<f32>,

    /// Provider-specific flags. Any key not recognised by the common
    /// infrastructure passes through as-is.
    pub extra: serde_json::Value,
}

/// The structured response returned after calling a model.
#[derive(Debug, Clone)]
pub struct AdapterResponse {
    /// The generated text content.
    pub text: String,

    /// Token usage for this request.
    pub usage: TokenUsage,

    /// Finished-at timestamp (RFC 3339 UTC). Set by the caller if the model
    /// does not include one; infrastructure always records it.
    pub finished_at: String,

    /// Model-specific finish reason (e.g. "stop", "length", "tool_calls").
    pub finish_reason: Option<String>,
}

impl AdapterResponse {
    /// Construct a response with the given text and token usage. The caller
    /// must set `finished_at` after the request completes.
    pub fn new(text: String, usage: TokenUsage, finished_at: String) -> Self {
        Self {
            text,
            usage,
            finished_at,
            finish_reason: None,
        }
    }
}

/// Mock adapter for testing and CI. It never contacts an external provider.
///
/// Useful for deterministic adapter tests, contract validation and CI
/// pipelines where paid API calls are not feasible.
#[derive(Debug, Clone)]
pub struct MockAdapter {
    /// Text to return as the model's response.
    pub response_text: String,

    /// Token usage to report.
    pub usage: TokenUsage,

    /// Finished-at timestamp (always the current RFC 3339 UTC time when
    /// `execute` is called, unless overridden).
    pub fixed_finished_at: Option<String>,

    /// Should the mock return a structured-output-capable payload?
    pub returns_structured: bool,

    /// Should the mock advertise confidence support?
    pub supports_confidence: bool,

    /// Should the mock advertise tool-calling support?
    pub supports_tool_calling: bool,

    /// If `returns_structured` is true, the JSON payload returned in `text`.
    pub structured_payload: Option<serde_json::Value>,
}

impl Default for MockAdapter {
    fn default() -> Self {
        let now = crate::ai::time::now_rfc3339();
        Self {
            response_text: "{}".to_owned(),
            usage: TokenUsage::new(0, 0),
            fixed_finished_at: Some(now),
            returns_structured: false,
            supports_confidence: false,
            supports_tool_calling: false,
            structured_payload: None,
        }
    }
}

#[async_trait::async_trait]
impl ModelAdapter for MockAdapter {
    fn provider(&self) -> &'static str {
        "mock"
    }

    fn model(&self) -> &'static str {
        "mock-v1"
    }

    fn capabilities(&self) -> AdapterCapabilities {
        let mut caps = AdapterCapabilities::default();
        if self.returns_structured {
            caps.structured_outputs = true;
        }
        caps.confidence = self.supports_confidence;
        caps.tool_calling = self.supports_tool_calling;
        caps
    }

    async fn build_request(
        &self,
        prompt: &str,
        _history: &[(&str, Option<&str>)],
        _temperature: Option<f32>,
        _max_tokens: u32,
    ) -> Result<AdapterRequest, AiError> {
        Ok(AdapterRequest {
            prompt: prompt.to_owned(),
            config: AdapterRequestConfig::default(),
        })
    }

    async fn parse_response(&self, raw: &str) -> Result<AdapterResponse, (AiError, AdapterError)> {
        // The mock always returns a structurally valid response.
        let text = if self.returns_structured && self.structured_payload.is_some() {
            serde_json::to_string(&self.structured_payload).unwrap_or_else(|_| raw.to_owned())
        } else {
            raw.to_owned()
        };
        let usage = if self.usage.total_tokens() > 0 {
            self.usage
        } else {
            TokenUsage::new(100, 50)
        };
        let finished_at = self
            .fixed_finished_at
            .as_ref()
            .cloned()
            .unwrap_or_else(crate::ai::time::now_rfc3339);
        let response = AdapterResponse::new(text, usage, finished_at);
        Ok(response)
    }

    async fn execute(
        &self,
        _request: &AdapterRequest,
    ) -> Result<AdapterResponse, (AiError, AdapterError)> {
        self.parse_response(&self.response_text).await
    }

    fn estimate_cost(&self, _usage: TokenUsage) -> Option<f64> {
        // Mock has no pricing; infrastructure records cost as null if unknown.
        None
    }

    fn request_timeout(&self) -> Duration {
        Duration::from_secs(5)
    }
}

/// Delegate the adapter interface through `Arc` so a governed service can hold
/// a primary and a fallback adapter with different concrete types.
#[async_trait::async_trait]
impl<T: ModelAdapter + ?Sized> ModelAdapter for std::sync::Arc<T> {
    fn provider(&self) -> &'static str {
        (**self).provider()
    }

    fn model(&self) -> &'static str {
        (**self).model()
    }

    fn capabilities(&self) -> AdapterCapabilities {
        (**self).capabilities()
    }

    async fn build_request(
        &self,
        prompt: &str,
        history: &[(&str, Option<&str>)],
        temperature: Option<f32>,
        max_tokens: u32,
    ) -> Result<AdapterRequest, AiError> {
        (**self)
            .build_request(prompt, history, temperature, max_tokens)
            .await
    }

    async fn parse_response(&self, raw: &str) -> Result<AdapterResponse, (AiError, AdapterError)> {
        (**self).parse_response(raw).await
    }

    async fn execute(
        &self,
        request: &AdapterRequest,
    ) -> Result<AdapterResponse, (AiError, AdapterError)> {
        (**self).execute(request).await
    }

    fn estimate_cost(&self, usage: TokenUsage) -> Option<f64> {
        (**self).estimate_cost(usage)
    }

    fn is_retryable_error(&self, error: &AiError) -> bool {
        (**self).is_retryable_error(error)
    }

    fn request_timeout(&self) -> Duration {
        (**self).request_timeout()
    }
}
