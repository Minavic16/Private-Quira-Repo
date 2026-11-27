# Quira Entity Relationships

**Status:** historical Phase 2 relational map. It describes the PostgreSQL schema
in `services/api/migrations/20261030000200_domain_foundation.sql` and the Rust
entities in `services/api/src/domain`. Current implementation status, including
integration and verification, is authoritative in [`README.md`](../../README.md).
**Last reviewed:** 2026-11-27.

This document is the relational map. Educational meaning is in
[`DOMAIN_MODEL.md`](DOMAIN_MODEL.md); lifecycle and validation rules are in
[`DOMAIN_CONTRACTS.md`](DOMAIN_CONTRACTS.md).

---

## 1. Overview

```text
learner_profiles
  ├── learning_sessions ── 1:0..1 assessment_sessions
  │      └── responses ── response_interpretations
  ├── evidence_records ── mastery_evidence, hypothesis_evidence, finding_evidence
  ├── misconception_hypotheses ── diagnostic_findings ── interventions
  └── mastery_evaluations ── mastery_dimension_evaluations

curriculum_sources
  └── subjects ── topics ── learning_objectives ── questions ── question_versions
                                 │                              └── assessment_criteria
                                 ├── competencies (many-to-many)
                                 ├── objective_prerequisites (self, many-to-many)
                                 ├── mastery_criteria
                                 ├── evidence_records
                                 └── curriculum_external_refs

entity_status_transitions   logical history, polymorphic entity reference
audit_events                logical audit log, polymorphic entity reference
```

The schema has 30 tables and two derived views. There is one server database and
no cross-service relationships.

---

## 2. Curriculum relationships

### Source and subject

- `curriculum_sources` is the provenance anchor. A source has a unique
  `source_key`, type, optional version, retrieval time, SHA-256 `content_hash`,
  licence note and JSONB metadata.
- `subjects.source_id` optionally references a source. Subject `code` is unique.
- `topics.subject_id` is required. `topics` has `UNIQUE (id, subject_id)` so the
  composite self-reference can enforce that a parent topic belongs to the same
  subject.
- `topics.parent_topic_id` references `topics (id, subject_id)`. A row cannot be
  its own parent. Cycles longer than one edge are not prevented by the database;
  curriculum authoring must reject them in application logic.
- `UNIQUE (subject_id, code)` keeps topic codes stable within a subject.

### Objective and competency

- `learning_objectives.topic_id` is required. `UNIQUE (topic_id, code)`.
- `objective_competencies` is a join table with `is_primary`; the primary key is
  `(objective_id, competency_id)`.
- `objective_prerequisites` is a directed self-relationship on objectives. The
  primary key prevents duplicate declarations. `CHECK (objective_id <>
  prerequisite_objective_id)` prevents a direct self-loop.
- Prerequisite `purpose` is `execute` or `understand`; `scope` is
  `all_relevant_methods`, `specific_method` or `specific_task_model`. An
  asserted execute prerequisite scoped to a method or task model is rejected;
  such a link must be derived from the CDG or another explicit source.
- Longer prerequisite cycles are not prevented by a constraint. A future graph
  validation step must reject them before publication.

### Misconception catalog

- `misconception_catalog.objective_id` optionally narrows a catalog entry to an
  objective. A catalog row is a definition, not a claim about a learner. Learner
  claims live in `misconception_hypotheses`.

### External references

`curriculum_external_refs` links one external CDG record to exactly one local
entity:

```text
curriculum_external_refs
  source_id ─────────────► curriculum_sources
  subject_id ────────────┐
  topic_id ──────────────┤
  learning_objective_id ─┼── exactly one non-null
  competency_id ─────────┤
  question_id ───────────┤
  misconception_id ──────┘
```

- `UNIQUE (source_id, external_entity_type, external_id)` prevents duplicate
  imports of the same external record from the same source.
