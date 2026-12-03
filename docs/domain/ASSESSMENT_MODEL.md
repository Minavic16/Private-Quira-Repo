# Quira Assessment Model

**Status:** historical Phase 2 design and code baseline for question, version,
session, response and interpretation structures. No item selection, adaptive
assessment or deterministic grading engine is implemented. Current implementation
status, including integration and verification, is authoritative in
[`README.md`](../../README.md).
**Last reviewed:** 2026-11-27.

Assessment exists to produce evidence for a learning objective, not to rank
learners or generate a score. Every question must be traceable to an objective,
an assessment purpose, expected evidence and explicit criteria.

---

## 1. Question design requirements

A published question version carries:

| Field | Purpose |
| --- | --- |
| `objective_id` | The learning objective the item can evidence |
| `assessment_purpose` | Diagnostic, formative, summative, retention or transfer |
| `expected_evidence` | What a response is intended to reveal |
| `criteria` | At least one criterion, at least one marked required, each tied to a mastery dimension |
| `acceptable_answers` | Exact, one-of, numeric with tolerance, or rubric |
| `cognitive_demand` | Bloom's revised process: remember, understand, apply, analyze, evaluate, create |
| `task_complexity` | 1–5, a property of the task |
| `complexity_rationale` | Why the task has that complexity |
| `content_hash` | Lowercase SHA-256 of the version content |
| `published_at` | RFC 3339 UTC |

Bloom's cognitive demand is **not** a difficulty scale. A “remember” item can be
hard because of an unfamiliar representation; a “create” item can be scaffolded
and easy. Task complexity is separate. Neither is the learner's experienced
difficulty, which belongs in evidence and conditions.

Phase 2 does not calculate item difficulty from response data. A future
calibration process must not reinterpret Bloom's level as difficulty.

---

## 2. Question identity and versions

```text
Question (stable identity, publication state)
   └── QuestionVersion 1  (immutable)
   └── QuestionVersion 2  (immutable, supersedes 1)
   └── QuestionVersion 3  ...
```

- `Question` has a unique `question_key`, an objective and a status.
- `QuestionVersion` is immutable once published. It has a version number unique
  per question, a content hash, and an optional `supersedes_version_id`.
- `assessment_criteria` belong to the exact version and are append-only.
- The database enforces that a version's objective matches its question through
  `FOREIGN KEY (question_id, objective_id)`.
- A version cannot claim two predecessors: `supersedes_version_id` is unique
  when present.
- Content changes require a new version. The old version remains readable.

### Publication lifecycle

```text
draft ──► in_review ──► published ──► retired
              │             │
              └─────────────┴──► in_review  (revise)
```

- A question cannot be published directly from draft.
- A published question may be reopened for revision (`in_review`) so that a new
  version can supersede the current one.
- A question may be retired from review or publication.
- Retiring a question does not modify historical responses.

### The version-change invariant

A response stores `question_version_id`. It does not store a mutable pointer to
“the current question”. Therefore:

1. A learner answers version 1.
2. The author reopens the question and publishes version 2 with a different stem,
   hash or acceptable answers.
3. The historical response still references version 1 and the exact content the
   learner saw.
4. Version 2 supersedes version 1 for future assessment; it does not reinterpret
   past evidence.

The Phase 2 record reports coverage in
`services/api/tests/educational_edge_cases.rs`:
`revising_a_question_does_not_change_historical_assessment_records`. Stage 0 did
not re-execute it.

---

## 3. Assessment purposes

| Purpose | Intended use | Additional requirement |
| --- | --- | --- |
| `diagnostic` | Investigate a possible gap, misconception or prerequisite issue | Evidence should support investigation, not a final label |
| `formative` | Check understanding during learning | Feedback-oriented; not a mastery claim on its own |
| `summative` | Evaluate achievement after instruction | Still requires objective-specific criteria and evidence |
| `retention` | Check performance after a delay | Positive measured `delay_since_instruction_seconds` |
| `transfer` | Apply knowledge in a different context | Non-empty `transfer_context` |

Purpose is not inferred from the question type. A multiple-choice item can be
diagnostic, formative or summative; the intended evidence and conditions decide.
The database and domain reject retention without a delay and transfer without a
context.

---

## 4. Acceptable answers and criteria

`AcceptableAnswer` is a tagged union:

- `exact` — one exact value;
- `one_of` — a non-empty set of acceptable values;
- `numeric` — finite value with non-negative tolerance;
- `rubric` — a described constructed-response standard.

These are design-time statements of what counts as acceptable. They do not by
themselves implement grading. Deterministic grading for exact, one-of and numeric
answers is a future application workflow. Rubrics require interpretation and
possibly AI assistance, with human validation before consequential conclusions.

`AssessmentCriterion`:

- names a mastery dimension;
- contains the observable criterion;
- marks whether it is required;
- has a unique display order within the version.

Every version needs at least one criterion and at least one required criterion.
This prevents a question from existing without a stated basis for interpreting a
response.

`QuestionEvidenceRequirement` in `domain/contracts.rs` expresses the same idea
for operational contracts: dimension, expected evidence and cognitive demand. It
is a contract, not a score.

---

## 5. Conditions

Assessment conditions are recorded because performance and competence are not the
same thing.

`AssessmentConditions` includes:

- timed and optional positive time limit;
- supervised;
- notes allowed;
- environment notes.

The database stores these as relational columns plus an optional JSONB `context`
for additional structured context. A timed assessment without a positive limit
is invalid. Conditions travel with the assessment session and can be copied into
evidence conditions.

