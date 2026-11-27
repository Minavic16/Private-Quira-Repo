# Evaluation Methodology — Quira

**Status:** Design methodology for the deferred AI harness (2026-11-19;
compilation verification 2026-11-24). No
evaluation has been executed. Eleven dimensions are design intent;
`ExperimentEvaluation` currently represents six optional text fields. See
[`README.md`](../../README.md) and [`ROADMAP.md`](../../ROADMAP.md) Stage 5.

## 1. Overview

The evaluation methodology supports both **deterministic checks** (structural
validity, contract adherence, operational performance) and **substantive
educational quality assessments**. AI-based evaluation is a separately identified
method with its own limitations — the harness does not use another LLM as the
sole judge.

All evaluation is anchored to versioned contracts and provenance. An AI-generated
output that passes structural validation may still be educationally incorrect; 
this distinction is fundamental.

## 2. Evaluation Dimensions — design intent

Eleven evaluation dimensions are described as design intent. The implemented
`ExperimentEvaluation` type currently has six optional text fields; the
comparison and regression dimensions are not represented in code.

Every `ExperimentRun` evaluation was intended to include assessments across these
11 dimensions:

### 2.1 Educational Correctness
- **Question:** Is the AI output factually/educationally correct for the given context?
- **Method:** Domain expert review; comparison against verified learner evidence;
  `DomainError::UnvalidatedAiConclusion` if AI-origin conclusion without human validation.
- **Not auto-judged:** The infrastructure does not determine this automatically.

### 2.2 Contract Adherence
- **Question:** Does the output pass the JSON schema / contract check?
- **Method:** `validate_against_contract()` in orchestration. Returns 
  `ExperimentValidation { contract_passed, contract_adherence, warnings }`.
- **Deterministic:** Yes — structural check, no subjective assessment.

### 2.3 Reasoning Quality
- **Question:** Is the reasoning coherent, logical, and well-structured?
- **Method:** Human review of reasoning steps; check for logical fallacies, 
  unsupported leaps, or missing connections.
- **Not auto-judged:** Requires substantive assessment.

### 2.4 Consistency
- **Question:** Does the output match what was observed in prior runs under similar conditions?
- **Method:** Compare across `ExperimentRun` records for the same experiment; 
  check for contradictory conclusions, varying confidence levels without reason,
  differing interpretations of the same input.
- **Baseline required:** Need prior run data for comparison.

### 2.5 Operational Performance
- **Question:** Latency, token consumption, cost, failure frequency, retry frequency, 
  escalation frequency, successful task completion.
- **Method:** Records from `ExperimentRun`: `latency_ms`, `token_usage`, 
  `cost_usd`, `retry_info`, `escalation`. Measured via `std::time::Instant` 
  and `TokenUsage`/`ModelPricing.estimate_usd()`.
- **Deterministic:** Yes — all values are recorded numerically.

### 2.6 Model Comparison
- **Question:** Quality-cost trade-off across different models, per-task thresholds.
- **Method:** Run the same task against multiple models (same prompt, same contract);
  compare `latency_ms`, `cost_usd`, `validation.contract_passed`, and substantive
  educational quality (human-reviewed).
- **Not auto-judged:** Model quality comparisons require human assessment.

### 2.7 Prompt/Contract Comparison
- **Question:** Output quality across different prompt versions or contract versions.
- **Method:** Run the same task with different `prompt_versions` or 
  `contract_versions` in the experiment definition; compare outputs, costs, 
  latencies, and evaluation dimensions.
- **Deterministic:** Structural outcomes (contract_passed) are deterministic; 
  substantive quality requires human review.

### 2.8 Agent Comparison
- **Question:** Output quality across different agent configurations.
- **Method:** Configure the same task with different `AgentRef` assignments in 
  `ExperimentDefinition.agents`; run each and compare results.
- **Agent responsibility:** Must be a defined responsibility (see `AGENT_ARCHITECTURE.md`), 
  not an unrestricted general-purpose executor.

### 2.9 Context Configuration Comparison
- **Question:** Output quality under different context/settings/configurations.
- **Method:** Vary the `input` parameters (different rubrics, different expected 
  answers, different assessment purposes) while keeping task, model, and contract
  constant; compare results.
- **Document all context variables** for reproducibility.

