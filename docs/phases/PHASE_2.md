# Phase 2 — Domain Contracts and Core Data Model

> **Historical record.** This document records Phase 2 as reported on
> 2026-10-31, under the former phase numbering. It predates the Stage 0 truth
> reset and is retained as evidence, not as the current roadmap. Current status
> is in [`README.md`](../../README.md); sequencing is in
> [`ROADMAP.md`](../../ROADMAP.md) Stage 0–6. Execution claims below were not
> re-run in Stage 0, and statements about future phases are superseded.

**Date:** 2026-10-31
**Status:** Reported implemented within the limits stated below. Rust checks and
tests were reported at the time; the PostgreSQL migration and Flutter/Dart code
were **not** executed in this environment.
**Approval:** No later stage started. The former “Phase 3” AI plan is superseded
by the Stage 0–6 roadmap; AI work is deferred to Stage 5.

---

## 1. Objective

Define Quira's educational language and persistence shape before building
learning workflows or AI features:

- Typed domain contracts for curriculum, assessment, responses,
  interpretations, evidence, diagnosis, intervention, mastery and audit.
- A PostgreSQL schema with keys, constraints, indexes, transactional integrity,
  historical preservation and an archival policy.
- A small real HTTP/repository boundary that does not expose learner data before
  authentication is decided.
- SQLite foundations for future offline response capture.
- Explicit decisions, documentation and tests for the educational invariants.

Phase 2 deliberately does **not** implement the learning engine, adaptive
questioning, AI orchestration, grading workflows, lessons, a question bank or the
full offline sync engine.

---

## 2. What was inspected

- The Phase 1 Rust, Flutter, prototype, contract and infrastructure baseline.
- The GLM Academy CDG Mathematics export. The Phase 2 record names
  `examples/math_cdg_v2.json`, but that file is **absent from the repository and
  Git history**, so this inspection cannot be reproduced from the current
  checkout. The counts below are the historical report.
- The export was reported to contain 450 entities: 103 knowledge components, 99
  task models, 162 methods, 82 items, 3 subjects and 1 misconception. It also
  contained 725 reified claims, 359 evidence records and 86 sources.
- It contains **no** `CurriculumFramework` or `CurriculumItem` rows. A topic
  hierarchy therefore cannot be derived from the export without fabricating it.
- Biology CDG assets were not started or modified.
- Toolchain at the time: Rust 1.99, Cargo, rustfmt and Clippy available; Flutter,
  Dart, PostgreSQL, `psql`, Docker/Podman and `sqlite3` CLI absent.

---

## 3. What was delivered

### 3.1 Domain modules (`services/api/src/domain/`)

| Module | Delivered |
| --- | --- |
| `curriculum.rs` | Source, subject, topic, objective, competency, prerequisites, external CDG references and alignment status |
| `assessment.rs` | Question identity, immutable versions, criteria, acceptable answers, assessment purpose and conditions, sessions |
| `learning.rs` | Study, practice, assessment, retention and transfer session lifecycle |
| `response.rs` | Draft/submitted/voided response lifecycle, exact question-version reference, idempotency |
| `interpretation.rs` | Immutable response interpretations, AI provenance rules, supersession and cited-evidence validation |
| `evidence.rs` | Categorical evidence, direction, basis, conditions, context label, delay, transfer context and summaries |
| `diagnosis.rs` | Misconception hypotheses, diagnostic findings and evidence links |
| `intervention.rs` | Planned, active, completed and cancelled actions with recorded outcomes |
| `mastery.rs` | Seven dimensions, objective-specific criteria and a conservative evaluator |
| `dimension.rs` | Shared mastery-dimension vocabulary used by evidence, assessment and mastery |
| `audit.rs` | Append-only audit events and status transitions |
| `contracts.rs` | Versioned operational inputs, envelopes and contract constants |
| `provenance.rs` | Origin, provider/model, validation status and bounded confidence |
| `ids.rs`, `time.rs`, `error.rs` | UUIDv7 identifiers, idempotency keys, RFC 3339 UTC validation and domain errors |

The domain modules do not import Axum, SQL, `tokio-postgres` or provider SDKs.

### 3.2 PostgreSQL schema

`services/api/migrations/20261030000200_domain_foundation.sql` adds:

