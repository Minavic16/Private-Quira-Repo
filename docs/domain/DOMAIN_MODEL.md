# Quira Domain Model

**Status:** historical Phase 2 foundation. The model exists in
`services/api/src/domain` and the Phase 2 PostgreSQL migration. It is deliberately
smaller than the eventual product; deferred concepts are named rather than
approximated. Current implementation status, including integration and
verification, is authoritative in [`README.md`](../../README.md).
**Last reviewed:** 2026-11-27.

This document explains the educational entities, why they exist and how the
modules depend on one another. Detailed relationships are in
[`ENTITY_RELATIONSHIPS.md`](ENTITY_RELATIONSHIPS.md), evidence in
[`LEARNER_EVIDENCE_MODEL.md`](LEARNER_EVIDENCE_MODEL.md), assessment in
[`ASSESSMENT_MODEL.md`](ASSESSMENT_MODEL.md), mastery in
[`MASTERY_MODEL.md`](MASTERY_MODEL.md) and contracts in
[`DOMAIN_CONTRACTS.md`](DOMAIN_CONTRACTS.md).

---

## 1. What the model is for

Quira must distinguish four things that conventional quiz software collapses:

1. **What happened** — a response, a session, an assessment condition.
2. **What it might mean** — an interpretation, a hypothesis, a possible gap.
3. **What is justified** — evidence with a classification, basis, validation and
   uncertainty.
4. **What should happen next** — an intervention, further diagnosis, or an
   explicit decision that more evidence is required.

The model therefore never stores a bare “score” as the explanation of learning.
It stores observations, interpretations and evidence separately so that a later
reader can see how a conclusion was reached and whether it is still justified.

The model is not a CBT engine, a question bank schema or a lesson library. A
question exists to produce evidence for an objective; a response is an
observation, not a verdict; a correct answer is not mastery.

---

## 2. Bounded modules

The backend is one Rust process. These are logical modules with inward
dependencies, not services.

| Module | Code | Owns | Does not own |
| --- | --- | --- | --- |
| Identity and access | Future | Accounts, credentials, tokens, roles | Evidence rules |
| Learner profile | `domain` tables, no Rust aggregate yet | Display name, exam context, language, archival | Assessment scoring |
| Curriculum and CDG | `curriculum.rs` | Subject, topic, objective, competency, prerequisites, source provenance, external mapping | Learner mastery claims |
| Content and assessment design | `assessment.rs` | Questions, immutable versions, criteria, acceptable answers, assessment purpose and conditions | Diagnosis prose |
| Learning sessions | `learning.rs` | Session lifecycle and ownership | Item selection policy |
| Responses | `response.rs` | Draft/submitted/voided response lifecycle, idempotency, exact question-version reference | Correctness judgment |
| Interpretations | `interpretation.rs` | Immutable readings of a response, validation state, AI provenance | Objective-level evidence classification |
| Evidence | `evidence.rs` | Evidence records, classifications, context, delay, transfer, summaries | Model invocation |
| Diagnosis | `diagnosis.rs` | Misconception hypotheses, diagnostic findings and their evidence links | Permanent unvalidated labels |
| Intervention | `intervention.rs` | Planned/active/completed/cancelled actions and recorded outcomes | Direct model calls |
| Mastery | `mastery.rs`, `dimension.rs` | Objective- and dimension-specific criteria and evaluations; the shared seven-dimension vocabulary | A universal percentage |
| Audit | `audit.rs` | Append-only audit events and status transitions | Mastery inference |
| Contracts | `contracts.rs` | Versioned operational inputs, envelopes and version constants | HTTP or provider SDKs |
| Shared primitives | `ids.rs`, `time.rs`, `provenance.rs`, `dimension.rs`, `error.rs` | Opaque IDs, UTC timestamps, provenance/validation, mastery-dimension vocabulary, domain errors | Educational policy |

