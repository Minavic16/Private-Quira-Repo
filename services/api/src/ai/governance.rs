//! Provider-neutral AI execution governance.
//!
//! Live provider calls remain disabled until the owner resolves O-006. The
//! governance layer is still useful now: it enforces timeouts, bounded retries,
//! structured-output validation, deterministic fallback, explicit metadata and
//! data minimization/redaction for synthetic or mock workloads.
//!
//! It never logs or returns raw prompts or credentials.

use std::{sync::Arc, time::Duration};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::ai::{AiError, ModelAdapter, orchestrate_task, redact::Redactor};

/// The owner-approved state of AI data handling. External provider execution is
/// deliberately unavailable until O-006 is resolved; no environment variable
/// can enable it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataPolicyState {
    Disabled,
    SyntheticOnly,
}

#[derive(Debug, Clone)]
pub struct AiGovernanceConfig {
    pub data_policy: DataPolicyState,
    pub policy_reference: String,
    pub request_timeout: Duration,
    pub max_attempts: u32,
    pub retry_backoff: Duration,
    pub max_input_chars: usize,
    pub require_structured_output: bool,
}

impl Default for AiGovernanceConfig {
    fn default() -> Self {
        Self {
            data_policy: DataPolicyState::Disabled,
            policy_reference: "O-006-unresolved".to_owned(),
            request_timeout: Duration::from_secs(30),
            max_attempts: 2,
            retry_backoff: Duration::from_millis(100),
            max_input_chars: 20_000,
            require_structured_output: true,
        }
    }
}

impl AiGovernanceConfig {
    /// Synthetic/mock execution is available for tests and evaluation without
    /// an external provider. The caller must still opt in explicitly.
    pub fn synthetic_for_tests() -> Self {
        Self {
            data_policy: DataPolicyState::SyntheticOnly,
            request_timeout: Duration::from_secs(2),
            max_attempts: 2,
            retry_backoff: Duration::from_millis(1),
            ..Self::default()
        }
    }

    pub fn ensure_allowed(&self) -> Result<(), AiError> {
        match self.data_policy {
            DataPolicyState::Disabled => Err(AiError::DataPolicy(
                "AI execution is disabled; O-006 data handling has not been approved".to_owned(),
            )),
            DataPolicyState::SyntheticOnly => Ok(()),
        }
    }