- 29 tables covering curriculum and CDG provenance, questions and immutable
  versions, assessment criteria, sessions, responses, interpretations, evidence,
  hypotheses, findings, interventions, mastery, status history and audit.
- 2 views: objective evidence summary and latest mastery evaluation.
- 41 indexes and 24 triggers.
- Composite foreign keys that keep a question version aligned with its question,
  an assessment session aligned with its learning session and a topic parent
  aligned with its subject.
- Educational `CHECK` constraints, including: retention evidence needs a measured
  delay; transfer evidence needs a context; a single observation may only be
  insufficient evidence; AI-origin conclusions require human validation; mastery
  criteria require retention delay and transfer context where applicable.
- Append-only enforcement for interpretations, evidence, mastery evaluations,
  question versions, assessment criteria, status transitions, audit events and
  evidence join tables.
- Explicit supersession chains with partial unique indexes preventing two
  successors for one record.
- External CDG references with exactly one local target and
  `verified`/`inferred`/`unverified` status; a verified mapping requires
  confidence.

No server-side foreign key uses `ON DELETE CASCADE`. Curriculum rows are retired
with `archived_at`; learner history is retained.

### 3.3 HTTP and repository boundary

- `repository/` defines a curriculum port and an explicit-SQL PostgreSQL adapter
  using `deadpool-postgres`/`tokio-postgres`.
- `AppState` holds an optional repository. Curriculum routes fail closed with
  `503 service_unavailable` when it is absent.
- Read-only endpoints:
  - `GET /api/v1/curriculum/subjects`
  - `GET /api/v1/curriculum/subjects/{subject_id}`
  - `GET /api/v1/curriculum/topics/{topic_id}`
  - `GET /api/v1/curriculum/objectives/{objective_id}`
  - `GET /api/v1/curriculum/competencies`
- Problem Details, request IDs, `snake_case` JSON and stable error codes are
  implemented.
- No learner, response, evidence, diagnosis, intervention or mastery endpoint is
  exposed. Authentication remains open (O-002), so D-010 still applies.

### 3.4 Contracts

- `contracts/openapi/quira.v1.json` is version `0.2.0` and describes the
  implemented curriculum surface plus health and metadata.
- Version constants exist for domain, evidence, assessment, diagnosis, mastery
  and AI interpretation contracts.
- `ContractEnvelope<T>` carries contract version, provenance and payload.
- AI-origin interpretations can be stored as structurally validated but cannot
  become conclusive without human validation.

No JSON Schema registry or generated DTO pipeline was added. The Rust types,
OpenAPI document and static contract tests are the Phase 2 contract surface.

### 3.5 Flutter offline foundation

`apps/mobile/lib/core/database/app_database.dart` raises the SQLite schema to
version 2 and adds:

- disposable cached subjects, topics, objectives and mastery criteria;
- a durable `response_outbox` with client mutation ID, question version, contract
  version, explicit state (`pending`, `in_flight`, `synced`, `rejected`,
  `conflict`), retry metadata and server response ID;
- sync cursors;
- foreign keys, uniqueness, answer-presence checks and local mastery-criteria
  checks equivalent to the server's retention, transfer and evidence/session
  rules.

The server remains authoritative for evidence and mastery. There is no sync
engine, conflict-resolution algorithm or local mastery computation.

### 3.6 Documentation and decisions

- Six domain documents: `DOMAIN_MODEL.md`, `ENTITY_RELATIONSHIPS.md`,
  `LEARNER_EVIDENCE_MODEL.md`, `ASSESSMENT_MODEL.md`, `MASTERY_MODEL.md`,
  `DOMAIN_CONTRACTS.md`.
- ADRs 0009–0014: evidence history and immutability, multidimensional mastery,
  CDG boundary, read-only curriculum API, SQLite offline foundation and
  UUIDv7/idempotency.
- Updated `ARCHITECTURE.md`, `PROJECT_CONTEXT.md`, `ROADMAP.md`, `DECISIONS.md`,
  `DEVELOPMENT.md`, `README.md` and `services/api/README.md`.
- Decision register additions D-014–D-019 and resolution notes for O-001, O-003,
  O-004, O-005 and O-008.

---

## 4. Directory additions