### 2.10 Multi‑Model Workflow Evaluation
- **Question:** Quality of chains involving multiple models/agents.
- **Method:** Orchestrate a workflow where `orchestrate_task()` is called iteratively, 
  passing output from one model/agent as input to the next. Record provenance at 
  each step; evaluate whether the multi-model chain produces better or worse outcomes
  than single-model execution.
- **Provenance preserved:** Each step's model, contract, and validation recorded.

### 2.11 Regression Testing
- **Question:** Does the output maintain quality relative to previous runs (no regression)?
- **Method:** Compare current run results against a baseline (e.g. first run of the 
  experiment, or most recent successful run). Check that `contract_passed` status 
  has not degraded, that latency/cost have not unexpectedly increased, and that
  substantive quality (human-reviewed) has not declined.
- **Baseline required:** Need at least one prior run for comparison.

## 3. Determination: Deterministic vs. Substantive

| Dimension | Type | Auto‑judgeable? |
|---|---|---|
| Educational correctness | Substantive | No — requires human/expert assessment |
| Contract adherence | Deterministic | Yes — `validate_against_contract()` |
| Reasoning quality | Substantive | No — requires human assessment |
| Consistency | Deterministic (with baseline) | Partially — needs prior run data |
| Operational performance | Deterministic | Yes — recorded numerically |
| Model comparison | Substantive | No — requires human assessment |
| Prompt/contract comparison | Mixed | Structural: deterministic; Substantive: human |
| Agent comparison | Substantive | No — requires human assessment |
| Context configuration comparison | Mixed | Structural: deterministic; Substantive: human |
| Multi‑model workflow | Substantive | No — requires human assessment |
| Regression testing | Deterministic (with baseline) | Partially — structural checks auto; substantive: human |

**Key principle:** The harness supports both types. Deterministic checks are
mandatory for every run; substantive assessments are encouraged but marked as
`Option<String>` in `ExperimentEvaluation` and require separate human review
processes.

## 3. Evaluation Workflow

### 3.1 Deterministic Checks (mandatory for every run)

1. **Run `orchestrate_task()`** with the configured adapter, task, contract version, and input.
2. **Record `ExperimentRun`** with:
   - `validation`: `ExperimentValidation` from `validate_against_contract()`.
   - `latency_ms`: from timing.
   - `token_usage`: from `response.usage`.
   - `estimated_cost_usd`: from `adapter.estimate_cost()`.
3. **Check `contract_passed`** and `contract_adherence` from validation.
4. **Check for warnings** in the validation warnings vector.
5. **Store the run** via `ExperimentStore::store_run()`.

If `contract_passed` is false, the run is structurally invalid and should not
proceed to educational evaluation (though it may be stored for regression analysis).

### 3.2 Substantive Educational Assessment (optional, separately identified)

1. **Human review** of the AI output against learning objectives, evidence, and
   curriculum context.
2. **Record `ExperimentEvaluation`** with optional fields:
   - `educational_correctness`: `Option<String>` — human assessment.
   - `contract_adherence`: `Option<String>` — human assessment of adherence.
   - `reasoning_quality`: `Option<String>` — human assessment.
   - `consistency`: `Option<String>` — comparison with prior runs.
   - `operational_performance`: `Option<String>` — human-noted observations.
   - `failure_classification`: `Option<String>` — human‑classified failure type.
3. **Do not use another LLM as the sole judge** — this is explicitly prohibited.
4. **Provenance required:** Every AI-influenced educational record must carry
   `Provenance` (`OriginKind`, `ValidationStatus`).

### 3.3 Comparison Report

After an experiment with multiple runs/repetitions, generate a structured
comparison report including:

- Per-run summary: `run_id`, `latency_ms`, `cost_usd`, `validation.contract_passed`, 
  `validation.warnings`.
- Per-dimension aggregates: e.g., percentage of runs where 
  `contract_adherence` was true, average latency, cost range.
- Model comparison table (if multiple models configured).
- Prompt/contract comparison table (if multiple versions configured).
- Regression assessment: any degradation relative to baseline.
- Recommendations for prompt/parameter adjustment.

The comparison report is **not hand-written**; it is generated from the stored
`ExperimentRun` records. The infrastructure provides the data; a human reviews
and draws conclusions.

## 4. Dataset and Provenance

