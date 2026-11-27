# Quira Mastery Model

**Status:** historical Phase 2 conservative evaluator. It exists in
`services/api/src/domain/mastery.rs` (with the shared dimension vocabulary in
`dimension.rs`) and the mastery tables in the Phase 2 migration. No mastery HTTP
endpoint or learner-facing mastery display exists. Current implementation status,
including integration and verification, is authoritative in
[`README.md`](../../README.md).
**Last reviewed:** 2026-11-27.

Mastery is an evidence-linked decision about one learner, one objective and
specific dimensions. It is never a universal percentage, a streak or a count of
correct answers.

---

## 1. Principles

1. **Objective-specific.** A learner can have mastery of “solve a quadratic by
   factorisation” without having mastery of “model and solve quadratic word
   problems”.
2. **Dimension-specific.** Conceptual understanding, procedural competence,
   application, analysis, transfer, retention and independence are evaluated
   separately.
3. **Evidence-linked.** Every evaluation stores the exact evidence IDs it used.
4. **Independent.** A mastery claim requires at least two independent validated
   observations across at least two sessions, even if a criterion asks for one.
5. **Conservative.** Missing evidence and conflicting evidence produce explicit
   statuses, never an optimistic guess.
6. **Versioned.** Criteria and policy versions are retained with the decision.
7. **Immutable.** A new evaluation supersedes an old one; the old decision stays
   readable.

No single number can satisfy these principles. `mastery_percentage` is therefore
prohibited by schema test and design.

---

## 2. Dimensions

| Dimension | What it means | Example evidence |
| --- | --- | --- |
| `conceptual_understanding` | Explains why a principle or method works | A learner explains why both roots satisfy the equation |
| `procedural_competence` | Executes a procedure accurately and fluently | Two independent correct solutions using a valid method |
| `application` | Uses knowledge in a problem that requires selection or modelling | Applies factorisation to a novel context |
| `analysis_reasoning` | Decomposes a problem, compares approaches or justifies a decision | Explains why one method is valid and another is not |
| `transfer` | Applies knowledge in a different context or representation | Uses the same structure in an unfamiliar word problem |
| `retention` | Demonstrates knowledge or skill after a delay | A delayed reassessment after the specified interval |
| `independence_reliability` | Performs without inappropriate support and consistently across occasions | Unsupported work across sessions, without hints |

Not every objective requires every dimension. Criteria select the dimensions that
matter for that objective. A dimension with no criterion is not silently treated
as met.

---

## 3. Criteria

`MasteryCriterion` contains:

- objective ID;
- dimension;
- human-readable criterion;
- required evidence count (1–100);
- required distinct sessions (1–100, not greater than evidence count);
- optional minimum delay in seconds;
- whether a different transfer context is required;
- policy version.

Rules:

- Retention criteria require a positive minimum delay.
- Transfer criteria must require a different context.
- Criteria must belong to the evaluated objective.
- The current Rust type is a criterion value rather than a persisted aggregate;
  `mastery_criteria` adds an ID, archive timestamp and uniqueness per
  `(objective_id, dimension, policy_version)`.
- The database stores criterion IDs on dimension evaluations so a future
  evaluation writer can preserve which criterion was applied.

A criterion is not a score threshold. It states what evidence is required.

---

## 4. Evaluation

`MasteryEvaluation::evaluate` takes immutable evidence and explicit criteria. It
never accepts a caller-supplied mastery status.

### Step 1 — validate inputs

- policy version non-empty;
- evaluation timestamp RFC 3339 UTC;
- criteria non-empty (otherwise return `insufficient_evidence` with no dimension
  evaluations);
- every criterion belongs to the objective.

### Step 2 — select active evidence

Only records that satisfy all of these are considered:

- same learner;
- same objective;
- conclusive validation (`human_validated` or
  `deterministically_validated`);
- not superseded by another record.

`insufficient_evidence` records remain in the evidence history but do not count
towards mastery. Unvalidated or provisional records cannot be used.

### Step 3 — evaluate each criterion

For each dimension:

- **supporting** records are `demonstrated_competence`;
- for retention, supporting records must meet the criterion's minimum delay;
- for criteria requiring transfer context, supporting records must have a
  non-empty context;
- **contradicting** records are `identified_gap`;
- distinct sessions are counted only from supporting records.

The dimension status is:

| Condition | Status |
| --- | --- |
| Supporting and contradicting both exist | `conflicting_evidence` |
| Supporting count and distinct sessions meet the criterion | `met` |
| Contradicting exists and no supporting | `not_met` |
| Anything else | `insufficient_evidence` |

### Step 4 — decide the objective status

```text
any dimension conflicting        → conflicting_evidence
all dimensions met
  and total supporting ≥ 2
  and distinct sessions ≥ 2      → mastered
any dimension insufficient       → insufficient_evidence
otherwise                        → not_mastered
```

The two-observation, two-session rule is applied globally even when a criterion
asks for fewer. This is the safeguard against “one correct answer = mastery”.

### Step 5 — retain the decision

The evaluation records:

- status and rationale;
- policy version and evaluation time;
- per-dimension status, evidence count, distinct-session count and rationale;
- evidence IDs used.

The database additionally links each evaluation to the exact evidence rows and
the criterion applied. Evaluations are append-only; a new one supersedes.

---

## 5. Status meanings

