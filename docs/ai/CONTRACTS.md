# AI Contracts — Quira

**Status:** Existing design and implementation spike, intentionally deferred
(2026-11-19). The contract constants and generic envelope exist in
`services/api/src/domain/contracts.rs`, but there are **no three explicit
workload schemas** and no integrated orchestration. This document describes
intended contracts, not verified execution. See [`README.md`](../../README.md)
and [`ROADMAP.md`](../../ROADMAP.md) Stage 5.

## 1. Purpose

Versioned contracts separate **operational validation** (schema adherence, shape
validation) from **educational evaluation** (correctness, reasoning quality,
prohibited conclusions). A response may pass JSON schema validation but still be
educationally incorrect — this distinction is fundamental to Quira's architecture.

## 2. Contract Version Constants

Six contract version constants are defined in
`services/api/src/domain/contracts.rs`. A version constant is not a complete
workload schema; the three initial workload schemas described later in this
document are design intent and are not implemented as separate types.

| Constant | Meaning | Associated Workload |
|---|---|---|
| `quira.domain.v1` | Domain general contract | General use, fallback. |
| `quira.ai.interpretation.v1` | AI interpretation contract | Student-response interpretation. |
| `quira.diagnosis.v1` | Misdiagnosis contract | Misconception diagnosis. |
| `quira.assessment.v1` | Assessment contract | Adaptive follow-up questioning. |
| `quira.evidence.v1` | Evidence contract | Evidence recording and classification. |
| `quira.mastery.v1` | Mastery criterion contract | Mastery evaluation per objective/dimension. |

## 2. `ContractEnvelope<T>`

```rust
pub struct ContractEnvelope<T> {
    pub contract_version: String,
    pub provenance: Provenance,
    pub payload: T,
}
```

Separates three concerns:

| Field | Purpose |
|---|---|
| `contract_version` | The versioned contract identifier (e.g. `"quira.ai.interpretation.v1"`). Must be non-empty and validated. |
| `provenance` | `Provenance` — where the payload came from (`OriginKind`, `ValidationStatus`, provider/model if AI-origin). Records that AI output is not a verified fact. |
| `payload` | The actual data (interpretation, diagnosis, assessment, etc.). |

### `ContractEnvelope::new(contract_version, provenance, payload) -> Result<Self, DomainError>`

Validates:
- `contract_version` is non-empty.
- `provenance` passes `provenance.validate()`.

## 3. Workload-Specific Contracts

### 3.1 `quira.ai.interpretation.v1` — Student-Response Interpretation

**Input schema** (what the orchestration sends):
- `question_version_id`: exact question version identifier.
- `learning_objective`: the objective the question targets.
- `student_response`: the learner's submitted response.
- `assessment_context`: rubric, expected answers, assessment purpose.
- `response_type`: `InterpretationType` (answer_correctness, reasoning_quality, etc.).

**Output schema** (what the model returns, validated via `ResponseInterpretation`):
- `interpretation_type`: the type of interpretation.
- `outcome`: string description of the interpretation (correct, partial, ambiguous, etc.).
- `confidence`: optional `Confidence` score.
- `rationale`: string explanation of the interpretation.
- `cited_evidence_ids`: Vec<EntityId> — evidence records this interpretation cites.

**Prohibited conclusions** (enforced by domain constructors, not contracts alone):
- Cannot automatically diagnose a misconception from the response alone.
- Outcome must not be "misconception" without supporting evidence.
- AI-origin interpretations cannot be treated as conclusive until human validated.

### 3.2 `quira.diagnosis.v1` — Misconception Diagnosis

**Input schema**:
- `question`: the question presented to the learner.
- `learning_objective`: the objective the question targets.
- `student_response`: the learner's response.
- `response_interpretation`: the interpretation of the response (from `quira.ai.interpretation.v1`).
- `learner_evidence`: existing evidence records for the learner.
- `prerequisite_info`: what prerequisites the learner should have.
- `assessment_context`: overall assessment context.

**Output schema** (via `DiagnosticFinding`):
- `finding_type`: `Misconception`, `prerequisite_gap`, `execution_error`, 
  `forgetting`, `interpretation_difficulty`, `other`, or `insufficient_evidence`.
- `label`: string label for the finding.
- `status`: `HypothesisStatus` (proposed, under_investigation, supported, rejected, inconclusive).
- `confidence`: optional `Confidence`.
- `rationale`: string rationale for the finding.
- `source_interpretation_id`: optional EntityId of the source interpretation.

**Prohibited conclusions** (enforced by domain):
- A hypothesis is not a confirmed finding.
- AI-generated hypotheses remain explicitly uncertain (`HypothesisStatus::Proposed` 
  or `UnderInvestigation` until human validated).
- `DiagnosticFinding::confirm()` requires human validation for AI origin and 
  >= 2 conclusive evidence records.

### 3.3 `quira.assessment.v1` — Adaptive Follow-Up Questioning

**Input schema**:
- `learning_objective`: the original objective.
- `original_question`: the question already asked.
- `student_response`: the learner's response.
- `response_interpretation`: interpretation of the response.
- `diagnostic_hypotheses`: optional competing hypotheses.
- `learner_evidence`: existing evidence.

