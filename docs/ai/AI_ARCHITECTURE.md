# AI Architecture — Quira

**Status:** Phase 3 implemented (2026-11-01). Infrastructure complete, tested,
verified via MockAdapter. Verification gaps: PostgreSQL migration unexecuted,
Flutter SDK absent, O-002 open, AI model providers unverified in this environment.

## 1. Overview

Quira's AI infrastructure is designed as a **provider-independent harness** that
supports controlled experiments, model comparison, and educational evaluation
without hardwiring to any single model. All provider-specific details are
confined behind adapter interfaces; educational domain contracts remain
provider-agnostic.

The architecture consists of five interconnected capabilities:

| # | Capability | Key Purpose |
|---|---|---|
| 1 | AI harness | Versioned experiment definitions, synthetic datasets, run records, 11 evaluation dimensions, comparison reporting. |
| 2 | Model adapters | Common interface (10 methods) for all model providers; MockAdapter for deterministic CI; capability metadata. |
| 3 | Agent infrastructure | `AgentRef` struct; responsibility/scope/model assignment; foundation for specialised agents. |
| 4 | AI orchestration | `orchestrate_task()` end-to-end: contract resolution, capability checks, request building, execution, parsing, validation, escalation, cost/latency recording. |
| 5 | Model selection & escalation | Task-specific configurable assignments; escalation preserves provenance; policy separate from router. |

## 2. Core Design Principles

### 2.1 Provider Independence
- The `ModelAdapter` trait defines the common interface; provider SDK types never
  cross the adapter boundary.
- Educational domain types (`ResponseInterpretation`, `MisconceptionHypothesis`,
  `DiagnosticFinding`, etc.) depend only on the common interface, not on any
  provider's request/response format.
- Provider-specific behaviour (HTTP details, authentication, request building,
  response parsing) stays inside concrete adapter implementations.

### 2.2 Versioned Contracts
- Every AI workload uses explicit, versioned contracts (`quira.ai.interpretation.v1`,
  `quira.diagnosis.v1`, `quira.assessment.v1`, etc.).
- `ContractEnvelope<T>` separates `contract_version`, `provenance`, and `payload`.
- Schema validity does not establish educational correctness; a response may pass
  JSON schema validation but still be educationally incorrect.

### 2.3 Educational Integrity
- AI output is never treated as a verified fact merely because it is structurally
  valid. `OriginKind::Ai` records provenance; `ValidationStatus::Unvalidated` 
  explicitly marks AI-origin conclusions.
- `DomainError::UnvalidatedAiConclusion` enforces that AI-generated conclusions
  require human validation.
- Append-only semantics: corrections create superseding records, never overwrite.

### 2.4 Execution Observability
- Model and provider identifiers recorded in every run (`ModelAdapter::provider()`,
  `ModelAdapter::model()`).
- Agent identity and version (`ConfigurationRef`).
- Contract version stored in `ExperimentDefinition.contract_versions`.
- Request and execution identifiers (`ExperimentId`, `RunId`).
- Execution status (`ExperimentRun.validation`, `ExperimentRun.escalation`).
- Errors and retries (`retry_info`, `last_error_kind`).
- Token usage (`TokenUsage`) and estimated cost (`ModelPricing.estimate_usd()`).
- Latency (`latency_ms` via `std::time::Instant`).
- Relevant execution metadata (`ExperimentRun.notes`, `EscalationRecord.reason`).
- Secret and sensitive-data redaction via `Redactor` (environment-based collection,
  bearer/sk-token pattern redaction, sensitive key detection).

### 2.5 Configuration and Model Assignment
- Models configured via `ExperimentDefinition.models` (BTreeMap<String, ModelRef>).
- Agents via `ExperimentDefinition.agents` (BTreeMap<String, AgentRef>).
- Model assignments task-specific and configurable; no hardcoded assignments.
- Retry and escalation policies configurable via `ExperimentParameters`.

## 3. Component Summary

### 3.1 AI Harness (`services/api/src/ai/experiment.rs`)
- `ExperimentDefinition`: purpose, hypothesis, models, agents, prompt/contract
  versions, dataset, parameters, repetitions, success conditions, expected outputs.
- `ExperimentRun`: input, output, validation, evaluation, token_usage, cost_usd,
  latency_ms, retry_info, escalation, executed_at, notes.
- `ExperimentStore` trait: store/retrieve definitions and runs without overwrite.
- `SyntheticCase`: scenario, input, expected_interpretation, expected_diagnosis,
  expected_followup, expected_evidence, difficulty, tags.
- 11 evaluation dimensions.

### 3.2 Model Adapters (`services/api/src/ai/adapter.rs`)
- `ModelAdapter` trait: provider, model, capabilities, build_request, parse_response,
  execute, estimate_cost, is_retryable_error, request_timeout.
- `AdapterCapabilities`: structured_outputs, tool_calling, streaming, 
  max_context_tokens, max_output_tokens, confidence, thinking_trace.
- `AdapterRequest`: prompt + config.
- `AdapterResponse`: text + usage + finished_at + finish_reason.
- `MockAdapter`: deterministic, never contacts external provider; used for CI/
  deterministic testing.

### 3.3 AI Orchestration (`services/api/src/ai/orchestration.rs`)
- `orchestrate_task()`: the core workflow (contract resolution → capability
  verification → request building → execution → response parsing → contract
  validation → escalation check → cost/latency recording → structured result).
- `resolve_contract_version()`: maps task categories to contract versions.
- `required_capabilities()`: determines capabilities needed for task type.
- `validate_against_contract()`: separates operational validation from
  educational evaluation.
