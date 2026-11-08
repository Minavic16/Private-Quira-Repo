//! AI orchestration and model selection.
//!
//! The orchestration component is responsible for receiving a defined AI task,
//! identifying the required contract, obtaining permitted context, selecting an
//! appropriate model or agent, constructing the execution request, invoking the
//! selected adapter, validating the response, handling retries and failures and
//! returning a structured result with provenance.
//!
//! Model selection is task-specific: a model that performs well at response
//! interpretation may not be the best model for diagnosing misconceptions or
//! generating instructional explanations. Configurable model assignments allow
//! different responsibilities to use different capabilities without hardcoding
//! all assignments into application logic.

use crate::ai::{
    AdapterError, AdapterErrorKind, AiError, ConfigurationRef, AdapterCapabilities,
    ExperimentEvaluation, ExperimentValidation, ExperimentRun, ExperimentValidation,
    MockAdapter, ModelAdapter, TokenUsage,
};

/// Receive a defined AI task and coordinate its execution.
///
/// The caller provides:
/// - The AI task description.
/// - The required contract version.
/// - Permitted context (learner evidence, question, rubric, etc.).
/// - Available models/agents.
///
/// The orchestration returns a structured result with provenance, or an error
/// if the task cannot be completed within the configured limits.
pub async fn orchestrate_task<
    A: ModelAdapter,
> (
    adapter: &A,
    task: &str,
    contract_version: &str,
    input: &serde_json::Value,
) -> Result<serde_json::Value, AiError> {
    // Step 1: Identify the required contract from the task description.
    // The contract identifier is derived from the task type; the caller is
    // responsible for mapping task names to contract versions.
    let effective_contract = resolve_contract_version(task, contract_version);

    // Step 2: Verify the adapter has the capabilities needed for this task.
    let caps = adapter.capabilities();
    let required = required_capabilities(task);
    for (cap_name, required_bool) in &required {
        if *required_bool && !caps.get(cap_name).unwrap_or(&false) {
            return Err(AiError::UnsupportedCapability(format!(
                "task '{}' requires capability '{}', but adapter '{}' does not support it",
                task, cap_name, adapter.provider()
            )));
        }
    }

    // Step 3: Build the model request using the adapter.
    let temperature = adapter.capabilities().confidence.then_some(0.7).flatten();
    let request = adapter.build_request(
        &input["prompt"]
            .as_str()
            .unwrap_or(""),
        &input.get("history").and_then(|h| h.as_array()).cloned().unwrap_or_default(),
        temperature,
        input["max_tokens"].as_u64().unwrap_or(512) as u32,
    ).await?;

    // Step 4: Execute the request.
    let start = std::time::Instant::now();
    let raw_response = adapter.execute(&request).await?;
    let latency_ms = start.elapsed().as_millis() as u64;

    // Step 5: Parse the response.
    let parse_result = adapter.parse_response(&raw_response.text).await;
    let response = match parse_result {
        Ok(r) => r,
        Err((err, adapter_err)) => {
            // Translate provider errors into infrastructure errors.
            return Err(translate_provider_error(err, adapter_err, adapter));
        }
    };

    // Step 6: Validate the output against the contract.
    let validation = validate_against_contract(
        &response,
        &effective_contract,
        adapter.provider(),
        adapter.model(),
    );

    // Step 7: Check for escalation conditions.
    let needs_escalation = should_escalate(
        &response,
        &validation,
        adapter.is_retryable_error,
    );

    let (final_response, escalation) = if needs_escalation {
        // Escalate to a stronger model, a human or a different workflow.
        escalate_task(adapter, &response, &validation, task).await?
    } else {
        (response, None)
    };

    // Step 8: Record token usage and estimated cost.
    let token_usage = response.usage;
    let estimated_cost = adapter.estimate_cost(token_usage);

    // Step 9: Return the structured result.
    let mut output = serde_json::Map::new();
    output.insert("text".to_owned(), serde_json::Value::String(response.text));
    output.insert("usage".to_owned(), serde_json::to_value(&token_usage).unwrap_or(serde_json::Value::Null));
    output.insert("latency_ms".to_owned(), serde_json::Value::Number(serde_json::Number::from(latency_ms)));
    output.insert("validation".to_owned(), serde_json::to_value(&validation).unwrap());
    if let Some(esc) = &escalation {
        output.insert("escalation".to_owned(), serde_json::to_value(esc).unwrap());
    }
    if let Some(cost) = estimated_cost {
        output.insert("estimated_cost_usd".to_owned(), serde_json::Value::Number(serde_json::Number::from(cost)));
    }

    Ok(serde_json::Value::Object(output))
}

/// Resolve the contract version appropriate for the given task.
fn resolve_contract_version(task: &str, explicit: &str) -> String {
    // Map task categories to contract versions.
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
    // Default to the explicit contract or the domain contract.
    if !explicit.is_empty() {
        explicit.to_owned()
    } else {
        "quira.domain.v1".to_owned()
    }
}