```text
services/api/src/
├── domain/
│   ├── assessment.rs       questions, versions, criteria, sessions
│   ├── audit.rs            audit events and status transitions
│   ├── contracts.rs        versioned inputs and envelopes
│   ├── curriculum.rs       subjects, topics, objectives, competencies, CDG refs
│   ├── diagnosis.rs        hypotheses and findings
│   ├── dimension.rs        shared mastery-dimension vocabulary
│   ├── error.rs            domain failures
│   ├── evidence.rs         evidence, conditions and summaries
│   ├── ids.rs              UUIDv7 IDs and idempotency keys
│   ├── interpretation.rs   response interpretations
│   ├── intervention.rs     intervention lifecycle
│   ├── learning.rs         learning-session lifecycle
│   ├── mastery.rs          criteria and conservative evaluator
│   ├── provenance.rs       origin, validation and confidence
│   ├── response.rs         response lifecycle
│   └── time.rs             RFC 3339 UTC validation
├── http/curriculum.rs      read-only curriculum handlers
├── repository/mod.rs       curriculum port
├── repository/postgres.rs  explicit-SQL adapter
└── migrations/20261030000200_domain_foundation.sql

contracts/openapi/quira.v1.json
apps/mobile/lib/core/database/app_database.dart
apps/mobile/test/app_database_test.dart
docs/domain/*.md
docs/adr/0009–0014
services/api/tests/educational_edge_cases.rs
services/api/tests/contract_surface.rs
services/api/tests/postgres_contract.rs
```

---

## 5. Verification

### 5.1 Reported executed and passed

| Check | Command | Reported result |
| --- | --- | --- |
| Rust formatting | `cargo fmt --all -- --check` | Passed |
| Rust compilation | `cargo check --all-targets` | Passed |
| Rust lint | `cargo clippy --all-targets -- -D warnings` | Passed, no warnings |
| Rust tests | `cargo test --all-targets` | 83 library, 6 contract, 9 edge-case, 1 gated test reported |
| API liveness | `GET /health/live` | `200`, version `0.2.0` |
| API readiness without DB | `GET /health/ready` | `503 application/problem+json`, `service_unavailable` |
| API metadata | `GET /api/v1/meta` | `200`, `api_version` = `v1` |
| Curriculum without repository | `GET /api/v1/curriculum/subjects` | `503 service_unavailable`, not an empty success |
| Unknown route | `GET /api/v1/nope` | `404`, `not_found` |
| Malformed identifier | `GET /api/v1/curriculum/subjects/not-a-uuid` | `400`, `invalid_request`, field `subject_id` |
| Request IDs | `GET /health/live` with and without `x-request-id` | Generated UUID returned; supplied `smoke-phase-2` preserved |
| OpenAPI syntax | Python `json.load` | Valid JSON; version `0.2.0`; 8 paths |
| Static SQLite schema | Python `sqlite3` 3.45.1, foreign keys on | 10 schema statements executed; retention, transfer, session-count and empty-answer checks rejected invalid rows |
| Markdown links | Relative-link check | 98 links checked; 0 missing |

The Rust suite includes the four new interpretation tests, the context-label
handling used by the context edge case and the question-revision invariant.

### 5.2 The seven educational edge cases

The Phase 2 record reports all seven covered by nine tests in
`services/api/tests/educational_edge_cases.rs`:

| Edge case | Test evidence |
| --- | --- |
| One incorrect answer must not classify incompetence | A single wrong observation is `insufficient_evidence`; it cannot become an identified gap |
| A difficult correct answer must not award mastery | A correct answer to a complexity-5 task is still one observation; mastery remains insufficient |
| Competence in one context distinct from struggle in another | Routine symbolic support and unfamiliar word-problem contradiction remain separate context labels and produce conflict |
| Conflicting records preserved and investigated | Supporting and contradicting records both remain; summary and mastery report conflict |
| Uncertain AI diagnosis distinct from confirmed finding | Hypotheses are separate from findings; AI findings require human validation and at least two usable evidence records |
| Insufficient evidence must not appear mastered | Criterion with no qualifying evidence returns `insufficient_evidence` |
| Question change must not alter historical records | A submitted response keeps its original question-version ID after a new version supersedes the old one |

These are domain-level integration tests. They do **not** prove the PostgreSQL
constraints execute, because the database has not run.

### 5.3 Not executed — blocked