Conditions can explain a difference in performance. They do not excuse it
automatically, and they do not turn a low score into a gap.

---

## 6. Sessions

A `LearningSession` owns the lifecycle:

```text
planned ──► active ──► completed
   │           │  ▲
   │           ▼  │
   │         paused
   └────────────► abandoned
```

- Only `planned → active`, `active ↔ paused`, and completion/abandonment from
  valid states are allowed.
- Completed and abandoned are terminal.
- `LearningSessionKind` is study, practice, assessment, retention or transfer.
- `AssessmentSession` is an optional one-to-one extension of a learning session.
  It records purpose and conditions, not a second independent lifecycle.
- Completion records `completed_at`; it cannot be completed twice.
- A response may reference an assessment session only if that assessment session
  belongs to the same learning session, enforced by a composite foreign key.

No session-scheduling or next-action policy is implemented. The types make the
states explicit so a future engine cannot invent transitions silently.

---

## 7. Responses

```text
draft ──► submitted
  │
  └─────► voided
```

- A draft may be edited or voided with a reason.
- Submission requires a timestamp and a non-empty answer (text or selected
  options).
- Submitted responses are immutable through the domain API and the database.
- Voided responses are immutable.
- A correction is a new response with `supersedes_response_id`.
- `client_mutation_id` provides offline idempotency, unique per learner.
- Attempt number is bounded and unique per session/version.

A response records what the learner chose or wrote. It does not record whether it
was correct. Correctness belongs to an interpretation, and the interpretation
must preserve its own validation and provenance.

---

## 8. Interpretations

`ResponseInterpretation` is the bridge from an answer to evidence.

It records:

- response ID;
- interpretation type (answer correctness, reasoning quality, misconception
  signal, prerequisite gap, execution error, forgetting, interpretation
  difficulty, other);
- outcome and rationale;
- optional confidence;
- cited evidence IDs;
- provenance (human, AI, deterministic or imported);
- validation status and notes;
- optional superseded interpretation.

Rules:

- Interpretations are append-only.
- AI interpretations can be stored as `structurally_validated` but are not
  conclusive until human validation.
- Duplicate cited evidence IDs are rejected because they would overstate the
  basis.
- A correction creates a new interpretation with `supersedes_id`.

A deterministic grader may produce an interpretation with origin `deterministic`
and validation `deterministically_validated`. An AI interpreter may propose one,
but a consequential competence or gap conclusion still needs human validation.

---

## 9. From response to evidence

Not every response needs an evidence record. The intended path is:

```text
response
   │
   ├── deterministic or AI interpretation
   │
   ▼
evidence record
   ├── objective
   ├── mastery dimension
   ├── classification (competence / gap / insufficient)
   ├── direction and basis
   ├── conditions, delay, transfer context
   ├── validation and provenance
   └── optional supersession
```

One response may produce zero, one or several evidence records for different
dimensions, but a single observation cannot be competence or a gap. The evidence
layer, not the question layer, decides how a response bears on an objective.

This separation allows the same response to support conceptual understanding
while remaining insufficient for procedural fluency, retention or transfer.

---

## 10. What Phase 2 does not implement

- Item selection, sequencing or adaptive questioning.
- A question bank import or authoring UI.
- Deterministic grading execution.
- Rubric scoring, AI interpretation calls or prompt execution.
- Assessment session scheduling.
- Timing enforcement during a session.
- Scoring, percentages or grade boundaries.
- Item difficulty calibration or discrimination indices.
- Exposure control, cheating detection or proctoring.
- Learner-facing assessment APIs.

The schema and domain types are the foundation for those workflows, not a
substitute for them. Adding adaptive selection or AI interpretation requires
later-stage contracts and evaluation; AI is deferred to Stage 5.

---

## 11. Invariants

1. Every question version has an objective, purpose, expected evidence, at least
   one required criterion, acceptable answers, cognitive demand and complexity
   rationale.
2. Bloom's cognitive demand and task complexity are independent.
3. A published version is immutable; changes create a new version.
4. A response references the exact version presented and is immutable once
   submitted.
5. A question change cannot alter a historical response or its evidence.
6. Retention requires a measured delay; transfer requires a different context.
7. Conditions are recorded, not inferred after the fact.
8. A response is an observation, not a correctness verdict or mastery claim.
9. AI interpretations remain provisional until human validation.
10. No assessment purpose implies a universal score.

---

## 12. Implementation status

| Capability | Status |
| --- | --- |
| Question/version/criteria/answer types | Implemented; library tests passed 2026-11-24 |
| Question lifecycle including revision | Implemented; library and edge-case tests passed 2026-11-24 |
| Session and assessment-session types | Implemented; library and edge-case tests passed 2026-11-24 |
| Response lifecycle and idempotency key | Implemented; library and edge-case tests passed 2026-11-24 |
| Response interpretation type | Implemented; library and edge-case tests passed 2026-11-24 |
| PostgreSQL tables and constraints | PGlite execution passed; native PostgreSQL execution pending |
| Learner/assessment HTTP endpoints | Not implemented; native authentication approved but not built |
| Deterministic grading | Not implemented |
| AI interpretation | Not implemented |
| Adaptive selection | Deferred beyond the MVP |
| Flutter assessment UI | Not implemented |

The OpenAPI document currently exposes only curriculum reference data. Learner,
response and assessment mutations must wait for the native authentication,
ownership enforcement and Content/Learning Engine paths approved in
`DECISIONS.md` (D-020, D-022, D-023). The direction is approved; the
implementation does not exist.
