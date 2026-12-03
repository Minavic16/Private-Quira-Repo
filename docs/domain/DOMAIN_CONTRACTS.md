# Quira Domain Contracts

**Status:** historical Phase 2 contracts. Rust contracts and read-only HTTP
contracts exist in source; learner-facing mutation contracts exist as domain
inputs but are not exposed over HTTP. Current implementation status, including
integration and verification, is authoritative in [`README.md`](../../README.md).
**Last reviewed:** 2026-11-27.

This document describes what the software accepts and produces, how invalid or
uncertain results are represented, and how contracts are versioned. Educational
meaning is in the companion documents; this file focuses on operational shape and
failure behaviour.

---

## 1. Contract layers

| Layer | Location | Purpose |
| --- | --- | --- |
| Domain contracts | `services/api/src/domain/contracts.rs` | Versioned inputs, envelopes, question evidence requirements |
| Domain invariants | Domain constructors and methods | Reject shapes that violate educational rules |
| Persistence contract | `services/api/migrations/*.sql` | Keys, constraints, append-only triggers, views |
| HTTP contract | `contracts/openapi/quira.v1.json` | Public REST surface, DTOs and Problem Details |
| Device contract | `apps/mobile/lib/core/database/app_database.dart` | Local cache, outbox and sync cursors |
| AI interaction contract | Version constants and `Provenance` now; provider contracts deferred to Stage 5 | Provider/model identity and validation provenance |

Phase 2 does **not** define a general JSON Schema registry or a service-to-service
protocol. REST/JSON is the only network contract. There is no gRPC, Protobuf or
message broker.

---

## 2. Contract versions

| Constant | Value | Covers |
| --- | --- | --- |
| `DOMAIN_CONTRACT_VERSION` | `quira.domain.v1` | Core domain envelope and operational inputs |
| `EVIDENCE_CONTRACT_VERSION` | `quira.evidence.v1` | Evidence records and summaries |
| `ASSESSMENT_CONTRACT_VERSION` | `quira.assessment.v1` | Questions, responses, interpretation and assessment |
| `DIAGNOSIS_CONTRACT_VERSION` | `quira.diagnosis.v1` | Hypotheses and findings |
| `MASTERY_CONTRACT_VERSION` | `quira.mastery.v1` | Criteria and evaluations |
| `AI_INTERPRETATION_CONTRACT_VERSION` | `quira.ai.interpretation.v1` | AI interpretation outputs |

Rules:

- A version identifies an expected shape and semantic contract, not a model or
  prompt.
- Provider and model identity are carried separately in `Provenance`.
- Prompt versions are independent of contract versions.
- Additive optional fields may remain within a major version when clients are
  tolerant. Breaking changes require a new version.
- Historical records keep the version they were created with. A new contract does
  not retroactively rewrite them.
- The OpenAPI document uses `0.3.0` for Phase 2 and `/api/v1` for the HTTP major
  version. A contract test asserts that the OpenAPI version matches
  `CARGO_PKG_VERSION`.

---

## 3. Envelope and provenance

`ContractEnvelope<T>` carries:

- `contract_version`;
- `provenance`;
- `payload`.

`Provenance` carries:

- `origin`: `human`, `ai`, `deterministic` or `imported`;
- `provider` and `model` (required for AI);
- `contract_version`;
- optional `prompt_version`;
- optional `activity_id`;
- `created_at` in RFC 3339 UTC.

`Confidence` is optional and bounded `0.0..=1.0`. It is not a score.

### Validation status

| Status | Conclusive? | Use |
| --- | --- | --- |
| `unvalidated` | No | Raw or not yet checked |
| `structurally_validated` | No | Satisfies schema/shape only |
| `human_validated` | Yes | A human accepted the conclusion |
| `deterministically_validated` | Yes | A deterministic rule validated it |
| `rejected` | No | Preserved as rejected, not deleted |

AI-origin competence, gap or confirmed finding conclusions require
`human_validated`.

---

## 4. Operational inputs

### 4.1 Record a response

`RecordResponseInput`:

```text
learner_id
learning_session_id
assessment_session_id?
question_version_id
attempt_number (1..100)
response_text? (≤ 20 000 chars)
selected_options (≤ 100)
self_reported_confidence? (1..5)
client_mutation_id (8..200 chars)
```

Validation:

- attempt and confidence ranges;
- option count;
- idempotency key length and presence;
- transition to a draft through `QuestionResponse::new_draft`;
- submission additionally requires a non-empty answer and a UTC timestamp.

Not in the input: a caller-supplied correctness judgment or mastery status. Those
are derived later.

### 4.2 Evaluate mastery

`EvaluateMasteryInput`:

```text
learner_id
objective_id
policy_version
criteria_ids (non-empty)
evidence_ids
```

The application loads criteria and evidence; the caller cannot supply a mastery
status. The evaluator applies the rules in
[`MASTERY_MODEL.md`](MASTERY_MODEL.md).

### 4.3 Propose a hypothesis