- `CHECK (num_nonnulls(...) = 1)` prevents ambiguous local targets.
- `mapping_status` is `verified`, `inferred` or `unverified`.
- A `verified` mapping must carry confidence. Verification is an explicit claim,
  not the absence of data.
- `provenance` JSONB records the external record's own provenance without
  forcing Quira's relational schema to mirror an unfinished external format.

---

## 3. Assessment relationships

```text
learning_objectives
  └── questions (stable identity)
        └── question_versions (immutable content)
              └── assessment_criteria (immutable)

learning_sessions
  └── assessment_sessions (optional, one-to-one)
        └── responses (through learning_session_id + assessment_session_id)
              └── response_interpretations
```

### Question identity and versions

- `questions.objective_id` is required. `question_key` is globally unique.
- `UNIQUE (id, objective_id)` allows `question_versions` to carry a composite
  foreign key `(question_id, objective_id)`. A version cannot claim an objective
  different from its question.
- `question_versions.version_number` is unique per question.
- A version optionally references the version it supersedes through
  `supersedes_version_id`. A partial unique index allows at most one successor,
  so history forms a chain rather than a tree.
- `assessment_criteria.question_version_id` is required. Display order is unique
  per version. Criteria are append-only with their version.

### Sessions

- `learning_sessions.learner_id` is required. `primary_objective_id` is optional
  because a session may span objectives.
- `kind` is `study`, `practice`, `assessment`, `retention` or `transfer`.
- `assessment_sessions.learning_session_id` is unique, so an assessment session
  extends exactly one learning session.
- `UNIQUE (id, learning_session_id)` on `assessment_sessions` supports the
  composite foreign key from `responses`. This prevents attaching a response to
  an assessment session that belongs to a different learning session.
- Retention requires a positive `delay_since_instruction_seconds`. Transfer
  requires a non-empty `transfer_context`.

### Responses

- A response belongs to one learner, one learning session, one optional
  assessment session and one exact question version.
- `UNIQUE (learner_id, client_mutation_id)` provides offline idempotency.
- `UNIQUE (learning_session_id, question_version_id, attempt_number)` prevents
  duplicate attempt numbers for the same item in a session.
- A response cannot be submitted or voided without the required timestamp or
  reason. It cannot be submitted empty unless it is voided.
- `responses.supersedes_response_id` is unique when present. A correction is a
  new response pointing at the one it corrects.
- Submitted and voided responses are immutable. Their identity fields and
  question version cannot change even while a draft is being edited.

### Interpretations

- Each `response_interpretations` row belongs to one response.
- `interpretation_type` distinguishes correctness, reasoning quality,
  misconception signal, prerequisite gap, execution error, forgetting,
  interpretation difficulty and other.
- `is_ai_generated` plus provider/model identify AI output; the domain uses
  `Provenance` for the same information and validates that AI provenance has
  both provider and model.
- `supersedes_id` is unique when present. Interpretations are append-only.
- `cited_evidence_ids` is a UUID array. It is intentionally not a join table:
  it records what the interpreter said it used and is not the authoritative
  evidence relationship. Evidence records themselves carry the objective,
  classification and source references.

---

## 4. Evidence and diagnosis relationships

```text
responses / response_interpretations
        │
        ▼
evidence_records ──────────────► mastery_evidence ──► mastery_evaluations
        │                                            └── mastery_dimension_evaluations
        ├── hypothesis_evidence ──► misconception_hypotheses
        └── finding_evidence ─────► diagnostic_findings ──► interventions
```

### Evidence

- `evidence_records.learner_id` and `objective_id` are required. A record
  optionally cites a learning session, a response and an interpretation.
- The `source` CHECK requires at least one of response/interpretation, unless the
  basis is `human_review` or `imported_verified`.
- Classification is `demonstrated_competence`, `identified_gap` or
  `insufficient_evidence`. Direction is `supports`, `contradicts` or
  `inconclusive`.