| Check | Reason | Consequence |
| --- | --- | --- |
| Migration against PostgreSQL | PostgreSQL, `psql`, Docker/Podman absent | SQL and triggers never executed |
| Live constraint and repository test | No `TEST_DATABASE_URL` | `postgres_contract` reports pass by **skipping**; this is not verification |
| `flutter pub get` / `flutter analyze` | Flutter/Dart SDK absent | Dart code not compiled or analysed |
| `flutter test` / `dart format` | SDK absent | SQLite schema tests and formatting unverified |
| Android runner/device build | SDK and device absent | No installable app |
| CI workflow | GitHub Actions unavailable locally | Workflow authored, not run |
| Production TLS connection | No PostgreSQL server | rustls path not integration-tested |
| Low-end Android performance | No SDK/device | No performance claim |
| API smoke against real curriculum data | No database and no importer | Curriculum endpoints were tested with a fake repository and fail-closed path only |

### 5.4 Verification integrity

- The gated PostgreSQL test is counted as “1 test reported” but it **skips** when
  `TEST_DATABASE_URL` is unset. It is not evidence that the migration works.
- The static SQLite check executed SQL extracted from the Dart source with Python
  `sqlite3`; it did not execute Dart or `sqflite`. Dart formatting and analysis
  remain unverified.
- The OpenAPI check is JSON parsing plus static contract tests, not full OpenAPI
  semantic linting.
- The API smoke test ran without PostgreSQL. It proves route/error/request-ID
  behaviour and fail-closed curriculum handling, not repository query
  correctness.
- The prototype was not changed in Phase 2 and its Phase 1 results were not
  re-run.

---

## 6. Deviations from the Phase 2 sketch

1. **No learner HTTP endpoints.** Authentication/authorization (O-002) remains
   open, so only read-only curriculum reference data is public. Learner,
   response, evidence, diagnosis, intervention and mastery contracts exist in
   Rust but have no HTTP adapter.
2. **No JSON Schema registry or generated DTOs.** Versioned Rust contracts,
   the OpenAPI document and static tests provide the Phase 2 contract surface.
   A schema registry and generated Dart/Rust DTOs remain future work.
3. **No response/evidence persistence adapter.** Only the curriculum port has a
   PostgreSQL adapter. The schema and domain types for learner records are ready,
   but no application workflow writes them.
4. **No lesson, learning-resource or persisted study-goal aggregate.** These were
   not represented by weak placeholders. They are named deferrals.
5. **No CDG importer.** The Phase 2 record states that the export was inspected
   and referenced through the external-reference boundary, but no bulk import was
   written and no topic hierarchy was fabricated. The named file is absent from
   the repository and Git history. Biology remains on hold.
6. **No full offline sync engine.** SQLite schema v2 provides the cache, outbox
   and cursors only.
7. **No AI orchestration, provider adapter, prompt execution, trace store or
   harness.** Provenance and contract types are present; no model call exists.
8. **No deterministic grading, adaptive selection or mastery persistence
   workflow.** The conservative evaluator is in-memory and tested.
9. **Migration is unexecuted.** PostgreSQL was unavailable throughout Phase 2.
   The migration is authored and statically tested, not verified against a live
   server.
10. **Flutter is unverified.** The SDK was unavailable. The SQL was independently
    syntax-checked with Python `sqlite3`, which is weaker than running the Dart
    tests.

---

## 7. Decisions made

| ID | Decision |
| --- | --- |
| D-014 | UUIDv7 server IDs exposed as opaque strings; separate client idempotency keys |
| D-015 | Append-only evidence, interpretations, mastery evaluations, versions, transitions and audit; explicit supersession; no global event sourcing |
| D-016 | Objective- and dimension-specific mastery with conservative evidence thresholds and explicit conflict/insufficient outcomes |
| D-017 | Keep Quira's curriculum model; reference real CDG records with provenance and verified/inferred/unverified status; do not invent missing hierarchy |
| D-018 | Phase 2 exposes read-only curriculum only |
| D-019 | SQLite schema v2 is an offline foundation, not a sync engine |

ADRs 0009–0014 record the context, alternatives and consequences.

---

## 8. Open decisions and deferred work