`ProposeHypothesisInput`:

```text
learner_id
objective_id
misconception_id?
label
rationale
confidence?
source_interpretation_id?
contract_version
```

A new hypothesis always starts as `proposed`. The caller cannot submit a
confirmed status. An AI hypothesis must state uncertainty (confidence).

### 4.4 Plan an intervention

`PlanInterventionInput`:

```text
learner_id
objective_id
finding_id?
intervention_type
rationale
contract_version
```

A plan is not an outcome. Completion is a separate operation with an outcome and
notes.

### 4.5 Question evidence requirement

`QuestionEvidenceRequirement`:

```text
dimension
expected_evidence
cognitive_demand
```

This is attached to question design; it is not a score and does not guarantee
that a response will produce that evidence.

---

## 5. Entity state transitions

### Learning session

| From | To | Preconditions |
| --- | --- | --- |
| `planned` | `active` | Valid UTC start time |
| `planned` | `abandoned` | Valid UTC end time |
| `active` | `paused` | — |
| `active` | `completed` | Valid UTC end time |
| `active` | `abandoned` | Valid UTC end time |
| `paused` | `active` | — |
| `paused` | `abandoned` | Valid UTC end time |
| `completed` / `abandoned` | — | Terminal |

### Question

| From | To | Preconditions |
| --- | --- | --- |
| `draft` | `in_review` | — |
| `in_review` | `published` | A version ID is supplied |
| `published` | `in_review` | Revision |
| `published` | `retired` | — |
| `in_review` | `retired` | — |

Retiring or revising does not alter existing responses or versions.

### Question version

- Created in a published, immutable state.
- No updates or deletes.
- A new version may supersede one earlier version.
- A version's objective must match its question; the PostgreSQL composite foreign
  key enforces this, while the standalone Rust constructor cannot see the
  question row.

### Response

| From | To | Preconditions |
| --- | --- | --- |
| `draft` | `submitted` | UTC timestamp; non-empty text or options |
| `draft` | `voided` | Non-empty reason |
| `submitted` / `voided` | — | Immutable |

### Evidence

- Created through `EvidenceRecord::new` or
  `EvidenceRecord::from_single_observation`.
- Immutable thereafter.
- A correction is a new record with `supersedes_id`; the superseded row remains.

### Hypothesis

| From | To | Preconditions |
| --- | --- | --- |
| `proposed` | `under_investigation` | Non-empty reason |
| `proposed` | `rejected` / `inconclusive` | Non-empty reason |
| `under_investigation` | `supported` / `rejected` / `inconclusive` | Non-empty reason |
| terminal | `under_investigation` | New investigation |

### Finding

| From | To | Preconditions |
| --- | --- | --- |
| `provisional` | `confirmed` | Conclusive validation; ≥ 2 usable evidence records; AI requires human validation |
| `provisional` | `rejected` / `inconclusive` | Non-empty reason |
| `inconclusive` | `rejected` | Non-empty reason |

### Intervention

| From | To | Preconditions |
| --- | --- | --- |
| `planned` | `active` | UTC start time |
| `planned` | `cancelled` | Non-empty reason |
| `active` | `completed` | Non-pending outcome and notes |
| `active` | `cancelled` | Non-empty reason |
| `completed` / `cancelled` | — | Terminal |

### Mastery evaluation

- Created by `MasteryEvaluation::evaluate`.
- Immutable.
- A newer evaluation supersedes an older one; both remain.

---

## 6. Failures

Domain failures are not HTTP responses. The transport layer maps them when a
workflow exposes them; Phase 2 exposes no learner workflow.

| Domain error | Meaning |
| --- | --- |
| `Required { field }` | A required value is missing or blank |
| `Invalid { field, reason }` | A value is malformed or violates an invariant |
| `InvalidTransition { entity, from, to }` | The requested state change is not allowed |
| `InsufficientEvidence { context }` | A conclusion lacks the required basis |
| `ConflictingEvidence { context }` | Support and contradiction coexist |
| `UnvalidatedAiConclusion` | AI output lacks required human validation |
| `InsufficientMasteryEvidence` | The global mastery minimum is not met |
| `MissingMasteryCriteria` | No criteria exist for the objective |

Implemented HTTP Problem Details codes:

| HTTP | `code` | When |
| --- | --- | --- |
| 400 | `invalid_request` | Malformed UUID or request field |
| 404 | `not_found` | Unknown route |
| 404 | `subject_not_found`, `topic_not_found`, `objective_not_found` | Known resource missing |
| 422 | `validation_failed` | Well-formed input violates a domain rule (route not yet exposed) |
| 503 | `service_unavailable` | Database/repository unavailable; fail closed |
| 500 | `internal_error` | Unexpected failure; details are logged, not returned |

Every response carries `x-request-id`. Problem Details uses
`application/problem+json` and includes `type`, `title`, `status`, `detail`,
`code` and optional `field`. The `type` is currently `about:blank` because no
problem-type catalogue is published; clients must use `code`, not prose.