- Competence requires `supports`; a gap requires `contradicts`. A single
  observation may only be `insufficient_evidence`.
- Non-insufficient classifications require conclusive validation and cannot be
  AI-origin without human validation.
- Retention requires a measured delay. Transfer requires a context description.
- `supersedes_id` is unique when present. Evidence is append-only.

### Hypotheses and findings

- A hypothesis belongs to a learner and objective, optionally references a
  catalog misconception and optionally cites the interpretation that prompted it.
- Hypotheses keep current state in the row and history in
  `entity_status_transitions`.
- A finding optionally references the hypothesis it resolves.
- `diagnostic_finding_evidence` links findings to the evidence used. The same
  evidence may support or contradict different findings; `stance` is explicit.
- A confirmed finding requires conclusive validation, and an AI-origin finding
  requires human validation. The database enforces both at confirmation time.

### Interventions

- An intervention belongs to a learner and objective and optionally references a
  finding.
- `status` and `outcome` are separate. Completing an intervention requires a
  non-pending outcome and notes; an outcome is a recorded observation, not proof
  that the intervention caused an improvement.
- Interventions are mutable current-state rows with an audit/status history. They
  are not evidence records.

### Mastery

- `mastery_evaluations` is unique per supersession chain but may have many rows
  per learner/objective over time.
- `mastery_dimension_evaluations` has one row per dimension per evaluation.
- `mastery_evidence` links each evaluation to the exact evidence it used.
- All three tables are append-only. A new evaluation supersedes; it does not edit
  the old decision.

---

## 5. Audit and status history

`entity_status_transitions` and `audit_events` reference entities logically, not
with foreign keys, because they cover many table types and must survive archival
of current rows. This is a deliberate trade-off:

- no polymorphic FK enforcement;
- append-only triggers;
- indexed by `(entity_type, entity_id, occurred_at)` (and occurred time for
  audit);
- actor type is constrained to learner, system, content author, reviewer,
  administrator or AI;
- audit details are JSONB objects, not free-form text.

These tables provide reconstructability without event sourcing the entire
application.

---

## 6. Cardinality summary

| Parent | Child | Cardinality | Delete rule |
| --- | --- | --- | --- |
| `learner_profiles` | `learning_sessions` | 1:N | RESTRICT |
| `learner_profiles` | `evidence_records` | 1:N | RESTRICT |
| `learner_profiles` | `misconception_hypotheses` | 1:N | RESTRICT |
| `learner_profiles` | `diagnostic_findings` | 1:N | RESTRICT |
| `learner_profiles` | `interventions` | 1:N | RESTRICT |
| `learner_profiles` | `mastery_evaluations` | 1:N | RESTRICT |
| `curriculum_sources` | `subjects`, `topics`, `objectives`, `competencies`, `misconceptions` | 1:N | RESTRICT |
| `subjects` | `topics` | 1:N | RESTRICT |
| `topics` | `topics` | self, 0..N | RESTRICT |
| `topics` | `learning_objectives` | 1:N | RESTRICT |
| `learning_objectives` | `questions` | 1:N | RESTRICT |
| `questions` | `question_versions` | 1:N | RESTRICT |
| `question_versions` | `assessment_criteria` | 1:N | RESTRICT |
| `learning_sessions` | `assessment_sessions` | 1:0..1 | RESTRICT |
| `learning_sessions` | `responses` | 1:N | RESTRICT |
| `responses` | `response_interpretations` | 1:N | RESTRICT |
| `responses` | `evidence_records` | 1:N | RESTRICT |
| `response_interpretations` | `evidence_records` | 1:N | RESTRICT |
| `evidence_records` | `hypothesis_evidence` | 1:N | RESTRICT |
| `evidence_records` | `diagnostic_finding_evidence` | 1:N | RESTRICT |
| `evidence_records` | `mastery_evidence` | 1:N | RESTRICT |
| `misconception_hypotheses` | `diagnostic_findings` | 1:N | RESTRICT |
| `diagnostic_findings` | `interventions` | 1:N | RESTRICT |
| `mastery_evaluations` | `mastery_dimension_evaluations` | 1:N | RESTRICT |
| `mastery_evaluations` | `mastery_evidence` | 1:N | RESTRICT |
| `curriculum_sources` | `curriculum_external_refs` | 1:N | RESTRICT |