Not operationally implemented: AI orchestration and model adapters (declared and
mock-tested design spike, but no HTTP path, durable store or provider), adaptive
item selection, offline sync, analytics and identity. Their boundaries are
reserved in [`ARCHITECTURE.md`](../../ARCHITECTURE.md) and must not be pre-empted
by this model.

### Dependency rule

```text
HTTP / application workflows
        │
        ▼
domain modules ──► shared primitives (ids, time, provenance, error)
        │
        ▼
repository ports ──► PostgreSQL adapter

AI adapters (future) ──► contracts ──► domain, never the reverse
```

- Domain modules do not import Axum, SQL, `tokio-postgres` or provider SDKs.
- Repositories are ports in `src/repository`; the only Phase 2 adapter is the
  read-only curriculum repository.
- No domain module depends on a future AI module. AI-produced material enters
  through the same provenance and validation rules as human material.
- Circular dependencies are prohibited.

---

## 3. Entity inventory

### 3.1 Curriculum and provenance

| Entity | Purpose | Key rule |
| --- | --- | --- |
| `CurriculumSource` / `curriculum_sources` | Records where curriculum material came from, with version, hash and licence note | Provenance is a first-class row, not an untyped comment |
| `Subject` / `subjects` | Broad exam subject | Has explicit `alignment_status` |
| `Topic` / `topics` | Hierarchical topic within a subject | Parent must belong to the same subject and cannot be itself |
| `LearningObjective` / `learning_objectives` | The unit of mastery | Has cognitive demand, task complexity and a written complexity rationale |
| `Competency` / `competencies` | Cross-topic capability | Linked to objectives through `objective_competencies` |
| `ObjectivePrerequisite` / `objective_prerequisites` | Directed prerequisite link | Purpose and scope are explicit; execute prerequisites scoped to a method/task model must be derived |
| `MisconceptionCatalog` / `misconception_catalog` | Optional curriculum-defined misconception | A catalog entry is not a learner finding |
| `ExternalCurriculumRef` / `curriculum_external_refs` | Provenance-aware CDG link | Exactly one local target; `verified` requires confidence |

### 3.2 Assessment and sessions

| Entity | Purpose | Key rule |
| --- | --- | --- |
| `Question` / `questions` | Stable question identity and publication state | Draft → in review → published; may reopen for revision |
| `QuestionVersion` / `question_versions` | Immutable published content | Historical responses reference the exact version |
| `AssessmentCriterion` / `assessment_criteria` | Criterion attached to a version, tied to a mastery dimension | Append-only |
| `LearningSession` / `learning_sessions` | Study, practice, assessment, retention or transfer session | Explicit transition graph; completed/abandoned are terminal |
| `AssessmentSession` / `assessment_sessions` | Assessment-specific purpose and conditions | One per learning session; retention/transfer requirements enforced |
| `QuestionResponse` / `responses` | Learner answer to one question version | Draft → submitted/voided; submitted/voided immutable; correction is a new response |

### 3.3 Interpretation, evidence and diagnosis

| Entity | Purpose | Key rule |
| --- | --- | --- |
| `ResponseInterpretation` / `response_interpretations` | Immutable reading of a response | AI output becomes conclusive only through human validation |
| `EvidenceRecord` / `evidence_records` | Interpreted observation bearing on an objective and dimension | Competence/gap needs multiple observations and conclusive validation |
| `MisconceptionHypothesis` / `misconception_hypotheses` | Possible explanation under investigation | Proposed, under investigation, supported, rejected or inconclusive |
| `DiagnosticFinding` / `diagnostic_findings` | Validated conclusion about a pattern | Confirmation requires conclusive validation and at least two usable evidence records |
| `Intervention` / `interventions` | Planned action and recorded outcome | Completion requires a non-pending outcome; an action is not evidence of improvement |
| `MasteryCriterion` / `mastery_criteria` | Objective- and dimension-specific requirement | Retention needs a delay; transfer needs a different context |
| `MasteryEvaluation` / `mastery_evaluations` | Immutable decision for one objective | No global percentage; policy and evidence are retained |

### 3.4 Audit and status