    fn validate(&self) -> Result<(), AiError> {
        if self.max_attempts == 0 || self.max_attempts > 5 {
            return Err(AiError::Configuration(
                "max_attempts must be between 1 and 5".to_owned(),
            ));
        }
        if self.max_input_chars == 0 {
            return Err(AiError::Configuration(
                "max_input_chars must be positive".to_owned(),
            ));
        }
        if self.request_timeout.is_zero() {
            return Err(AiError::Configuration(
                "request_timeout must be positive".to_owned(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct GovernedAiResult {
    pub output: Value,
    pub metadata: AiExecutionMetadata,
}

#[derive(Debug, Clone, Serialize)]
pub struct AiExecutionMetadata {
    pub provider: String,
    pub model: String,
    pub attempts: u32,
    pub fallback_used: bool,
    pub timed_out: bool,
    pub redacted: bool,
    pub data_policy: DataPolicyState,
    pub policy_reference: String,
    pub timeout_ms: u64,
}

pub struct GovernedAiService {
    adapter: Arc<dyn ModelAdapter>,
    fallback: Option<Arc<dyn ModelAdapter>>,
    config: AiGovernanceConfig,
    redactor: Redactor,
}

impl GovernedAiService {
    pub fn new(adapter: Arc<dyn ModelAdapter>, config: AiGovernanceConfig) -> Self {
        Self {
            adapter,
            fallback: None,
            config,
            redactor: Redactor::from_env(),
        }
    }

    pub fn with_fallback(mut self, fallback: Arc<dyn ModelAdapter>) -> Self {
        self.fallback = Some(fallback);
        self
    }

    pub fn with_redactor(mut self, redactor: Redactor) -> Self {
        self.redactor = redactor;
        self
    }

    pub async fn execute(
        &self,
        task: &str,
        contract_version: &str,
        input: &Value,
    ) -> Result<GovernedAiResult, AiError> {
        self.config.ensure_allowed()?;
        self.config.validate()?;
        let minimized = minimize_input(input, self.config.max_input_chars, &self.redactor)?;

        let mut last_error = None;
        for attempt in 1..=self.config.max_attempts {
            match tokio::time::timeout(
                self.config.request_timeout,
                orchestrate_task(self.adapter.as_ref(), task, contract_version, &minimized),
            )
            .await
            {
                Ok(Ok(output)) => {
                    let output = self.finalize(output, task, contract_version)?;
                    return Ok(GovernedAiResult {
                        output,
                        metadata: AiExecutionMetadata {
                            provider: self.adapter.provider().to_owned(),
                            model: self.adapter.model().to_owned(),
                            attempts: attempt,
                            fallback_used: false,
                            timed_out: false,
                            redacted: true,
                            data_policy: self.config.data_policy,
                            policy_reference: self.config.policy_reference.clone(),
                            timeout_ms: self.config.request_timeout.as_millis() as u64,
                        },
                    });
                }
                Ok(Err(error)) => {
                    let retryable = is_retryable(&error);
                    last_error = Some(error);
                    if !retryable || attempt == self.config.max_attempts {
                        break;
                    }
                }
                Err(_) => {
                    last_error = Some(AiError::Execution(format!(
                        "AI request timed out after {} ms",
                        self.config.request_timeout.as_millis()
                    )));
                    if attempt == self.config.max_attempts {
                        break;
                    }
                }
            }
            tokio::time::sleep(self.config.retry_backoff).await;
        }

        if let Some(fallback) = &self.fallback {
            match tokio::time::timeout(
                self.config.request_timeout,
                orchestrate_task(fallback.as_ref(), task, contract_version, &minimized),
            )
            .await
            {
                Ok(Ok(output)) => {
                    let output = self.finalize(output, task, contract_version)?;
                    return Ok(GovernedAiResult {
                        output,
                        metadata: AiExecutionMetadata {
                            provider: fallback.provider().to_owned(),
                            model: fallback.model().to_owned(),
                            attempts: self.config.max_attempts,
                            fallback_used: true,
                            timed_out: false,
                            redacted: true,
                            data_policy: self.config.data_policy,
                            policy_reference: self.config.policy_reference.clone(),
                            timeout_ms: self.config.request_timeout.as_millis() as u64,
                        },
                    });
                }
                Ok(Err(error)) => last_error = Some(error),
                Err(_) => {
                    last_error = Some(AiError::Execution(format!(
                        "fallback AI request timed out after {} ms",
                        self.config.request_timeout.as_millis()
                    )));
                }
            }
        }

        Err(last_error.unwrap_or_else(|| {
            AiError::Execution("AI execution failed without an error record".to_owned())
        }))
    }

    fn finalize(
        &self,
        mut output: Value,
        task: &str,
        contract_version: &str,
    ) -> Result<Value, AiError> {
        if self.config.require_structured_output {
            let text = output
                .get("text")
                .and_then(Value::as_str)
                .ok_or_else(|| AiError::Contract("AI response has no text".to_owned()))?;
            let parsed: Value = serde_json::from_str(text).map_err(|error| {
                AiError::Contract(format!("AI response is not valid structured JSON: {error}"))
            })?;
            if !parsed.is_object() {
                return Err(AiError::Contract(
                    "AI structured output must be a JSON object".to_owned(),
                ));
            }
            if let Some(object) = output.as_object_mut() {
                object.insert("structured_output".to_owned(), parsed);
            }
        }
        if let Some(object) = output.as_object_mut() {
            object.insert("task".to_owned(), Value::String(task.to_owned()));
            object.insert(
                "contract_version".to_owned(),
                Value::String(contract_version.to_owned()),
            );
        }
        Ok(output)
    }
}

fn is_retryable(error: &AiError) -> bool {
    matches!(error, AiError::Adapter(adapter) if adapter.retryable)
}

/// Retain only fields needed to execute a model task. Explicit learner
/// identifiers are rejected rather than silently forwarded. Every retained
/// string is passed through the secret/token redactor.
fn minimize_input(input: &Value, max_chars: usize, redactor: &Redactor) -> Result<Value, AiError> {
    let object = input
        .as_object()
        .ok_or_else(|| AiError::InvalidInput("AI input must be a JSON object".to_owned()))?;
    reject_identifiers(input)?;
    let mut minimized = Map::new();
    for key in ["prompt", "history", "max_tokens"] {
        if let Some(value) = object.get(key) {
            minimized.insert(key.to_owned(), value.clone());
        }
    }
    if !minimized.contains_key("prompt") {
        return Err(AiError::InvalidInput(
            "AI input.prompt is required".to_owned(),
        ));
    }
    let mut minimized = Value::Object(minimized);
    redactor.redact_json(&mut minimized);
    let serialized = serde_json::to_string(&minimized)?;
    if serialized.chars().count() > max_chars {
        return Err(AiError::DataPolicy(format!(
            "minimized AI input exceeds {max_chars} characters"
        )));
    }
    Ok(minimized)
}

fn reject_identifiers(value: &Value) -> Result<(), AiError> {
    match value {
        Value::Object(map) => {
            for (key, entry) in map {
                let key_lower = key.to_ascii_lowercase();
                if matches!(
                    key_lower.as_str(),
                    "learner_id"
                        | "account_id"
                        | "session_id"
                        | "email"
                        | "display_name"
                        | "password"
                        | "phone"
                ) {
                    return Err(AiError::DataPolicy(format!(
                        "field {key} is not permitted in AI input"
                    )));
                }
                reject_identifiers(entry)?;
            }
        }
        Value::Array(items) => {
            for item in items {
                reject_identifiers(item)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
    };

    use super::*;
    use crate::ai::{
        AdapterCapabilities, AdapterError, AdapterErrorKind, AdapterRequest, AdapterRequestConfig,
        AdapterResponse, MockAdapter, TokenUsage,
    };

    struct FlakyAdapter {
        failures: AtomicU32,
        fail_times: u32,
        response: String,
    }

    #[async_trait::async_trait]
    impl ModelAdapter for FlakyAdapter {
        fn provider(&self) -> &'static str {
            "flaky"
        }

        fn model(&self) -> &'static str {
            "flaky-v1"
        }

        fn capabilities(&self) -> AdapterCapabilities {
            AdapterCapabilities {
                structured_outputs: true,
                confidence: true,
                ..AdapterCapabilities::default()
            }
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

        async fn parse_response(
            &self,
            raw: &str,
        ) -> Result<AdapterResponse, (AiError, AdapterError)> {
            Ok(AdapterResponse::new(
                raw.to_owned(),
                TokenUsage::new(10, 5),
                "2026-12-02T10:00:00Z".to_owned(),
            ))
        }

        async fn execute(
            &self,
            _request: &AdapterRequest,
        ) -> Result<AdapterResponse, (AiError, AdapterError)> {
            let attempt = self.failures.fetch_add(1, Ordering::SeqCst);
            if attempt < self.fail_times {
                return Err((
                    AiError::Adapter(AdapterError::new(
                        AdapterErrorKind::RateLimited,
                        "synthetic rate limit",
                    )),
                    AdapterError::new(AdapterErrorKind::RateLimited, "synthetic rate limit"),
                ));
            }
            self.parse_response(&self.response).await
        }

        fn estimate_cost(&self, _usage: TokenUsage) -> Option<f64> {
            None
        }
    }

    fn structured_adapter() -> Arc<dyn ModelAdapter> {
        Arc::new(MockAdapter {
            returns_structured: true,
            supports_confidence: true,
            structured_payload: Some(serde_json::json!({"interpretation": "synthetic"})),
            response_text: "{\"interpretation\":\"synthetic\"}".to_owned(),
            ..MockAdapter::default()
        })
    }

    #[tokio::test]
    async fn disabled_ai_fails_closed() {
        let service = GovernedAiService::new(structured_adapter(), AiGovernanceConfig::default());
        let error = service
            .execute(
                "interpret",
                "quira.ai.interpretation.v1",
                &serde_json::json!({"prompt": "synthetic"}),
            )
            .await
            .expect_err("disabled AI must fail");
        assert!(matches!(error, AiError::DataPolicy(_)));
    }

    #[test]
    fn learner_identifiers_and_secrets_are_removed_or_rejected() {
        let redactor = Redactor::new(vec!["sk-synthetic-secret-value".to_owned()]);
        let error = minimize_input(
            &serde_json::json!({
                "prompt": "synthetic prompt",
                "learner_id": "01920000-0000-7000-8000-000000000099"
            }),
            1_000,
            &redactor,
        )
        .expect_err("identifier must be rejected");
        assert!(matches!(error, AiError::DataPolicy(_)));

        let minimized = minimize_input(
            &serde_json::json!({
                "prompt": "authorization: Bearer sk-synthetic-secret-value",
                "history": []
            }),
            1_000,
            &redactor,
        )
        .expect("minimized");
        assert!(!minimized.to_string().contains("sk-synthetic-secret-value"));
        assert!(!minimized.to_string().contains("learner"));
    }

    #[tokio::test]
    async fn retries_are_bounded_and_metadata_is_recorded() {
        let adapter = Arc::new(FlakyAdapter {
            failures: AtomicU32::new(0),
            fail_times: 1,
            response: "{\"interpretation\":\"synthetic\"}".to_owned(),
        });
        let service = GovernedAiService::new(adapter, AiGovernanceConfig::synthetic_for_tests());
        let result = service
            .execute(
                "interpret",
                "quira.ai.interpretation.v1",
                &serde_json::json!({"prompt": "synthetic prompt"}),
            )
            .await
            .expect("retry succeeds");
        assert_eq!(result.metadata.attempts, 2);
        assert!(!result.metadata.fallback_used);
        assert_eq!(result.metadata.provider, "flaky");
        assert_eq!(
            result.output["structured_output"]["interpretation"],
            "synthetic"
        );
    }

    #[tokio::test]
    async fn fallback_is_used_after_primary_exhaustion() {
        let primary = Arc::new(FlakyAdapter {
            failures: AtomicU32::new(0),
            fail_times: 10,
            response: "{\"interpretation\":\"never\"}".to_owned(),
        });
        let service = GovernedAiService::new(
            primary,
            AiGovernanceConfig {
                max_attempts: 1,
                ..AiGovernanceConfig::synthetic_for_tests()
            },
        )
        .with_fallback(structured_adapter());
        let result = service
            .execute(
                "interpret",
                "quira.ai.interpretation.v1",
                &serde_json::json!({"prompt": "synthetic prompt"}),
            )
            .await
            .expect("fallback succeeds");
        assert!(result.metadata.fallback_used);
        assert_eq!(result.metadata.provider, "mock");
    }

    #[tokio::test]
    async fn invalid_structured_output_is_rejected() {
        let adapter = Arc::new(MockAdapter {
            returns_structured: true,
            supports_confidence: true,
            structured_payload: Some(serde_json::json!("not an object")),
            response_text: "\"not an object\"".to_owned(),
            ..MockAdapter::default()
        });
        let service = GovernedAiService::new(adapter, AiGovernanceConfig::synthetic_for_tests());
        let error = service
            .execute(
                "interpret",
                "quira.ai.interpretation.v1",
                &serde_json::json!({"prompt": "synthetic prompt"}),
            )
            .await
            .expect_err("non-object structured output must fail");
        assert!(matches!(error, AiError::Contract(_)));
    }
}
