# AI Harness — Quira

**Status:** Existing design and implementation spike, intentionally deferred
(2026-11-19; build reconciliation 2026-11-24). The harness modules are declared
in the Rust build and pass mock-only tests. There is no durable experiment store,
datasets, runs, HTTP integration or provider call. See
[`README.md`](../../README.md) and [`ROADMAP.md`](../../ROADMAP.md) Stage 5.

## 1. Purpose

The AI harness provides a **controlled-experiment environment** for running
repeated AI invocations against versioned models, agents, prompts, contracts
and datasets. It preserves enough information to reproduce, compare and analyse
runs. Subsequent experiments must not silently overwrite previous records.

## 2. Core Types

### 2.1 `ExperimentId` and `RunId`
- `ExperimentId`: UUIDv4-wrapped identifier for an experiment definition.
- `RunId`: UUIDv4-wrapped identifier for a single run within an experiment.
- Both generate via `uuid::Uuid::new_v4()`; stored as opaque strings.

### 2.2 `ExperimentDefinition`
Captures everything needed to reproduce a run:

| Field | Purpose |
|---|---|
| `experiment_id` | Unique identifier for this experiment. |
| `purpose` | Human-readable purpose and hypothesis. |
| `task` | The AI task (e.g. "interpret student response", "diagnose misconception", "propose follow-up question"). |
| `models` | BTreeMap<String, ModelRef> — model(s) involved, keyed by label. |
| `agents` | BTreeMap<String, AgentRef> — agent(s) involved, keyed by label. |
| `prompt_versions` | BTreeMap<String, String> — prompt version(s) used, keyed by label. |
| `contract_versions` | BTreeMap<String, String> — contract version(s) used, keyed by identifier. |
| `dataset` | DatasetRef — reference to versioned input dataset. |
| `parameters` | ExperimentParameters — shared execution parameters. |
| `repetitions` | u32 — how many times each run-configuration should be executed. |
| `success_conditions` | Vec<String> — criteria for run success/failure. |
| `expected_outputs` | BTreeMap<String, serde_json::Value> — expected outputs for comparison. |

### 2.3 `ExperimentParameters`
Shared execution parameters for all repetitions:

| Field | Default | Purpose |
|---|---|---|
| `timeout_seconds` | 30 | Request timeout in seconds. |
| `max_retries` | 3 | Maximum retries for transient failures. |
| `escalation_trigger` | None | Conditions that trigger escalation. |
| `cost_ceiling_usd` | None | Cost ceiling; run terminated if exceeded. |

### 2.4 `ExperimentRun`
Result of a single experiment run:

| Field | Purpose |
|---|---|
| `experiment_id` | Link back to the experiment definition. |
| `run_id` | Unique identifier for this run. |
| `configuration` | ConfigurationRef — which model/agent/configuration was used. |
| `input` | serde_json::Value — the input presented to the model/agent. |
| `output` | serde_json::Value — the structured output returned by the model/agent. |
| `validation` | ExperimentValidation — contract adherence and schema validity results. |
| `evaluation` | Option<ExperimentEvaluation> — educational quality assessment (optional). |
| `token_usage` | TokenUsage — token consumption recorded during the run. |
| `cost_usd` | Option<f64> — estimated cost in USD (null if unknown). |
| `latency_ms` | u64 — latency in milliseconds. |
| `retry_info` | RetryInfo — retry attempts and final success. |
| `escalation` | Option<EscalationRecord> — escalation information, if applicable. |
| `executed_at` | String — execution timestamp (RFC 3339 UTC). |
| `notes` | Option<String> — human-readable run notes. |

### 2.5 `ExperimentStore` Trait
Persistent store for experiment definitions and run records. Isolates the
persistence mechanism so the harness logic stays provider-independent.

Implementations can use:
- File-based storage.
- Lightweight embedded database.
- Object-store-anchored ledger.

Methods:
- `store_definition(&self, definition: &ExperimentDefinition) -> Result<(), StoreError>` — must not overwrite existing definition with same ID.
- `retrieve_definition(&self, experiment_id: &ExperimentId) -> Result<Option<ExperimentDefinition>, StoreError>`.
- `store_run(&self, run: &ExperimentRun) -> Result<(), StoreError>`.
- `retrieve_runs(&self, experiment_id: &ExperimentId) -> Result<Vec<ExperimentRun>, StoreError>`.
- `retrieve_latest_run(&self, experiment_id: &ExperimentId) -> Result<Option<ExperimentRun>, StoreError>`.
- `remove_run(&self, experiment_id: &ExperimentId, run_id: &RunId) -> Result<(), StoreError>`.

### 2.6 `StoreError`
| Variant | Meaning |
|---|---|
| `AlreadyExists { experiment_id }` | Definition with same ID already exists. |
| `NotFound { experiment_id }` | Definition not found. |
| `Io(String)` | I/O error. |
| `Serialization(String)` | Serialization error. |

### 2.7 `SyntheticCase`
Versioned evaluation dataset example:

| Field | Purpose |
|---|---|
| `scenario` | Human-readable description of the scenario. |
| `input` | The question or prompt presented to the model. |
| `expected_interpretation` | "Ground truth" educational interpretation. |
| `expected_diagnosis` | Optional diagnostic hypothesis. |
| `expected_followup` | Optional adaptive follow-up question. |
| `expected_evidence` | Vec<String> — expected evidence classifications. |
| `difficulty` | u8 (1 = straightforward, 5 = very ambiguous). |
| `tags` | Vec<String> — tags for categorisation and filtering. |

Methods: `SyntheticCase::new(scenario, input, expected_interpretation, expected_diagnosis, expected_followup, expected_evidence, difficulty, tags)`.

### 2.8 `ModelRef`
Reference to a model configuration:

| Field | Purpose |
|---|---|
| `provider` | String — provider identifier (e.g. "deepseek", "anthropic", "openai"). |
| `model` | String — model identifier as advertised by the provider. |
| `adapter_version` | Option<String> — optional adapter configuration or version. |

### 2.9 `AgentRef`
Reference to an agent configuration:

| Field | Purpose |
|---|---|
| `responsibility` | String — human-readable agent responsibility. |
| `model_assignment` | String — the model(s) the agent uses, or "none" for pure logic. |
| `agent_version` | Option<String> — optional agent version. |

## 3. Evaluation Dimensions — design intent

Eleven evaluation dimensions are described as design intent. The implemented
`ExperimentEvaluation` type currently has **six** optional text fields:
educational correctness, contract adherence, reasoning quality, consistency,
operational performance and failure classification. The comparison and
regression dimensions below are not represented in code.

Every `ExperimentRun` evaluation was intended to include assessments across these
11 dimensions:

1. **Educational correctness** — Is the AI output factually/educationally correct for the given context?
2. **Contract adherence** — Does the output pass the JSON schema / contract check?
3. **Reasoning quality** — Is the reasoning coherent, logical, and well-structured?
4. **Consistency** — Does the output match what was observed in prior runs under similar conditions?
5. **Operational performance** — Latency, token consumption, cost, failure frequency, retry frequency, escalation frequency, successful task completion.
6. **Model comparison** — Quality-cost trade-off, per-task thresholds across models.
7. **Prompt/contract comparison** — Output quality across different prompt versions or contract versions.
8. **Agent comparison** — Output quality across different agent configurations.
9. **Context configuration comparison** — Output quality under different context/settings.
10. **Multi-model workflow evaluation** — Quality of chains involving multiple models/agents.
11. **Regression testing** — Does the output maintain quality relative to previous runs (no regression)?

Both deterministic checks and substantive educational quality assessments are supported.
AI-based evaluation is a separately identified method with its own limitations — the
harness does not use another LLM as the sole judge.

## 4. Versioned Datasets

Dataset structure is versioned; synthetic cases where verified real data is
unavailable. Provenance documented for every example. No official JAMB/WAEC claims
without evidence/permission. Held-out set not used for prompt iteration.

`SyntheticCase` supports the following scenario types:

- Straightforward correct/incorrect answers.
- Partially correct answers.
- Unconventional but valid answers.
- Ambiguous answers with multiple interpretations.
- Misconception-like responses.
- Calculation errors.
- Missing prerequisites.
- Conflicting learner evidence.
- Insufficient evidence.
- Unfamiliar problem representations.
- Questions requiring follow-up investigation.

## 5. Experiment Lifecycle

1. **Define experiment** — create `ExperimentDefinition` with purpose, models, agents, prompts, contracts, dataset, parameters.
2. **Store definition** — `ExperimentStore::store_definition()` (must not overwrite).
3. **Run repetitions** — for each repetition, invoke `orchestrate_task()` with the configured adapter, task, contract version, and input.
4. **Record run** — `ExperimentStore::store_run()` with the result (`ExperimentRun`).
5. **Retrieve and compare** — `ExperimentStore::retrieve_runs()` to get all runs for an experiment; compare outputs, costs, latencies, evaluations.
6. **Generate comparison report** — structured report summarising across runs/repetitions.

## 6. Verification Status

The modules were declared and compiled on 2026-11-24. `cargo check --locked
--all-targets` and `cargo test --locked` passed with Rust 1.100.0; the 22 AI test
attributes run as mock-only tests within the 109 passing library tests.

| Check | Current status |
|---|---|
| `cargo check` / `cargo test` (harness) | **Passed**; modules declared |
| Harness tests | **Passed**; mock-only, no network |
| Experiment store | **In-memory store implemented**; no durable persistence |
| Datasets and reports | **Absent**; `evals/README.md` is a placeholder |
| Native PostgreSQL migration executed | 5 migrations on PostgreSQL 18.2; gated suites pass (2026-12-03) |
| Flutter/Dart tests | 97 passed, 4 skipped with Flutter 3.50.1 / Dart 3.14.0 (2026-12-03) |
| Live model calls | 0 (no provider adapter) |

## 7. To Support Stage 5

- Add durable `ExperimentStore` persistence.
- Execute the migration and gated tests against disposable native PostgreSQL.
- Implement the D-020/ADR 0016 authentication and ownership model before learner
  data exists.
- Decide O-006 before any provider call with real learner data.
- Curate versioned datasets and run mock-only experiments before provider
  adapters.
- Create `docs/ai/DATASET_DESIGN.md` when datasets are curated; this document
  (`docs/ai/AI_HARNESS.md`) remains the harness design reference.