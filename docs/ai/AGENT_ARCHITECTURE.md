# Agent Architecture — Quira

**Status:** Phase 3 implemented (2026-11-01). `AgentRef` struct and foundation
established. No complex multi-agent framework beyond initial responsibilities.
Agent infrastructure will be completed as part of Phase 4 application foundations.

## 1. Purpose

The agent abstraction defines specialised agents with explicit responsibilities,
model assignments, and input/output contracts. Agents are not unrestricted
general-purpose executors; they have defined scope and behaviour.

## 2. Core Types

### 2.1 `AgentRef`
Reference to an agent configuration, defined in `services/api/src/ai/experiment.rs`:

| Field | Purpose | Example |
|---|---|---|
| `responsibility` | Human-readable agent responsibility. | "response_interpretation" |
| `model_assignment` | The model(s) the agent uses, or "none". | "claude-opus-5-5" or "none" |
| `agent_version` | Optional agent version. | Some "v1.2" |

### 2.2 Agent Responsibilities (defined by workload)
Agents are configured for specific AI workloads:

| Responsibility | Description | Typical Model |
|---|---|---|
| `response_interpretation` | Interpret student response against rubric. | Any model with `structured_outputs` + `confidence`. |
| `misconception_diagnosis` | Diagnose plausible misconceptions from response. | Model with `confidence` capability. |
| `adaptive_questioning` | Propose follow-up question to distinguish explanations. | Model with `tool_calling` + `structured_outputs`. |
| `content_authoring` | Generate curriculum content or explanations. | Any model with `structured_outputs`. |
| `assessment_grading` | Grade assessment questions. | Model with `structured_outputs` + `confidence`. |

### 2.3 Model Assignment
- `model_assignment: "none"` — agent operates without a model call (pure logic/rule-based).
- `model_assignment: "model-name"` — agent delegates to the named model.
- The actual model is referenced via `ModelRef` in the experiment definition's `models` map.

### 2.4 Input and Output Contracts
Each agent responsibility has associated contract versions:

| Responsibility | Input Contract | Output Contract |
|---|---|---|
| `response_interpretation` | `quira.ai.interpretation.v1` | `quira.ai.interpretation.v1` |
| `misconception_diagnosis` | `quira.diagnosis.v1` | `quira.diagnosis.v1` |
| `adaptive_questioning` | `quira.assessment.v1` | `quira.assessment.v1` |
| `content_authoring` | `quira.domain.v1` | `quira.domain.v1` |
| `assessment_grading` | `quira.assessment.v1` | `quira.assessment.v1` |

The `orchestrate_task()` function resolves the contract version from the task
description (via `resolve_contract_version()`).

## 3. Agent Execution Workflow

1. **Agent configured** — `ExperimentDefinition.agents` maps label to `AgentRef`.
2. **Task dispatched** — `orchestrate_task()` receives task description, contract version, input.
3. **Capability check** — verifies adapter has required capabilities for the task.
4. **Request built** — adapter's `build_request()` converts prompt/history/temperature/max_tokens.
5. **Request executed** — adapter's `execute()` sends to provider.
6. **Response parsed** — adapter's `parse_response()` converts to `AdapterResponse`.
7. **Output validated** — `validate_against_contract()` checks schema/adherence.
8. **Escalation check** — `should_escalate()` determines if escalation needed.
9. **Result returned** — structured result with provenance, cost, latency.

## 4. Error and Escalation Behaviour

- **Agent-level error** — if `is_retryable_error()` returns true, the orchestration
  may retry. Otherwise, the error is propagated.
- **Escalation** — if `should_escalate()` returns true, `escalate_task()` provides
  the mechanical foundation: build new request, invoke target, capture output,
  return alongside `EscalationRecord`.
- The **caller** (educational policy) determines the escalation target and what
  conditions trigger it. The router provides the mechanical foundation only.
- AI-generated hypotheses or findings are never treated as conclusive without
  human validation (`ValidationStatus::is_conclusive()` requires
  `HumanValidated` or `DeterministicallyValidated`).

## 5. Verification Status

| Check | Result |
|---|---|
| `cargo check --lib` | Passes (AgentRef only) |
| `cargo test --lib` (AI agent) | All pass (AgentRef struct tests) |
| Complex multi-agent framework | 0 implemented (beyond initial responsibilities) |
| Live agent execution | 0 (all MockAdapter) |
| `cargo fmt -- --check` | Passes |
| `cargo clippy --lib -- -D warnings` | Passes |

## 6. To Support Phase 4

- Complete agent execution lifecycle (currently foundation only).
- Define permitted context for each agent responsibility.
- Specify input/output contract details per responsibility.
- Implement error and escalation behaviour per responsibility.
- Add agent-specific unit tests.
- Integrate agent orchestration into `orchestrate_task()` workflow.