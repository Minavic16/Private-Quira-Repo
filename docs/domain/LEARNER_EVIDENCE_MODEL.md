# Quira Learner Evidence Model

**Status:** historical Phase 2 model. This is the educational record of record.
Current implementation status, including integration and verification, is
authoritative in [`README.md`](../../README.md).
**Last reviewed:** 2026-11-27.

The evidence model exists to prevent three common failures:

1. treating a correct answer as mastery;
2. treating one wrong answer as a confirmed gap;
3. hiding disagreement behind an average.

It separates an observation, an interpretation, a piece of evidence and a
diagnostic finding. Each has a different basis and a different level of
justification.

---

## 1. The four levels

| Level | Question answered | Example | Authority |
| --- | --- | --- | --- |
| Observation | What did the learner do? | “Selected x = 2 only.” | Recorded fact about a response |
| Interpretation | What might that mean? | “The learner may have ignored the second root.” | A claim, possibly uncertain |
| Evidence | How does it bear on this objective and dimension? | “Contradicts procedural competence, application dimension, one observation.” | Classified, sourced, validated record |
| Finding | What pattern is confirmed? | “Repeated omission of the second root across two independent tasks.” | Requires multiple usable evidence records and validation |

A response is not evidence. An interpretation is not evidence. Evidence is not a
diagnosis. A diagnosis is not a permanent label.

```text
response ──► interpretation ──► evidence ──► hypothesis ──► finding
   │              │                 │                          │
   └──────────────┴─────────────────┘                          ▼
                    cited by                          intervention
```

The relationships are implemented by `responses`,
`response_interpretations`, `evidence_records`, `misconception_hypotheses`,
`diagnostic_findings` and their join tables. The Rust types are in
`response.rs`, `interpretation.rs`, `evidence.rs` and `diagnosis.rs`.

---

## 2. Evidence classifications

There are exactly three foundational classifications.

| Classification | Meaning | Minimum basis |
| --- | --- | --- |
| `demonstrated_competence` | The learner has shown the objective-level capability under the recorded conditions | Multiple observations or a stronger basis; conclusive validation; direction `supports` |
| `identified_gap` | The learner has shown a specific, reproducibly evidenced difficulty | Multiple observations or a stronger basis; conclusive validation; direction `contradicts` |
| `insufficient_evidence` | Something was observed, but it does not justify either conclusion | A single observation is allowed |

The third classification is not a failure state to be eliminated. It is the
honest result for most early observations and for any objective where the
required evidence has not accumulated.

A raw wrong answer is stored as `insufficient_evidence` with direction
`contradicts`. It contributes to a conflict signal and may prompt investigation,
but it does not by itself become an `identified_gap`.

### Direction

- `supports` — the observation is consistent with the objective being met.
- `contradicts` — the observation is inconsistent with the objective being met.
- `inconclusive` — the observation does not discriminate.

Direction and classification must agree. Competence cannot contradict the
objective; a gap cannot support it.

### Basis

| Basis | Use |
| --- | --- |
| `single_observation` | A raw observation; cannot establish competence or a gap |
| `multiple_observations` | Two or more related observations reviewed together |
| `diagnostic_investigation` | Evidence produced by a deliberate diagnostic follow-up |
| `human_review` | A human reviewed the work directly |
| `imported_verified` | Verified prior evidence imported with provenance |

A higher basis label is a claim about process, not a shortcut. The system must
not label a single answer as `multiple_observations`.

---

## 3. Validation and uncertainty

Every evidence record carries:

- `validation_status`: `unvalidated`, `structurally_validated`,
  `human_validated`, `deterministically_validated` or `rejected`;
- optional `confidence` in `0.0..=1.0`;
- `provenance`: origin, provider/model for AI, contract version, optional prompt
  and activity IDs, and a UTC creation time.

Only `human_validated` and `deterministically_validated` are conclusive.

Rules:

- `structurally_validated` means the output satisfied a schema. It does **not**
  mean the educational claim is true.
- AI-origin competence or gap evidence requires `human_validated`. A model cannot
  certify its own conclusion.
- `rejected` evidence is preserved, not deleted. It may explain why an earlier
  conclusion was withdrawn.
- Confidence is optional because deterministic observations often do not need a
  probability. When present, it is not averaged into a mastery percentage.

The PostgreSQL constraints repeat these rules so an adapter bug cannot silently
create an AI-certified gap. The domain constructors enforce them first.

---

## 4. Context and assessment conditions

`EvidenceConditions` records the circumstances that make two performances
comparable or different:

- timed;
- supervised;
- notes allowed;
- environment description;
- optional `context_label` (`routine_symbolic`,
  `unfamiliar_word_problem`, `graphical_representation`, and so on);
- observed factors (fatigue, interruption, language support, and similar).

`context_label` was added after the context edge case was tested. It is a short
stable label inside the structured `conditions` JSONB, not a free-text excuse.
It lets the system preserve “competent in routine symbolic work, struggling in an
unfamiliar word problem” without collapsing both into one number.

The same idea appears at assessment level:

- `assessment_purpose` distinguishes diagnostic, formative, summative,
  retention and transfer;
- `AssessmentConditions` records timing, supervision, notes and environment;
- `delay_since_instruction_seconds` and `transfer_context` are mandatory for
  retention and transfer respectively.

Assessment conditions are part of the evidence, not metadata to be discarded
after grading.

---

## 5. Independence

Evidence must be independent enough to support the claim.

- Evidence normally references the learning session in which the observation
  occurred. Imported or human-review evidence may omit a session, but it cannot
  supply the independent-session requirement for mastery.
- Mastery requires at least two distinct sessions, even if a criterion asks for
  fewer.
