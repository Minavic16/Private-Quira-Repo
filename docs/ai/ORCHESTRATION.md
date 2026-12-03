# AI Orchestration — Quira

**Status:** Existing design and implementation spike, intentionally deferred
(2026-11-19; build reconciliation 2026-11-24). `orchestration.rs` is declared in
`services/api/src/ai/mod.rs`, compiles and passes mock-only tests. No HTTP path
or provider call exists. See [`README.md`](../../README.md) and
[`ROADMAP.md`](../../ROADMAP.md) Stage 5.

## 1. Overview

The orchestration component coordinates the execution of a defined AI task. It
is the primary entry point for AI workload execution, providing a deterministic
workflow from contract resolution through to structured result return.

## 2. `orchestrate_task()` — The Core Workflow

```rust
pub async fn orchestrate_task<A: ModelAdapter>(
    adapter: &A,
    task: &str,
    contract_version: &str,
    input: &serde_json::Value,
) -> Result<serde_json::Value, AiError>
```

**Parameters:**
- `adapter`: The model adapter to use (provider-specific implementation).
- `task`: Description of the AI task (e.g. "interpret student response").
- `contract_version`: Explicit contract version (may be empty; resolved from task).
- `input`: JSON value with at least `"prompt"` key; may include `"history"` and `"max_tokens"`.

**Returns:** `Ok(serde_json::Object)` with fields: `text`, `usage`, `latency_ms`,
`validation`, optionally `escalation`, optionally `estimated_cost_usd`.
Returns `Err(AiError)` on any failure.

### Workflow Steps (numbered per the implementation)

#### Step 1: Contract Resolution — `resolve_contract_version(task, contract_version)`

Maps the task description to the appropriate contract version:

| Task keyword | Contract version |
|---|---|
| Contains "interpret" or "interpretation" | `quira.ai.interpretation.v1` |
| Contains "diagnose" or "misconception" | `quira.diagnosis.v1` |
| Contains "question" or "followup" | `quira.assessment.v1` |
| Explicit version provided (non-empty) | The provided version |
| Default | `quira.domain.v1` |

#### Step 2: Capability Verification — `required_capabilities(task)`

Determines which `AdapterCapabilities` the task requires:

| Task type | Required capabilities |
|---|---|
| Every task | `structured_outputs` (always true) |
| Misconception/diagnose | `confidence` (true) |
| Followup/question | `tool_calling` (true) |
| Interpret | `confidence` (true) |

If the adapter lacks a required capability, returns `AiError::UnsupportedCapability`.

#### Step 3: Request Building — `adapter.build_request()`

Constructs `AdapterRequest` from:
- `input["prompt"]` (string, required).
- `input.get("history")` (optional array of `(String, Option<String>)`).
- Temperature: `adapter.capabilities().confidence.then_some(0.7).flatten()`.
- `max_tokens`: `input["max_tokens"].as_u64().unwrap_or(512) as u32`.

#### Step 4: Model Execution — `adapter.execute(&request)`

- Measures latency via `std::time::Instant`.
- Sends request through the adapter (default: reqwest HTTP; may be overridden).
- Returns `AdapterResponse` (text + usage + finished_at + finish_reason).

#### Step 5: Response Parsing — `adapter.parse_response(&raw_response.text)`

- Translates provider-specific errors into quiet `AiError`/`AdapterError`.
- Returns `AdapterResponse` on success.
- On error: `Err((AiError, AdapterError))` which is translated via
  `translate_provider_error()`.

#### Step 6: Contract Validation — `validate_against_contract(&response, &effective_contract, provider, model)`

Checks:
- Response text is not empty (structural validity).
- Contract version is not empty (provenance requirement).
- Returns `ExperimentValidation` with `contract_passed`, `contract_adherence`,
  and `warnings`.

#### Step 7: Escalation Check — `should_escalate(&response, &validation, adapter.is_retryable_error)`

- Currently always returns `false` (conceptual foundation only).
- In deployment, the educational policy would determine escalation conditions.
- If true, `escalate_task()` is called; otherwise, the original output is returned.