| Entity | Purpose |
| --- | --- |
| `StatusTransition` / `entity_status_transitions` | Append-only history of consequential status changes |
| `AuditEvent` / `audit_events` | Append-only record of a consequential action, actor and request ID |

---

## 4. Identity, time and provenance

- **IDs:** server-generated UUIDv7, serialized as opaque strings. Clients must
  not parse or sort them. Offline mutations carry a separate client idempotency
  key, unique per learner.
- **Time:** RFC 3339 UTC with `Z`. The domain validates the restricted form
  itself so invalid timestamps cannot enter through any adapter.
- **Provenance:** every interpretive record carries `origin` (`human`, `ai`,
  `deterministic`, `imported`), optional provider/model, contract version,
  optional prompt version, optional activity ID and creation time.
- **Validation:** `unvalidated`, `structurally_validated`, `human_validated`,
  `deterministically_validated` or `rejected`. Only the last two are conclusive.
  AI-origin conclusions additionally require human validation.
- **Confidence:** optional, bounded `0.0..=1.0`. It expresses uncertainty, not a
  score and not a substitute for validation.

The distinction between structural validity and educational justification is a
core invariant. A JSON document can satisfy every field and still be an
unsupported claim.

---

## 5. Mutable state versus preserved history

Quira is not event-sourced. Current state lives in ordinary tables. History is
preserved only where an educational or audit decision requires it.

| Category | Behaviour |
| --- | --- |
| Curriculum current rows | Mutable while active; `archived_at` retires without deleting |
| Question identity | Mutable publication state; versions are immutable |
| Responses | Draft may be edited; submitted and voided rows are immutable |
| Interpretations | Append-only; corrections supersede |
| Evidence | Append-only; corrections supersede; superseded records remain |
| Hypotheses, findings, interventions | Mutable current state plus append-only status transitions and evidence links |
| Mastery evaluations | Append-only; corrections supersede |
| Audit and status history | Append-only |
| External curriculum mappings | Insert-only in practice; historical mappings retained |

The PostgreSQL migration enforces this with triggers (`quira_reject_mutation`,
`quira_guard_response_mutation`) rather than relying on application discipline.
Deletion is restricted, not cascaded. There is no global event log and no
requirement to replay the system from events.

---

## 6. Lifecycles at a glance

| Entity | Lifecycle |
| --- | --- |
| Learning session | planned → active ↔ paused → completed / abandoned |
| Question | draft → in_review → published ↔ in_review → retired |
| Question version | published, immutable, optionally superseding an earlier version |
| Response | draft → submitted / voided; submitted is immutable |
| Evidence | recorded, immutable; a correction is a new record with `supersedes_id` |
| Hypothesis | proposed → under_investigation → supported / rejected / inconclusive; may reopen |
| Finding | provisional → confirmed / rejected / inconclusive |
| Intervention | planned → active → completed / cancelled |
| Mastery evaluation | evaluated, immutable; a new evaluation supersedes |

Detailed transitions and preconditions are in
[`DOMAIN_CONTRACTS.md`](DOMAIN_CONTRACTS.md).

---

## 7. Invariants

1. A single observation is never classified as demonstrated competence or an
   identified gap.
2. A raw correct answer never produces mastery, even for a difficult question.
3. Difficulty (task complexity) is separate from Bloom's cognitive demand and
   from a learner's experienced difficulty.
4. Every question version has an objective, purpose, expected evidence,
   criterion, acceptable answer, cognitive demand and complexity rationale.
5. A response references one exact question version. Publishing a new version
   does not rewrite history.
6. Mastery is objective-specific. There is no universal mastery percentage.
7. Retention requires a measured delay; transfer requires a different context.
8. Supporting and contradicting evidence are both preserved and produce an
   explicit conflict rather than a forced conclusion.
9. An objective with insufficient evidence is never reported as mastered.
10. AI-generated conclusions carry provider/model/contract provenance and cannot
    be confirmed without human validation.
11. External curriculum mappings are verified, inferred or unverified; an
    unverified mapping is never presented as a verified relationship.