/// Determine which capabilities are required for a given task type.
fn required_capabilities(task: &str) -> BTreeMap<String, bool> {
    let task_lower = task.to_lowercase();
    let mut required = BTreeMap::new();
    // Every task needs at least basic text output capability.
    required.insert("structured_outputs".to_owned(), true);
    if task_lower.contains("misconception") || task_lower.contains("diagnose") {
        required.insert("confidence".to_owned(), true);
    }
    if task_lower.contains("followup") || task_lower.contains("question") {
        required.insert("tool_calling".to_owned(), true);
    }
    if task_lower.contains("interpret") {
        required.insert("confidence".to_owned(), true);
    }
    required
}

/// Validate the model's output against the declared contract.
fn validate_against_contract(
    response: &AdapterResponse,
    contract_version: &str,
    provider: &str,
    model: &str,
) -> ExperimentValidation {
    let mut warnings = Vec::new();
    let mut contract_passed = true;
    let mut adherence = true;

    // Structural check: the response must have text and usage.
    if response.text.is_empty() {
        contract_passed = false;
        warnings.push("empty response text".to_owned());
    }

    // Provenance check: every AI-origin output must carry provider/model identity.
    // (The provenance is captured by the caller; here we just note the contract version.)
    if contract_version.is_empty() {
        warnings.push("no contract version specified".to_owned());
        adherence = false;
    }

    ExperimentValidation {
        contract_passed,
        contract_adherence: adherence,
        provenance: None, // provenance is injected by the caller / persistence layer
        warnings,
    }
}

/// Determine whether the output should be escalated to a different model/agent
/// or to a human reviewer.
async fn should_escalate(
    _response: &AdapterResponse,
    _validation: &ExperimentValidation,
    _is_retryable: impl Fn(&AiError) -> bool,
) -> bool {
    // In Phase 3, escalation is conceptual: the infrastructure records the
    // conditions under which escalation should occur. The actual escalation
    // decision and target are determined by the educational policy, not the
    // router. Returning false keeps the default behaviour: no auto-escalation.
    false
}

/// Escalate a task to a different model, agent or human reviewer.
///
/// The caller (educational policy) determines the escalation target and what
/// conditions trigger it. This function provides the mechanical foundation:
/// build a new request, invoke the target, capture the output and return it
/// alongside provenance.
async fn escalate_task<
    A: ModelAdapter,
>(
    adapter: &A,
    previous_output: &AdapterResponse,
    validation: &ExperimentValidation,
    task: &str,
) -> Result<(AdapterResponse, EscalationRecord), AiError> {
    // For Phase 3, escalation is primarily a policy decision. This function
    // provides the mechanical path: if a stronger model is available, try it.
    // The caller must configure which model is the escalation target.

    // In a real deployment, the orchestration would look up an escalation
    // configuration (e.g. "escalate to claude-opus-5-5 if confidence < 0.5"
    // or "escalate to human if two consecutive contract violations").

    // For now, record that escalation was requested but no escalation target
    // is configured, and return the original output with an escalation marker.
    let record = EscalationRecord {
        reason: format!("escalation requested for task '{}' but no escalation target configured", task),
        target: "none_configured".to_owned(),
        subsequent_output: Some(serde_json::to_value(previous_output).unwrap()),
        final_decision: None,
        additional_cost_usd: None,
        additional_latency_ms: None,
    };

    // Return the previous output as-is, with the escalation record.
    Ok((previous_output.clone(), record))
}

/// Translate a provider-level error into Quira infrastructure errors.
fn translate_provider_error(
    err: AiError,
    adapter_err: AdapterError,
    _adapter: &dyn ModelAdapter,
) -> AiError {
    // Map common provider errors to stable infrastructure codes.
    // The adapter error kind already classifies retryability; we just propagate.
    if adapter_err.http_status == Some(429) {
        AiError::BudgetExceeded("rate limit exceeded during provider call".to_owned())
    } else if adapter_err.kind == AdapterErrorKind::ContextLengthExceeded {
        AiError::InvalidInput("response exceeds model context window".to_owned())
    } else {
        AiError::Adapter(adapter_err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_contract_version_interpretation() {
        let version = resolve_contract_version("interpret student response", "v1");
        assert_eq!(version, "quira.ai.interpretation.v1");
    }

    #[test]
    fn resolve_contract_version_default() {
        let version = resolve_contract_version("some task", "");
        assert_eq!(version, "quira.domain.v1");
    }

    #[test]
    fn resolve_contract_version_explicit_priority() {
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
        let validation = validate_against_contract(&response, "quira.ai.interpretation.v1", "anthropic", "claude-opus-5-5");
        assert!(validation.contract_passed);
        assert!(validation.contract_adherence);
    }
}