| ID | Status | Effect on Phase 2/3 |
| --- | --- | --- |
| O-002 | Open | Authentication/authorization still blocks learner endpoints |
| O-003 | Partially resolved | Idempotency and outbox shape fixed; sync conflict algorithm deferred |
| O-004 | Partially resolved | Categorical evidence and conservative mastery fixed; numerical and per-context policy deferred |
| O-006 | Open | AI data handling, redaction and retention not decided; no AI calls exist |
| O-007 | Open | Deployment platform not chosen |
| O-008 | Open | CI PostgreSQL service container not configured |
| O-009 | Open | Android runner exists in the current repository; application ID and release signing remain unresolved |
| O-010 | Open | Content licensing and official exam alignment not claimed |

Deferred beyond Phase 2: AI harness/orchestration, adaptive item selection,
deterministic and rubric grading workflows, lessons and media, full offline sync,
per-context mastery policy, numerical knowledge tracing, retention automation,
analytics, classroom features and production deployment manifests.

---

## 9. Known limitations

- The 29-table migration has never run against PostgreSQL. Constraint, trigger,
  composite-key and view behaviour is unproven.
- The gated PostgreSQL test skips without a disposable database.
- The curriculum repository adapter has not been exercised against a real
  database or real curriculum rows.
- No importer or seed data exists, so a fresh database would return empty
  curriculum lists even if the migration ran.
- Flutter/Dart code has not been compiled, analysed, formatted or tested with the
  SDK. The static SQL check is not a substitute.
- There is no authentication, authorization, CORS or rate limiting. Learner data
  is intentionally unexposed.
- There is no response/evidence/mastery write path or API.
- There are no AI adapters, prompts, traces, evaluations or model results.
- There is no sync engine, conflict policy or server-client reconciliation.
- Production database TLS is a deployment requirement; `sslmode` is not enforced
  by configuration validation.
- The repository had no commits when this record was written; it now has commit
  history, so the original statement is retained only as historical context.
- Disk headroom remains limited; dependency additions must be deliberate.

---

## 10. Exit criteria status

| Criterion | Status |
| --- | --- |
| Response, objective and evidence can be represented | Reported met in domain types and PostgreSQL schema; no HTTP retrieval path |
| Contracts validate deterministically and reject prohibited shapes | Reported met in Rust constructors, domain tests and static SQL/OpenAPI tests |
| Migrations apply cleanly from an empty database and from Phase 1 schema | **Unverified** — no PostgreSQL |
| Flutter and API DTOs checked against the same contract | **Not met** — no learner DTOs or generated contract check; Flutter unrun |
| Decisions cover identity, auth, idempotency and sync rules | Identity/idempotency/sync direction recorded; **authentication remains open** |
| Historical records and supersession preserved | Implemented in domain and schema; live trigger behaviour unverified |
| Mastery cannot be awarded from insufficient evidence | Reported implemented and tested at domain level; no learner API |
| Seven educational edge cases covered | Reported met by nine domain tests |

Phase 2 is therefore **reported implemented but not fully verified**. The
unverified items are environmental or require an authentication decision; they
are not hidden.

---

## 11. Recommended next phase (historical; superseded)

The recommendation below was written before the Stage 0 reset. It is retained as
historical context; the current sequence is Stage 0–6, with AI deferred to Stage
5. The verification items remain valid prerequisites and are scheduled in Stage
1.

Proceed to the next implementation work only after approval and, preferably,
after running the blocked verification in a capable environment:

1. Apply both migrations to an empty disposable PostgreSQL database and run the
   gated repository/constraint test.
2. Run `flutter pub get`, `dart format --check`, `flutter analyze` and
   `flutter test`; generate and review the Android runner.
3. Add a CI PostgreSQL service container and execute the workflow.
4. Decide authentication and authorization (O-002) before any learner endpoint.
5. Add a minimal curriculum seed/import path with real provenance if the next
   phase needs curriculum data.

AI work (Stage 5) must not introduce provider-specific types into the domain,
bypass provenance/validation, treat structurally valid AI output as a confirmed
educational conclusion, or expose learner data before authentication is approved.

---

## 12. Approval gate

Phase 2 is reported. No later implementation stage started. This historical
record is retained for evidence; current status and sequencing are in
[`README.md`](../../README.md) and [`ROADMAP.md`](../../ROADMAP.md).