No server-side foreign key uses `ON DELETE CASCADE`. Curriculum rows are retired
with `archived_at`; learner history is retained. A future retention/deletion
process must be designed explicitly, not improvised with cascades.

The device schema is different: cached curriculum rows use `ON DELETE CASCADE`
because the cache is disposable. The device never owns authoritative evidence.

---

## 7. Supersession chains

The following tables form append-only chains with `supersedes_id`:

| Table | What a new row corrects |
| --- | --- |
| `question_versions` | A published question version |
| `responses` | A response submitted in error or needing correction |
| `response_interpretations` | A reading of a response |
| `evidence_records` | An evidence classification or its basis |
| `misconception_hypotheses` | A hypothesis restated with new context |
| `diagnostic_findings` | A finding restated or corrected |
| `mastery_evaluations` | A mastery decision |

A partial unique index on each `supersedes_id` (where not null) prevents two
successors claiming the same predecessor. The predecessor remains readable.
Views and summary code filter out rows that have been superseded rather than
deleting them.

---

## 8. JSONB inventory and justification

JSONB is used only where the shape is genuinely variable or belongs to an
external document:

| Column | Why JSONB |
| --- | --- |
| `curriculum_sources.metadata` | Source-specific metadata varies by publisher/provider |
| `assessment_sessions.context` | Assessment context may gain fields without a migration; conditions that drive policy are relational columns |
| `question_versions.acceptable_answers` | Answer forms are a tagged union (exact, one-of, numeric, rubric) |
| `responses.selected_options` | Ordered option identifiers vary by question type |
| `evidence_records.conditions` | Structured observation context, including optional `context_label` and observed factors |
| `curriculum_external_refs.provenance` | The external CDG document's own provenance shape |
| `audit_events.details` | Action-specific detail that must not become a wide sparse table |

Relational facts that drive decisions — objective, classification, direction,
basis, validation, delay, transfer, status, policy version — remain typed
columns. JSONB is never the only place a mastery or evidence decision is stored.

---

## 9. Integrity and indexing

Key indexes:

- curriculum hierarchy: `topics (subject_id, display_order, id)` partial on
  active rows, `learning_objectives (topic_id, code)`, `questions (objective_id)`;
- question history: `question_versions (question_id, version_number DESC)`;
- sessions: learner/time and objective;
- responses: learner/time, session and question version;
- evidence: `(learner_id, objective_id, recorded_at DESC)` and foreign-key
  lookups;
- diagnosis: learner/status/time and evidence join indexes;
- interventions: learner/status/planned time and finding;
- mastery: `(learner_id, objective_id, evaluated_at DESC)`;
- audit: entity/time and occurred time.

The `v_objective_evidence_summary` view counts active, validated evidence and
returns a categorical standing. `v_latest_mastery_evaluation` returns the latest
evaluation per learner/objective. Neither view is mutable state, and neither
computes a percentage.

---

## 10. Known limits

- Prerequisite cycles longer than a self-loop need application-level graph
  validation.
- Topic cycles longer than a self-loop have the same limitation.
- `entity_status_transitions` is not foreign-keyed to the entity it describes.
- The migration has been executed under PGlite PostgreSQL 18.7, but not against a
  native PostgreSQL server in this environment; native execution remains a gate.
- There is no live learner/evidence API, so repository coverage is limited to
  curriculum reads.
- The SQLite cache is not a mirror of every server table; it deliberately stores
  only what an offline session needs.
