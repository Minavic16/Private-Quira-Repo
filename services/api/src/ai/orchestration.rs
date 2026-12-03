//! AI orchestration and model selection.
//!
//! The orchestration component receives a defined AI task, resolves its
//! contract, verifies adapter capabilities, invokes the adapter, validates the
//! structural shape of the output and returns a structured result with
//! provenance and cost metadata.
//!
//! Escalation remains an educational-policy concern and is not implemented
//! here. The module is provider-independent and is not exposed over HTTP.

use std::collections::BTreeMap;
use std::time::Instant;

use serde_json::{Map, Value};

use crate::ai::{AdapterCapabilities, AdapterResponse, AiError, ModelAdapter};
use crate::domain::provenance::Provenance;

/// Execute one AI task through a provider-independent adapter.
///
/// The caller supplies the task description, an optional explicit contract
/// version and a JSON input containing at least `prompt`. The result contains
/// the generated text, token usage, latency, structural validation and, when
/// known, estimated cost. It is a value object, not a learner-facing decision.
pub async fn orchestrate_task<A: ModelAdapter + ?Sized>(
    adapter: &A,
    task: &str,
    contract_version: &str,
    input: &Value,
) -> Result<Value, AiError> {
    let effective_contract = resolve_contract_version(task, contract_version);
    let capabilities = adapter.capabilities();
    verify_capabilities(task, &capabilities, adapter.provider())?;

    let prompt = input
        .get("prompt")
        .and_then(Value::as_str)
        .ok_or_else(|| AiError::InvalidInput("input.prompt must be a string".to_owned()))?;
    let history = parse_history(input)?;
    let history_refs: Vec<(&str, Option<&str>)> = history
        .iter()
        .map(|(role, content)| (role.as_str(), content.as_deref()))
        .collect();
    let max_tokens = input
        .get("max_tokens")
        .and_then(Value::as_u64)
        .unwrap_or(512)
        .min(u64::from(u32::MAX)) as u32;

    let request = adapter
        .build_request(
            prompt,
            &history_refs,
            capabilities.confidence.then_some(0.7),
            max_tokens,
        )
        .await?;

    let started = Instant::now();
    let raw_response = adapter
        .execute(&request)
        .await
        .map_err(|(error, adapter_error)| translate_provider_error(error, adapter_error))?;
    let latency_ms = started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;

    let response = adapter
        .parse_response(&raw_response.text)
        .await
        .map_err(|(error, adapter_error)| translate_provider_error(error, adapter_error))?;

    let validation = validate_against_contract(
        &response,
        &effective_contract,
        adapter.provider(),
        adapter.model(),
    );
    let token_usage = response.usage;
    let estimated_cost = adapter.estimate_cost(token_usage);

    let mut output = Map::new();
    output.insert("text".to_owned(), Value::String(response.text));
    output.insert(
        "usage".to_owned(),
        serde_json::to_value(token_usage).unwrap_or(Value::Null),
    );
    output.insert("latency_ms".to_owned(), Value::from(latency_ms));
    output.insert(
        "validation".to_owned(),
        serde_json::to_value(&validation).unwrap_or(Value::Null),
    );
    if let Some(cost) = estimated_cost {
        output.insert("estimated_cost_usd".to_owned(), Value::from(cost));
    }

    Ok(Value::Object(output))
}

/// Resolve the contract version appropriate for the given task.
///
/// An explicit version wins over keyword inference so a caller can pin a
/// contract without depending on task prose.
fn resolve_contract_version(task: &str, explicit: &str) -> String {
    if !explicit.trim().is_empty() {
        return explicit.to_owned();
    }

    let task_lower = task.to_lowercase();
    if task_lower.contains("interpret") || task_lower.contains("interpretation") {
        return "quira.ai.interpretation.v1".to_owned();
    }
    if task_lower.contains("diagnose") || task_lower.contains("misconception") {
        return "quira.diagnosis.v1".to_owned();
    }
    if task_lower.contains("question") || task_lower.contains("followup") {
        return "quira.assessment.v1".to_owned();
    }
    "quira.domain.v1".to_owned()
}