- Repeating the same question in one session does not satisfy independence.
- A response cites the exact question version. A later version cannot be used to
  reinterpret what the learner actually saw.
- `context_label` keeps repeated performances in different contexts identifiable;
  the current evaluator treats simultaneous support and contradiction as a
  conflict rather than pooling them.

Independence is a necessary condition, not a guarantee of quality. Two sessions
of the same low-level recall task do not establish transfer.

---

## 6. Conflicting evidence

Conflicting evidence is a valid result.

- `EvidenceSummary` reports `conflicting_evidence` when active evidence contains
  both supporting and contradicting directions.
- `MasteryEvaluation` reports `conflicting_evidence` when supporting and
  contradicting evidence coexist for a dimension.
- Both sides remain queryable; neither is deleted or overwritten.
- The correct next action is investigation, not choosing the more convenient
  record.

Example: a learner solves routine symbolic quadratics correctly in two sessions
but fails two unfamiliar word problems. The evidence model preserves four
records, two context labels and a conflict. It does not report “75% mastery”.

---

## 7. Retention and transfer

Retention and transfer are separate dimensions, not bonus points.

### Retention

- Evidence must have `delay_since_instruction_seconds`.
- A mastery criterion for retention must set a positive `minimum_delay_seconds`.
- Immediate performance can be recorded, but it does not satisfy a delayed
  retention criterion.
- Domain constructors reject retention evidence without a measured delay.

### Transfer

- Evidence must describe `transfer_context`.
- A transfer mastery criterion must set `requires_transfer_context`.
- The evaluator only counts transfer evidence that carries a context.
- A graph relationship or a similar-looking question is not proof of transfer.
- Conceptual understanding evidence cannot satisfy a transfer criterion.

Both dimensions are represented in `MasteryDimension` and in the evidence
schema. Neither can be inferred from overall accuracy.

---

## 8. AI-generated evidence

AI can interpret a response, propose a hypothesis or draft a finding. It cannot
turn its own output into confirmed evidence.

Required provenance:

- `origin = ai`;
- non-empty provider and model;
- contract version;
- optional prompt version;
- UTC creation time.

Required validation:

- AI interpretations may be stored as `structurally_validated` and remain
  provisional;
- AI evidence for competence or a gap must be `human_validated`;
- AI findings must be `human_validated` before confirmation, even when two
  evidence records exist;
- rejected or uncertain AI output is preserved with its uncertainty rather than
  deleted.

`ResponseInterpretation` is the dedicated immutable type for the first step. It
records the interpretation type, outcome, confidence, rationale, cited evidence IDs,
validation status and provenance. A correction is a new row with
`supersedes_id`; the original remains.

---

## 9. Lifecycle and correction

```text
observation recorded
      │
      ▼
evidence record (immutable)
      │
      ├── supports objective ──► may contribute to competence
      ├── contradicts objective ──► may contribute to gap or conflict
      └── inconclusive ──► insufficient evidence

new information
      │
      ▼
new evidence record with supersedes_id
      │
      ▼
old record remains, filtered from active summaries
```

Rules:

- `evidence_records` rejects `UPDATE` and `DELETE` at the database level.
- `supersedes_id` is unique when present; a record cannot have two successors.
- Summaries and mastery evaluations ignore superseded records.
- The old record stays available for audit and for understanding a past decision.
- A correction is not a silent edit of the learner's history.

The same pattern applies to interpretations, mastery evaluations and question
versions.

---

## 10. Summary versus mastery

`EvidenceSummary` is a derived read model over evidence. It counts:

- demonstrated competence (conclusive only);
- identified gaps (conclusive only);
- insufficient observations;
- supporting and contradicting directions;
- active evidence IDs and the latest recording time.

Its standing is categorical:

- `conflicting_evidence` if both directions exist;
- `demonstrated_competence` if conclusive competence exists and no contradiction;
- `identified_gap` if conclusive gap exists and no support;
- `insufficient_evidence` otherwise.

A summary is not a mastery decision. Mastery additionally requires objective-
specific criteria, dimension matching, independence, retention delay and transfer
context. See [`MASTERY_MODEL.md`](MASTERY_MODEL.md).

---

## 11. The seven required edge cases

| Edge case | How the model handles it |
| --- | --- |
| One incorrect answer must not classify incompetence | Stored as `insufficient_evidence` / `contradicts`; gap requires multiple observations and conclusive validation |
| Difficult correct answer must not award mastery | Difficulty is a task property; a single observation is insufficient; mastery requires independent evidence |
| Competence in one context distinct from struggle in another | `context_label` preserves both; simultaneous support/contradiction yields conflict |
| Conflicting records preserved and investigated | Append-only evidence; conflict status; no overwrite |
| Uncertain AI diagnosis distinguishable from confirmed finding | Separate hypothesis/finding types; validation status; AI needs human validation |
| Insufficient evidence not mastered | Evaluator returns `insufficient_evidence`; no percentage |
| Changed question does not alter historical assessment | Responses reference immutable question versions; new version supersedes |

These are covered by tests in `services/api/tests/educational_edge_cases.rs`; all
nine passed on 2026-11-24. The PGlite invariant suite also exercises the
corresponding database constraints.

---

## 12. Not implemented

- Automated evidence extraction from every response.
- Calibrated confidence from models or humans.
- Evidence decay, forgetting curves or numerical knowledge tracing.
- Per-context mastery aggregation beyond conflict detection.
- Automatic investigation planning.
- Retention and deletion automation.
- A learner-facing evidence timeline or explanation UI.

These require later-stage work and explicit evaluation. The current model is the
conservative foundation they must preserve.