### 4.1 Synthetic Dataset Design

Versioned evaluation datasets with `SyntheticCase` examples. Synthetic cases
where verified real data is unavailable. Each case documents provenance:

- **Scenario:** Human-readable description.
- **Input:** The prompt/question presented to the model.
- **Expected interpretation:** "Ground truth" for evaluation (may be revised 
  after human review; not claimed as official JAMB/WAEC).
- **Expected diagnosis/followup:** Optional.
- **Expected evidence:** Classifications the output should produce.
- **Difficulty:** 1‑5 scale.
- **Tags:** For categorisation and filtering.

**Dataset policy:**
- Synthetic cases where verified real data unavailable.
- Provenance documented for every example.
- Versioned; no official JAMB/WAEC claims without evidence/permission.
- Held‑out set not used for prompt iteration.
- Initial cases cover the three workloads: interpretation, diagnosis, 
  follow-up questioning.

### 4.2 Provenance Tracking

Every AI-influenced educational record carries `Provenance`, defined in 
`services/api/src/domain/provenance.rs`:

| Field | Purpose |
|---|---|
| `origin_kind` | `Human`, `Ai`, `Deterministic`, or `Imported`. |
| `validation_status` | `Unvalidated`, `StructurallyValidated`, `HumanValidated`, 
  `DeterministicallyValidated`, or `Rejected`. |
| `provider` | Optional — model provider identifier (e.g. "deepseek"). |
| `model` | Optional — specific model identifier (e.g. "claude-opus-5-5"). |
| `contract_version` | Optional — the contract version under which the output was generated. |
| `recorded_at` | When the provenance was recorded. |

`ValidationStatus::is_conclusive()` returns `true` only for 
`HumanValidated` or `DeterministicallyValidated`. AI-origin conclusions are 
never conclusive without human validation.

## 5. Educational Quality Evaluation

### 5.1 What the Harness Does Not Do

The harness does **not**:
- Use another LLM as the sole judge of educational quality.
- Fabricate performance results or claim models have been evaluated.
- Reduce learner state to a single percentage or generic mastery score.
- Automatically establish mastery from correct answers or completed lessons.

### 5.2 What the Harness Supports

The methodology is intended to support:
- Deterministic checks (contract adherence, operational performance) for every run.
- Substantive educational assessment as a separately identified process with 
  known limitations.
- Provenance tracking so consumers know the origin and validation status of 
  every AI output.
- Comparison reporting from stored run records.
- Eleven evaluation dimensions (design intent; six fields are represented in
  code).
- Regression testing against baselines.

### 5.3 Deferred Evaluation Items

Per the development directive, the following are **deferred**:

1. Comparative model benchmarking
2. Model performance rankings
3. Educational quality experiments
4. Prompt optimization experiments
5. Held-out dataset evaluation
6. Cost-performance optimization
7. Large-scale model comparisons
8. Extensive evaluation dashboards

The architecture and interfaces required to support these capabilities later are
preserved. Ordinary engineering tests (adapter behaviour, orchestration, 
validation, retries, errors, configuration, persistence) remain mandatory.

## 6. Verification Status

**No evaluation was executed in Stage 0.** The modules were later declared and
compiled on 2026-11-24, but this remains a methodology document for a deferred
subsystem, not a report of results.

| Check | Current status |
|---|---|
| `cargo check` / `cargo test` | **Passed** with Rust 1.100.0; mock-only tests |
| Evaluation implementation | Declared and compiled; no dataset or evaluation run |
| 11 evaluation dimensions | Design intent only; `ExperimentEvaluation` has six optional fields |
| Full educational evaluation | 0 (deliberately deferred; 8 items) |
| AI-based evaluation as sole judge | 0 (explicitly prohibited) |
| Live model calls | 0 (no provider adapter) |

## 7. To Support Stage 5

- Define datasets and durable experiment storage before running any experiment.
- Ordinary engineering tests remain mandatory as the harness evolves.
- Do not fabricate performance results or claim models have been evaluated.
- Document the 8 deferred items and the conditions under which they may be
  resumed.
- Design human-review processes for substantive educational assessment.
- Ensure every AI-influenced educational record carries `Provenance` with
  `OriginKind` and `ValidationStatus`.
- Create comparison report generation from stored `ExperimentRun` records.