/// Determine which capabilities are required for a given task type.
fn required_capabilities(task: &str) -> BTreeMap<String, bool> {
    let task_lower = task.to_lowercase();
    let mut required = BTreeMap::new();
    required.insert("structured_outputs".to_owned(), true);
    if task_lower.contains("misconception")
        || task_lower.contains("diagnose")
        || task_lower.contains("interpret")
    {
        required.insert("confidence".to_owned(), true);
    }
    if task_lower.contains("followup") || task_lower.contains("question") {
        required.insert("tool_calling".to_owned(), true);
    }
    required
}

fn verify_capabilities(
    task: &str,
    capabilities: &AdapterCapabilities,
    provider: &str,
) -> Result<(), AiError> {
    for (name, required) in required_capabilities(task) {
        if !required {
            continue;
        }
        let supported = match name.as_str() {
            "structured_outputs" => capabilities.structured_outputs,
            "tool_calling" => capabilities.tool_calling,
            "confidence" => capabilities.confidence,
            _ => false,
        };
        if !supported {
            return Err(AiError::UnsupportedCapability(format!(
                "task '{task}' requires capability '{name}', but adapter '{provider}' does not support it"
            )));
        }
    }
    Ok(())
}

fn parse_history(input: &Value) -> Result<Vec<(String, Option<String>)>, AiError> {
    let Some(history) = input.get("history") else {
        return Ok(Vec::new());
    };
    let entries = history
        .as_array()
        .ok_or_else(|| AiError::InvalidInput("input.history must be an array".to_owned()))?;

    let mut parsed = Vec::with_capacity(entries.len());
    for entry in entries {
        if let Some(pair) = entry.as_array() {
            if pair.len() != 2 {
                return Err(AiError::InvalidInput(
                    "history array entries must be [role, content] pairs".to_owned(),
                ));
            }
            let role = pair[0]
                .as_str()
                .ok_or_else(|| AiError::InvalidInput("history role must be a string".to_owned()))?;
            let content = match &pair[1] {
                Value::Null => None,
                Value::String(value) => Some(value.clone()),
                _ => {
                    return Err(AiError::InvalidInput(
                        "history content must be a string or null".to_owned(),
                    ));
                }
            };
            parsed.push((role.to_owned(), content));
        } else if let Some(object) = entry.as_object() {
            let role = object.get("role").and_then(Value::as_str).ok_or_else(|| {
                AiError::InvalidInput("history object requires a string role".to_owned())
            })?;
            let content = match object.get("content") {
                None | Some(Value::Null) => None,
                Some(Value::String(value)) => Some(value.clone()),
                Some(_) => {
                    return Err(AiError::InvalidInput(
                        "history content must be a string or null".to_owned(),
                    ));
                }
            };
            parsed.push((role.to_owned(), content));
        } else {
            return Err(AiError::InvalidInput(
                "history entries must be objects or [role, content] pairs".to_owned(),
            ));
        }
    }
    Ok(parsed)
}

/// Validate the structural shape of a model response against its contract.
///
/// This is not an educational judgement. A response can satisfy every
/// structural check and still be wrong; educational validation belongs to the
/// domain layer and human review.
fn validate_against_contract(
    response: &AdapterResponse,
    contract_version: &str,
    provider: &str,
    model: &str,
) -> crate::ai::ExperimentValidation {
    let mut warnings = Vec::new();
    let has_text = !response.text.trim().is_empty();
    let has_contract = !contract_version.trim().is_empty();

    if !has_text {
        warnings.push("empty response text".to_owned());
    }
    if !has_contract {
        warnings.push("no contract version specified".to_owned());
    }
    if provider.trim().is_empty() || model.trim().is_empty() {
        warnings.push("provider or model identity is missing".to_owned());
    }

    let provenance = has_contract
        .then(|| {
            Provenance::ai(
                provider.to_owned(),
                model.to_owned(),
                contract_version.to_owned(),
                None,
                crate::ai::time::now_rfc3339(),
            )
            .ok()
        })
        .flatten();

    crate::ai::ExperimentValidation {
        contract_passed: has_text && has_contract,
        contract_adherence: has_contract,
        provenance,
        warnings,
    }
}