**Output schema** (via `AdaptiveFollowUpQuestion`):
- `proposed_question`: the follow-up question text.
- `intended_learning_objective`: the objective this question targets.
- `purpose`: why this question is being asked (which uncertainty it investigates).
- `hypothesis_being_investigated`: which diagnostic hypothesis the question aims to distinguish.
- `expected_evidence`: what evidence the response should provide.
- `evaluation_criteria`: how possible responses affect the next instructional decision.
- `response_affect_decision`: explanation of how different responses change the next step.

**Formats supported**: single-choice, multiple-choice, short-answer, numeric.

### 3.4 `quira.evidence.v1` — Evidence Recording

**Input schema**:
- `response_id`: the response being evidenced.
- `interpretation_id`: optional interpretation citing this evidence.
- `classification`: `EvidenceClassification` (demonstrated_competence, identified_gap, insufficient_evidence).
- `basis`: `EvidenceBasis` (single_observation, multiple_observations, diagnostic_investigation, human_review).
- `direction`: `EvidenceDirection` (supports, contradicts, inconclusive).
- `context_label`: optional string label for the evidence context.
- `delay_seconds`: optional i64 for retention evidence delay.
- `requires_transfer_context`: boolean.

**Output schema** (evidence record):
- All input fields plus: `id`, `created_at`, `updated_at`, `owner_learner_id`.

**Provenance**: every evidence record carries `OriginKind` and `ValidationStatus`.

### 3.5 `quira.mastery.v1` — Mastery Criterion

**Input schema** (via `MasteryCriterion::new`):
- `objective_id`: the learning objective.
- `dimension`: `MasteryDimension` (7: conceptual_understanding, procedural_competence, application, analysis_reasoning, transfer, retention, independence_reliability).
- `criterion`: string describing the criterion.
- `required_evidence_count`: u32 (1-100).
- `required_distinct_sessions`: u32 (1-100, must not exceed evidence_count).
- `minimum_delay_seconds`: optional i64 (required for `Retention` dimension, must be > 0).
- `requires_transfer_context`: boolean.
- `policy_version`: string (non-empty).

**Output schema** (mastery evaluation result):
- `objective_id`, `dimension`, `criterion`, `policy_version`.
- `evidence_count`: how many evidence records satisfy the criterion.
- `distinct_sessions_count`: how many distinct sessions the evidence comes from.
- `met`: boolean (whether the criterion is met).
- `status`: `Met`, `NotMet`, `InsufficientEvidence`, `ConflictingEvidence`.

**Constraints** (enforced by `MasteryCriterion::new`):
- `required_evidence_count` in [1, 100].
- `required_distinct_sessions` in [1, 100] and <= `required_evidence_count`.
- If `dimension == Retention`, `minimum_delay_seconds` must be `Some(d)` where `d > 0`.
- `criterion` and `policy_version` must be non-empty.

## 4. `ContractEnvelope` Validation Flow

1. **Caller constructs** `ContractEnvelope::new(version, provenance, payload)`.
2. **`DomainError::Required`** if `contract_version` is empty.
3. **`provenance.validate()`** checks:
   - `ValidationStatus::is_conclusive()` — only `HumanValidated` or 
     `DeterministicallyValidated` are conclusive.
   - `OriginKind` is recorded (AI origin never treated as verified fact).
4. **Envelope is valid** and can be passed to domain constructors or orchestration.

## 5. Key Distinction: Schema Validity ≠ Educational Correctness

This is the fundamental architectural principle:

- **Schema validity**: A response passes JSON schema/contract validation if it has
  the right fields, types, and structural constraints. This is deterministic and
  enforced by `validate_against_contract()` in the orchestration.

- **Educational correctness**: Whether the AI output is factually/educationally
  correct for the given context. This is a substantive assessment, not a
  structural check. The infrastructure does not auto-judge this; the domain
  layer may raise `DomainError::UnvalidatedAiConclusion` if an AI-generated
  conclusion is presented without human validation.

**Example:** A student response "2 + 2 = 5" to a math question may pass structural
validation if the contract only checks for a `response_text` field, but it is
educationally incorrect. The domain constructor `ResponseInterpretation::new()` would
flag this via the outcome/confidence fields, not the contract.

## 6. Verification Status

**No contract/orchestration verification was performed in Stage 0.** The
contract constants and envelope types live in a declared domain module, but no
AI workload contract execution exists.

| Check | Current status |
|---|---|
| `cargo check` / `cargo test` | **Not run in Stage 0**; no Rust toolchain |
| Contract envelope tests | Historical claim only; not re-executed |
| Three workload schemas | **Not implemented**; version constants and a generic envelope exist |
| Live model calls | 0 (no provider adapter) |
| Provider-agnostic constants | Present (6 version constants; no model IDs) |

## 7. To Support Stage 5

- Define explicit input/output schemas for each workload, rather than relying on
  the generic envelope.
- Ensure domain constructors enforce educational invariants alongside contract
  adherence.
- Add integration tests with concrete adapter outputs after the modules are
  declared.
- Add datasets and evaluation reports; do not claim contract execution from
  static type existence.
- Resolve O-006 (AI data handling) before production contract enforcement.