Repository corruption is mapped to `internal_error`; the stored value is logged,
not returned. A missing repository yields `service_unavailable` rather than an
empty successful list.

---

## 7. REST contract

### Conventions

- Base path `/api/v1`; health probes are unversioned.
- JSON UTF-8; member names `snake_case`.
- IDs are opaque strings at the boundary.
- Timestamps are RFC 3339 UTC with `Z`.
- Lists are direct arrays inside a named object with `count` for the current
  small collections. Cursor pagination is not implemented.
- Mutations are not exposed in Phase 2.
- HTTPS is required in production. The API itself does not terminate TLS; the
  deployment boundary must.

### Implemented endpoints

| Method | Path | Response |
| --- | --- | --- |
| GET | `/health/live` | Liveness |
| GET | `/health/ready` | Readiness, 503 when unavailable |
| GET | `/api/v1/meta` | Service and API version |
| GET | `/api/v1/curriculum/subjects` | Subject list |
| GET | `/api/v1/curriculum/subjects/{subject_id}` | Subject and topics |
| GET | `/api/v1/curriculum/topics/{topic_id}` | Topic and objectives |
| GET | `/api/v1/curriculum/objectives/{objective_id}` | Objective, prerequisites, criteria, external mappings |
| GET | `/api/v1/curriculum/competencies` | Competency list |

The OpenAPI document is the authoritative HTTP shape:
[`contracts/openapi/quira.v1.json`](../../contracts/openapi/quira.v1.json).

### Deliberately unexposed

There are no learner, session, response, evidence, diagnosis, intervention or
mastery endpoints. D-010 and D-020 require authentication and ownership
enforcement to be implemented and verified before learner data is exposed;
D-020 resolves the auth direction but no auth code exists. Read-only curriculum
data contains no learner data and is allowed.

The Content Engine and Learning Engine contracts are specified in
[`docs/content/CONTENT_ENGINE.md`](../content/CONTENT_ENGINE.md) and
[`docs/learning/LEARNING_ENGINE.md`](../learning/LEARNING_ENGINE.md). They are
not implemented and are not part of the current HTTP contract.

---

## 8. AI contract boundary

Phase 2 provides the envelope and provenance types, not a provider call.

A future AI interaction must supply:

- the input evidence and context actually used;
- contract version and prompt version;
- provider and model identity;
- output schema and educational constraints;
- confidence or an explicit uncertainty state;
- validation status;
- a trace/activity identifier;
- timestamps.

A future AI output cannot:

- set mastery directly;
- create confirmed competence or a gap without human validation;
- omit provider/model;
- overwrite historical evidence;
- present a structurally valid answer as educationally correct.

The deferred Stage 5 harness will evaluate quality, failure modes, cost and
latency against the same contracts. Phase 2 (historical) did not implement
routing, escalation, prompt execution or trace storage, and neither does the
current tree.

---

## 9. Versioning and compatibility

- Domain contracts use explicit version strings; historical rows retain theirs.
- Adding an optional field is additive. Removing, renaming or changing the meaning
  of a required field requires a new contract version.
- Database migrations are forward-only and checksummed. Applied files are
  immutable.
- HTTP breaking changes require a new major path. Phase 2 is additive within
  `/api/v1`.
- The Flutter local schema uses explicit versions and fails loudly on an
  unregistered upgrade.
- Contract tests compare the migration surface and OpenAPI document against
  expected tables, constraints, paths and `snake_case` properties.

---

## 10. Test coverage

Results executed on 2026-11-24 with Rust 1.100.0.

| Area | Test location | Result |
| --- | --- | --- |
| Domain constructors and transitions | `src/domain/*` and other library unit tests | 109 pass |
| Seven educational edge cases (nine tests) | `tests/educational_edge_cases.rs` | 9 pass |
| Migration surface, append-only triggers, educational CHECKs, OpenAPI | `tests/contract_surface.rs` | 8 pass |
| Live PostgreSQL constraints | `tests/postgres_contract.rs` | 1 gated test returned early without `TEST_DATABASE_URL` |
| Curriculum HTTP handlers and errors | `src/http/curriculum.rs` tests | Included in library tests |

The live database test is **not** evidence that the migration has run on native
PostgreSQL. PGlite PostgreSQL 18.7 executed both migrations and 19 invariant
cases, but the native gate remains open. Flutter tests are authored but unrun.

---

## 11. Deferred contract work

- JSON Schema files and a registry.
- Generated Dart/Rust DTOs from one schema.
- A learner-facing OpenAPI surface.
- Authentication and authorization contracts.
- Sync request/response contracts and conflict codes.
- AI interpretation, diagnosis, questioning and intervention request/response
  schemas.
- Escalation, trace and cost contracts.
- Pagination, filtering and sorting conventions.
- Problem-type URIs beyond `about:blank`.
- Rate limiting and CORS policy.

These are deliberately deferred. Adding them requires the relevant phase and an
approved decision, not an undocumented field.
