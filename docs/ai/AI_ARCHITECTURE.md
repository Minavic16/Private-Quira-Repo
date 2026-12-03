# AI Architecture — Quira

**Status:** Existing design and implementation spike, intentionally deferred
(2026-11-19; build reconciliation 2026-11-24). The adapter, experiment and
orchestration modules are declared in the Rust build, compile and pass mock-only
tests. The harness is **not integrated** into any HTTP path, has no durable
experiment store, dataset or run, and makes no provider call. This document
describes design intent and the current spike, not an operational subsystem. See
[`README.md`](../../README.md) and [`ROADMAP.md`](../../ROADMAP.md) Stage 5.

## 1. Overview

Quira's AI infrastructure is designed as a **provider-independent harness** that
supports controlled experiments, model comparison, and educational evaluation
without hardwiring to any single model. All provider-specific details are
confined behind adapter interfaces; educational domain contracts remain
provider-agnostic.

The architecture consists of five interconnected capabilities:

| # | Capability | Key Purpose |
|---|---|---|
| 1 | AI harness | Versioned experiment definitions, synthetic datasets, run records, comparison reporting. An in-memory `ExperimentStore` exists; no durable store or dataset exists. |
| 2 | Model adapters | Common interface (9 methods) for model providers; `MockAdapter` is declared and tested; no provider adapter. |
| 3 | Agent infrastructure | `AgentRef` is declared and compiled; foundation only. |
| 4 | AI orchestration | `orchestrate_task()` compiles and is covered by mock-only tests; no HTTP route or provider call. |
| 5 | Model selection & escalation | Design intent and code paths only; no routing or escalation path runs in production. |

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
- AI cannot approve or publish content, mutate a published content version, write
  arbitrary learner state, own the lesson state machine or declare mastery. These
  are domain and human authorities. AI output is an input to a decision, never the
  decision itself.
- AI-generated or AI-edited content enters the Content Engine as a draft with
  provenance. It remains provisional until it passes validation and human
  approval; AI output is never a published package by itself.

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
- Design intent for up to 11 evaluation dimensions. `ExperimentEvaluation`
  currently has six optional text fields: educational correctness, contract
  adherence, reasoning quality, consistency, operational performance and failure
  classification. The other comparison dimensions are not represented in code.

### 3.2 Model Adapters (`services/api/src/ai/adapter.rs`)
- `ModelAdapter` trait (9 methods): provider, model, capabilities, build_request,
  parse_response, execute, estimate_cost, is_retryable_error, request_timeout.
- `AdapterCapabilities`: five booleans (`structured_outputs`, `tool_calling`,
  `streaming`, `confidence`, `thinking_trace`) plus two integer limits
  (`max_context_tokens`, `max_output_tokens`).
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

The modules were reconciled with the build on 2026-11-24. `cargo check --locked
--all-targets` and `cargo test --locked` passed with Rust 1.100.0. The AI modules
contain 22 test attributes, included in the 109 passing library tests. These are
mock-only tests: no test resolves a provider URL or sends learner data.

| Claim | Current status |
| --- | --- |
| Harness modules compiled | **Yes.** `adapter.rs`, `experiment.rs`, `governance.rs` and `orchestration.rs` are declared in `ai/mod.rs`. |
| `cargo test` AI results | **Passed as part of the Rust suite**; mock-only. |
| MockAdapter workflow tests | **Executed and passed.** |
| Governance tests | **Executed and passed.** Fail-closed policy, timeout, bounded retry, fallback, structured-output validation, identifier rejection, redaction and metadata. |
| Live provider behaviour | **Absent and disabled.** No provider adapter exists; no network call is made. |

**Unverified or incomplete items:**
- No durable experiment store, dataset, prompt set, evaluation report or provider
  call exists. The only store is in-memory.
- No live AI execution is permitted while O-006 is open; the governance layer
  fails closed.
- No production learner data path or AI-driven learner decision exists.

## 5. Known Limitations

1. No AI model provider has been contacted or verified. `MockAdapter` is the only
   adapter; provider capabilities and pricing are not verified.
2. Full evaluation programme deliberately deferred (8 items).
3. The harness is compiled and testable but not operational: no HTTP integration,
   durable persistence, approved dataset or evaluation run. It is preserved for
   Stage 5.
4. Authentication and learner ownership are now implemented, but no AI context
   carrying learner data may be enabled before O-006 approval.

## 6. To Support Stage 5 (after the MVP)

- Implement the D-020/ADR 0016 authentication and ownership model before learner
  data exists.
- Resolve O-006 (AI provider data handling and retention) before any live call.
- Resolve D10/O-007 (deployment platform) before production operation.
- Add durable experiment persistence, datasets, prompts and mock-only evaluation.
- Execute the migration and gated tests against disposable native PostgreSQL.
- Create concrete provider adapters only after O-006, without changing domain
  logic.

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
- `DECISIONS.md` — decision register; O-006, O-007 and O-010 remain open; O-002 is
  resolved as a direction by D-020.
- `ROADMAP.md` — Stage 0–6 sequence and dependencies.