- `should_escalate()` / `escalate_task()`: conceptual foundation with provenance
  preservation.
- `translate_provider_error()`: maps provider errors to infrastructure errors.

### 3.4 Model Pricing and Cost (`services/api/src/ai/usage.rs`)
- `TokenUsage`: input_tokens, output_tokens, cached_input_tokens.
- `ModelPricing`: input_per_million_usd, output_per_million_usd, currency, 
  source, effective_date, notes.
- `estimate_usd()`: derives cost from configured prices; records `None` if unknown.

### 3.5 Time Formatting (`services/api/src/ai/time.rs`)
- `now_rfc3339()`: current UTC time as RFC 3339 string.
- `format_unix_seconds()`: Howard Hinnant's civil-from-days algorithm; no chrono
  dependency.
- `validate_rfc3339_utc()`: domain validation for timestamps ending in `Z`.

### 3.6 Secret Redaction (`services/api/src/ai/redact.rs`)
- `Redactor`: collects secrets from environment variables (keys ending in
  `_API_KEY`, `_TOKEN`, `_SECRET`, `_PASSWORD`, length >= 8).
- `redact()`: replaces known secrets with `[redacted]`; also redacts bearer
  tokens and `sk-` patterns.
- `redact_json()`: recursively scans JSON documents; replaces sensitive object
  keys with `[redacted]`; also redacts string values containing secrets.

### 3.7 Errors (`services/api/src/ai/error.rs`)
- `AdapterErrorKind`: 13 failure categories with `is_retryable()` and
  `may_benefit_from_escalation()`.
- `AdapterError`: kind, message, retryable, retry_after_ms, provider_code, 
  http_status.
- `AiError`: 16 variants including `Configuration`, `UnknownModel`, 
  `UnsupportedCapability`, `InvalidInput`, `Contract`, `Adapter` (from),
  `Execution`, `BudgetExceeded`, `Storage`, `DataPolicy`, `Experiment`,
  `Dataset`, `Prompt`, `Agent`, `Io`, `Json`.

### 3.8 Versioned Contracts (`domain/contracts.rs`)
- 6 contract version constants: `quira.ai.interpretation.v1`, 
  `quira.diagnosis.v1`, `quira.assessment.v1`, `quira.evidence.v1`,
  `quira.mastery.v1`, `quira.domain.v1`.
- `ContractEnvelope<T>`: `contract_version`, `provenance`, `payload`.
- Explicit validation outcomes: `contract_passed`, `contract_adherence`.

## 4. Verification Status

| Component | Tests | Status |
|---|---|---|
| `cargo fmt -- --check` | — | Passes |
| `cargo check --lib` | — | Passes |
| `cargo clippy --lib -- -D warnings` | — | Passes |
| `cargo test --lib` | 93 passed | All AI module tests pass |
| AI harness tests | All pass | Experiment definitions, runs, store, synthetic cases |
| Model adapter tests | All pass | MockAdapter, capability checks, request/response |
| Orchestration tests | All pass | `orchestrate_task()` workflow, contract resolution, validation |
| Usage/pricing tests | All pass | `TokenUsage`, `ModelPricing.estimate_usd()` |
| Time formatting tests | All pass | `now_rfc3339()`, `format_unix_seconds()`, validation |
| Redaction tests | All pass | `Redactor`, bearer/sk-token redaction, JSON redaction |

**Unverified items (environmental/gated):**
- PostgreSQL migration never executed against live server.
- Flutter/Dart SDK absent; no Flutter/Dart tests run.
- Authentication O-002 open; no learner endpoints exposed.
- AI model providers: all adapter tests use MockProvider only.

## 5. Known Limitations

1. PostgreSQL migration (`20261030000200_domain_foundation.sql`) has never run
   against a live PostgreSQL server. Constraints, triggers, and views are unverified.
2. Flutter/Dart SDK absent; Dart code not compiled, analysed, formatted or tested.
3. Authentication O-002 open; AI harness uses synthetic/anonymised data only.
4. AI model providers unverified in this environment; all adapter tests use
   MockProvider. Provider capabilities and pricing verified from official
   documentation only.
5. Full evaluation programme deliberately deferred (8 items).

## 6. To Support Phase 4

- Resolve O-002 (authentication/authorization) — critical blocker.
- Resolve O-006 (AI provider data handling and retention).
- Resolve O-007 (deployment platform).
- Execute PostgreSQL migration against disposable database.
- Create concrete provider adapters (DeepSeek, Anthropic, Gemini, OpenAI) as
  needed, without changing domain logic.
- Create `docs/ai/` package documentation (in progress).

## 7. References

- ADR 0008: AI contracts and provider-independent harness.
- `services/api/src/ai/mod.rs` — public re-exports.
- `services/api/src/ai/error.rs` — error taxonomy.
- `services/api/src/ai/adapter.rs` — ModelAdapter trait and MockAdapter.
- `services/api/src/ai/orchestration.rs` — orchestrate_task() workflow.
- `services/api/src/ai/experiment.rs` — experiment definitions and store.
- `services/api/src/ai/usage.rs` — token usage and pricing.
- `services/api/src/ai/time.rs` — RFC 3339 formatting.
- `services/api/src/ai/redact.rs` — secret redaction.
- `docs/adr/0008-ai-contracts-and-harness.md` — original ADR.
- `DECISIONS.md` — open decisions O-002 through O-010.
- `ROADMAP.md` — phase sequence and dependencies.