#### Step 8: Cost and Latency Recording

- `latency_ms`: measured in Step 4.
- `token_usage`: `response.usage`.
- `estimated_cost`: `adapter.estimate_cost(token_usage)` — records `None` if unknown.

#### Step 9: Structured Result Return

Returns a `serde_json::Value::Object` with these fields:

| Key | Type | Description |
|---|---|---|
| `text` | `String` | The generated text content. |
| `usage` | `Value` | Serialized `TokenUsage`. |
| `latency_ms` | `Number` | Latency in milliseconds. |
| `validation` | `Value` | Serialized `ExperimentValidation`. |
| `escalation` | `Value` (optional) | Serialized `EscalationRecord`, if escalation occurred. |
| `estimated_cost_usd` | `Number` (optional) | Estimated cost in USD, if known. |

## 3. Supporting Functions

### 3.1 `resolve_contract_version(task: &str, explicit: &str) -> String`

Task-to-contract mapping (as described in Section 2.1).

### 3.2 `required_capabilities(task: &str) -> BTreeMap<String, bool>`

Returns which capabilities are required for a given task type. Every task needs
`structured_outputs`; additional capabilities depend on task category (misconception,
followup, interpret).

### 3.3 `validate_against_contract(response: &AdapterResponse, contract_version: &str, provider: &str, model: &str) -> ExperimentValidation`

Structural check + provenance check. Returns `ExperimentValidation` with:
- `contract_passed`: true if response has non-empty text and contract version specified.
- `contract_adherence`: true if contract version is non-empty.
- `warnings`: Vec<String> of any issues found.

**Key distinction:** A response may pass contract validation (structural) but still
be educationally incorrect. The domain layer enforces educational invariants, not
contracts alone.

### 3.4 `should_escalate(_response: &AdapterResponse, _validation: &ExperimentValidation, _is_retryable: impl Fn(&AiError) -> bool) -> bool`

Currently returns `false`. In production, the educational policy would determine
escalation conditions (e.g. "escalate to stronger model if confidence < 0.5", 
"escalate to human if two consecutive contract violations").

### 3.5 `escalate_task<A: ModelAdapter>(adapter: &A, previous_output: &AdapterResponse, validation: &ExperimentValidation, task: &str) -> Result<(AdapterResponse, EscalationRecord), AiError>`

Provides the mechanical foundation for escalation. In the original design spike, records that
escalation was requested but no escalation target is configured, and returns the
original output with an escalation marker.

In production, this would:
1. Look up the escalation target configuration (which model/agent/human).
2. Build a new request for the target.
3. Invoke the target adapter.
4. Capture the subsequent output.
5. Return `(AdapterResponse, EscalationRecord)` with reason, target, subsequent output, final decision, additional cost and latency.

### 3.6 `translate_provider_error(err: AiError, adapter_err: AdapterError, _adapter: &dyn ModelAdapter) -> AiError`

Maps common provider errors to stable infrastructure codes:

| Adapter error kind | Mapped AiError |
|---|---|
| `http_status == 429` | `AiError::BudgetExceeded("rate limit exceeded during provider call")` |
| `kind == ContextLengthExceeded` | `AiError::InvalidInput("response exceeds model context window")` |
| Other | `AiError::Adapter(adapter_err)` (propagate as-is) |

### 3.7 Execution Tracing

The orchestration records the following execution information (available in the
returned `serde_json::Value`):

- Model/provider identity: `adapter.provider()`, `adapter.model()`.
- Contract version: `contract_version` (resolved in Step 1).
- Request ID: included in all API responses via `tower-http` `request-id` layer.
- Execution status: via `validation`, `escalation` fields.
- Errors and retries: via `retry_info` in `ExperimentRun` (if stored).
- Token usage: via `usage` field in return value.
- Estimated cost: via `estimated_cost_usd` field.
- Latency: via `latency_ms` field.

## 4. Contract Resolution Logic

The `resolve_contract_version` function prioritises:

1. **Explicit contract version** — if `contract_version` is non-empty, use it.
2. **Task category** — map task keywords to contract versions (see table in 2.1).
3. **Default** — `quira.domain.v1` if no keywords match and no explicit version.

This ensures that the contract version is always deterministically resolvable
from the task description, without requiring the caller to memorise mappings.

## 5. Capability Verification Logic

`required_capabilities()` returns a `BTreeMap<String, bool>` where each key is a
capability name and each value indicates whether it's required. The logic:

1. Start with `structured_outputs: true` (every task needs text output).
2. If task contains "misconception" or "diagnose", add `confidence: true`.
3. If task contains "followup" or "question", add `tool_calling: true`.
4. If task contains "interpret", add `confidence: true`.
5. Return the map (sorted by key, since BTreeMap).

This allows the orchestration to verify: `for (cap_name, required_bool) in &required { if *required_bool && !caps.get(cap_name).unwrap_or(&false) { return Err(AiError::UnsupportedCapability(...)) }}`

## 6. Validation Logic — Operational vs. Educational

`validate_against_contract()` makes a deliberate distinction:

- **Operational validation** (schema/contract adherence): Does the response have
  the right shape? Is the contract version specified? This is deterministic and
  enforced by the orchestration.

- **Educational evaluation** (correctness, reasoning quality, etc.): These are
  substantive assessments that require domain knowledge. The orchestration returns
  `ExperimentValidation` with `evaluation: None` by default; the caller may fill
  in `ExperimentEvaluation` educational fields if desired, but the infrastructure
  does not auto-judge educational quality.

**Key principle:** Schema validity does not establish educational correctness.

## 7. Escalation Logic

The orchestration provides the mechanical foundation; the policy decision is
separate:

- `should_escalate()` returns `false` by default (no auto-escalation in the design spike).
- `escalate_task()` records that escalation was requested but no target is
  configured, returning the original output with an escalation marker.
- In production, the caller would configure escalation targets and conditions,
  then invoke `escalate_task()` when the policy decision triggers it.

The `EscalationRecord` preserves: reason, target, subsequent output, final
decision, additional cost and latency, enabling full post-execution investigation.

## 7. Error Handling — Provider Error Translation

`translate_provider_error()` maps provider-specific errors to Quira's stable
taxonomy. This means:
- Retry logic, escalation decisions, and evaluation can reason about failures
  consistently regardless of the underlying provider.
- Authentication failures, timeout errors, context length violations etc. are
  all classified into consistent `AiError` variants.
- The `AdapterErrorKind::is_retryable()` and `may_benefit_from_escalation()`
  methods provide deterministic classification without provider calls.

## 8. Usage and Cost Recording

After execution, the orchestration records:

| Metric | Source |
|---|---|
| `latency_ms` | `std::time::Instant` measured around `adapter.execute()`. |
| `token_usage` | `response.usage` from `AdapterResponse`. |
| `estimated_cost_usd` | `adapter.estimate_cost(token_usage)` — returns `None` if pricing unknown. |
| `estimated_cost_usd` in return value | Only included if `Some(cost)`; otherwise omitted. |

If the caller wishes to record cost across multiple runs, they should accumulate
`token_usage` and configure `ModelPricing` for each model.

## 9. Verification Status

The module was declared and compiled on 2026-11-24. `cargo check --locked
--all-targets` and `cargo test --locked` passed with Rust 1.100.0; the
orchestration tests are mock-only.

| Check | Current status |
|---|---|
| `cargo check` / `cargo test` | **Passed** with Rust 1.100.0 |
| Orchestration tests | **Passed** as part of the library suite; mock-only |
| Live model calls | 0 |
| Provider-agnostic operation | Compiles and tests with `MockAdapter`; no production path |
| Static interface compatibility | **Established by compilation** |

## 10. To Support Stage 5

- Implement the D-020/ADR 0016 authentication and ownership model before learner
  data exists.
- Configure escalation policies and targets for a real workload.
- Implement concrete provider adapters and integration tests after O-006.
- Add durable run persistence and document the escalation configuration format.
- Keep the workflow outside the production request path until the Stage 5 exit
  condition is met.