12. Historical evidence, interpretations, mastery decisions and audit events are
    not overwritten.

The invariants are tested in `services/api/tests/educational_edge_cases.rs` and,
where representable, enforced by PostgreSQL `CHECK` constraints and deferred
triggers. The nine edge-case tests passed on 2026-11-24. Both migrations and 17
invariant cases passed under PGlite PostgreSQL 18.7; native PostgreSQL execution
remains a gate.

---

## 8. CDG boundary

The historical Phase 2 record states that the GLM Academy CDG export at
`examples/math_cdg_v2.json` was inspected before the schema was frozen. That file
is **absent from the repository and Git history**, so the inspection is not
reproducible from this checkout. The record reported 450 entities (103 knowledge
components, 99 task models, 162 methods, 82 items, 3 subjects and 1
misconception), 725 reified claims, 359 evidence records and 86 sources. It
reported no `CurriculumFramework` or `CurriculumItem` rows. Quira therefore does
not invent a topic hierarchy from that file.

Quira keeps its own subject/topic/objective/competency model and records external
references with:
- the source row and content hash;
- the external entity type and ID;
- exactly one local target;
- `verified`, `inferred` or `unverified` status;
- optional confidence and JSON provenance.

The export is referenced, not copied wholesale. Biology CDG work remains on hold
until explicitly authorised.

---

## 9. Deferred concepts

These are deliberately absent rather than represented by weak placeholders:

- **Learning goal / study plan** as a persisted aggregate. Sessions have a
  primary objective, but a full goal planner needs a workflow and policy.
- **Lesson / learning resource** entities and media. The governed Content Engine
  and guided lesson runtime are approved directions with specifications, but no
  package, lesson, media or delivery tables exist.
- **Question banks, item calibration and adaptive selection.** Phase 2 stores
  questions and versions but does not choose them. Adaptive selection belongs to
  the approved Learning Engine and is not implemented.
- **AI orchestration, prompts, traces, routing and cost accounting.** Contracts
  and provenance are ready; no provider call exists.
- **Mastery aggregation algorithms and numerical knowledge tracing.** The
  conservative categorical evaluator is the baseline.
- **Full offline sync, conflict resolution and server-assigned local IDs.**
  The SQLite outbox and sync cursors are foundations only.
- **Classroom, teacher/student roles and real-time interaction.**
- **Deletion and retention automation.** Policy is documented; enforcement is
  not implemented.

Adding any of these requires a new stage, forward migrations and tests. The
Content Engine and Learning Engine specifications define the intended contracts
for the first two items; they do not implement them. Deferred concepts must not
be smuggled in as untyped JSON fields.

---

## 10. Implementation status

Updated 2026-12-03. Current status is authoritative in
[`README.md`](../../README.md); this table records the domain-facing subset.

| Area | Status |
| --- | --- |
| Domain types and invariants | Implemented; 160 library tests pass within the 198-test suite on 2026-12-03 |
| PostgreSQL schema | All 5 forward migrations and gated domain/content/auth/learning suites pass on native PostgreSQL 18.2 |
| Read-only curriculum API | Implemented; library and HTTP tests pass |
| Live PostgreSQL repository | Implemented and verified against native PostgreSQL 18.2 |
| Learner/evidence HTTP APIs | Authenticated learning session, response, step and progress routes implemented; diagnosis/mastery decision workflows remain unimplemented |
| Content Engine packages/lessons/publishing | Implemented with synthetic fixtures: contract, validation, lifecycle, CLI, staff workflow and learner delivery |
| Learning Engine guided lesson runtime | Implemented with synthetic content: baseline, next step, deterministic feedback, branching, pause/resume and progress |
| SQLite schema v4 | Implemented and executed locally with Flutter 3.50.1 / Dart 3.14.0 |
| AI contracts and provenance | Types and fail-closed governance implemented; no live provider call or durable experiment store |

See [`docs/phases/PHASE_2.md`](../phases/PHASE_2.md) for the verification record
and its explicit limits.