/// Translate a provider-level error into Quira infrastructure errors.
fn translate_provider_error(error: AiError, adapter_error: crate::ai::AdapterError) -> AiError {
    if adapter_error.http_status == Some(429) {
        AiError::BudgetExceeded("rate limit exceeded during provider call".to_owned())
    } else if adapter_error.kind == crate::ai::AdapterErrorKind::ContextLengthExceeded {
        AiError::InvalidInput("response exceeds model context window".to_owned())
    } else {
        match error {
            AiError::Adapter(_) => AiError::Adapter(adapter_error),
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::{MockAdapter, TokenUsage};

    #[test]
    fn resolve_contract_version_interpretation() {
        let version = resolve_contract_version("interpret student response", "");
        assert_eq!(version, "quira.ai.interpretation.v1");
    }

    #[test]
    fn resolve_contract_version_default() {
        let version = resolve_contract_version("some task", "");
        assert_eq!(version, "quira.domain.v1");
    }

    #[test]
    fn explicit_contract_version_wins() {
        let version = resolve_contract_version("diagnose misconception", "quira.custom.v1");
        assert_eq!(version, "quira.custom.v1");
    }

    #[test]
    fn required_capabilities_for_interpretation() {
        let caps = required_capabilities("interpret student response");
        assert!(caps["structured_outputs"]);
        assert!(caps["confidence"]);
    }

    #[test]
    fn required_capabilities_for_followup() {
        let caps = required_capabilities("propose follow-up question");
        assert!(caps["structured_outputs"]);
        assert!(caps["tool_calling"]);
    }

    #[test]
    fn validate_against_contract_creates_struct() {
        let response = AdapterResponse::new(
            "Sample text".to_owned(),
            TokenUsage::new(50, 25),
            "2026-10-30T12:00:00Z".to_owned(),
        );
        let validation =
            validate_against_contract(&response, "quira.ai.interpretation.v1", "mock", "mock-v1");
        assert!(validation.contract_passed);
        assert!(validation.contract_adherence);
        assert!(validation.provenance.is_some());
    }

    #[test]
    fn missing_contract_and_text_are_not_a_pass() {
        let response = AdapterResponse::new(
            String::new(),
            TokenUsage::new(0, 0),
            "2026-10-30T12:00:00Z".to_owned(),
        );
        let validation = validate_against_contract(&response, "", "mock", "mock-v1");
        assert!(!validation.contract_passed);
        assert!(!validation.contract_adherence);
        assert_eq!(validation.warnings.len(), 2);
    }

    #[tokio::test]
    async fn mock_orchestration_never_contacts_a_provider() {
        let adapter = MockAdapter {
            returns_structured: true,
            supports_confidence: true,
            response_text: r#"{"interpretation":"insufficient_evidence"}"#.to_owned(),
            usage: TokenUsage::new(12, 6),
            ..MockAdapter::default()
        };

        let output = orchestrate_task(
            &adapter,
            "interpret student response",
            "",
            &serde_json::json!({"prompt": "A learner answered 2 + 2 = 5.", "max_tokens": 64}),
        )
        .await
        .expect("mock orchestration");

        assert_eq!(
            output["text"],
            r#"{"interpretation":"insufficient_evidence"}"#
        );
        assert_eq!(output["validation"]["contract_passed"], true);
        assert_eq!(output["usage"]["input_tokens"], 12);
        assert!(output.get("estimated_cost_usd").is_none());
    }

    #[tokio::test]
    async fn capability_failure_is_explicit() {
        let adapter = MockAdapter {
            returns_structured: true,
            ..MockAdapter::default()
        };

        let error = orchestrate_task(
            &adapter,
            "propose follow-up question",
            "",
            &serde_json::json!({"prompt": "fixture"}),
        )
        .await
        .expect_err("tool calling is required");

        assert!(matches!(error, AiError::UnsupportedCapability(_)));
    }
}