| Status | Meaning | What it does not mean |
| --- | --- | --- |
| `mastered` | All required dimensions met with independent validated evidence | Permanent knowledge or guaranteed transfer |
| `not_mastered` | Sufficient validated evidence shows the objective is not yet met | A confirmed misconception or a permanent label |
| `insufficient_evidence` | The evidence does not justify either conclusion | Failure, absence of knowledge or a zero score |
| `conflicting_evidence` | Support and contradiction coexist | An average or a tie to be broken by preference |

`not_mastered` is deliberately distinct from `insufficient_evidence`. A learner
who has had enough opportunities and still cannot meet the criterion is not the
same as a learner who has barely been observed.

`conflicting_evidence` is a request for investigation, not a final judgement.

---

## 6. Why one answer cannot create mastery

The evaluator enforces two independent safeguards:

1. **Evidence construction:** a single observation can only be
   `insufficient_evidence`.
2. **Mastery evaluation:** even if a criterion asks for one record, the objective
   cannot be `mastered` without at least two supporting records across two
   sessions.

A correct answer to a difficult question is still one observation. Task
complexity does not substitute for evidence of understanding, retention or
transfer. The nine educational edge-case tests, including
`a_correct_answer_to_a_difficult_question_does_not_establish_understanding`,
passed on 2026-11-24. The PGlite invariant suite also confirms that mastery
requires two independent supporting observations and rejects cross-learner
evidence.

Likewise, two correct answers in the same session do not establish independence.
The sessions are counted, not the raw number of attempts.

---

## 7. Context-specific competence

A learner may be competent in a routine symbolic context and struggle in an
unfamiliar representation. Phase 2:

- records a `context_label` in evidence conditions;
- keeps both supporting and contradicting records;
- reports the dimension as `conflicting_evidence` rather than pooling them into a
  percentage;
- leaves both records available for inspection.

Phase 2 does **not** produce separate mastery evaluations per context. That is a
later policy question: whether mastery is context-scoped, whether transfer is
defined by the difference between contexts, and how many contexts are required.
Until then, conflict is the honest conservative result. This is documented as a
deferral, not silently averaged.

---

## 8. Retention

Retention is not “did well on the topic earlier”.

- Retention evidence requires `delay_since_instruction_seconds`.
- A retention criterion requires a positive minimum delay.
- Immediate performance can be recorded but cannot satisfy the criterion.
- A delayed correct answer still needs independence, validation and the required
  evidence count.

The system does not yet schedule delayed assessments or compute forgetting
curves. It can represent the evidence and evaluate a criterion when the evidence
exists.

---

## 9. Transfer

Transfer is not “another question on the same objective”.

- Transfer evidence requires `transfer_context`.
- A transfer criterion requires a different context.
- Conceptual understanding or procedural evidence cannot satisfy a transfer
  criterion.
- A CDG relationship may suggest a transfer opportunity, but the graph edge is
  not proof that transfer occurred.

Phase 2 can evaluate transfer evidence when supplied. It does not select transfer
tasks, decide how different a context must be, or infer transfer from accuracy
alone.

---

## 10. Conflict and uncertainty

Conflict is preserved at three levels:

1. `EvidenceSummary` reports `conflicting_evidence`.
2. `MasteryDimensionEvaluation` reports `conflicting_evidence`.
3. `MasteryEvaluation` reports `conflicting_evidence` if any dimension conflicts.

No layer deletes the inconvenient record or chooses a winner. A future
investigation workflow will decide whether the conflict is explained by
conditions, a misconception, a prerequisite gap, a question defect or insufficient
evidence. Phase 2 provides the data, not the resolution policy.

An AI recommendation cannot resolve the conflict by assertion. It would need
provenance, validation and evidence, and an AI-origin conclusion would still
require human validation.

---

## 11. Policy versioning

- Every criterion has a `policy_version`.
- Every evaluation takes a policy version and records it.
- Changing evidence requirements requires a new policy version, not an edit to a
  historical decision.
- A new evaluation supersedes the old one; the old decision and its policy
  remain readable.
- Dashboard or API code must display the policy version or make it available for
  audit.

This prevents a later policy change from silently rewriting what “mastered”
meant last month.

---

## 12. What is not implemented

- A mastery computation workflow or endpoint.
- Criteria authoring or approval UI.
- Per-context mastery policies.
- Numerical knowledge tracing, item response theory or Bayesian mastery.
- Decay, forgetting curves or automatic re-evaluation.
- Cross-objective aggregation or a global learner score.
- Confidence calibration for mastery decisions.
- AI-generated mastery explanations.
- Learner-facing progress displays.
- Notifications or study recommendations.

These are later-stage concerns, beyond the MVP. Any future algorithm must preserve the
objective/dimension specificity, evidence links, historical decisions and the
prohibition on universal percentages.

---

## 13. Implementation status

| Capability | Status |
| --- | --- |
| Seven mastery dimensions | Implemented in source |
| Criteria validation | Implemented; library tests passed 2026-11-24 |
| Conservative evaluator | Implemented; library and edge-case tests passed 2026-11-24 |
| Append-only evaluation schema | PGlite execution passed; native PostgreSQL execution pending |
| Evaluation persistence adapter | Not implemented |
| Mastery API | Not implemented |
| Mastery UI | Not implemented |
| Numerical mastery model | Deliberately deferred |

See [`LEARNER_EVIDENCE_MODEL.md`](LEARNER_EVIDENCE_MODEL.md) for how evidence is
produced and [`DOMAIN_CONTRACTS.md`](DOMAIN_CONTRACTS.md) for the evaluation
input contract.
