# Quira — System Architecture

**Status:** approved architecture direction; historical Phase 2 domain foundation
implemented in source and SQL. The consolidated direction of 2026-11-27 approves
native authentication, a governed Content Engine and a Learning Engine with a
guided lesson runtime as design; **none of those three subsystems is
implemented**. This document describes design and intended boundaries; it is not
proof that the design is integrated or verified. The authoritative current
status is in [`README.md`](README.md). Last reviewed 2026-11-27. Product
requirements are in [`PROJECT_CONTEXT.md`](PROJECT_CONTEXT.md). Decisions and
their status are in [`DECISIONS.md`](DECISIONS.md). The domain model is documented
in [`docs/domain/`](docs/domain/); the new contracts are in
[`docs/content/`](docs/content/), [`docs/identity/`](docs/identity/) and
[`docs/learning/`](docs/learning/).

---

## 1. Architectural principles

1. **One coherent system first.** A modular monolith, not microservices. Extract
   a service only for demonstrated scaling, deployment, resource-isolation,
   security or reliability reasons.
2. **Educational integrity is an architectural constraint.** Evidence, mastery,
   diagnosis and assessment are domain concepts with explicit contracts, not
   prompt strings or UI labels.
3. **Offline-first is designed in.** The device records learning locally and
   synchronises; it never fakes online AI reasoning.
4. **AI is governed.** Provider-specific code sits behind adapters; educational
   behaviour is defined by versioned contracts and evaluated separately from
   structural validity.
5. **Boring, observable infrastructure.** PostgreSQL, one Rust API, object
   storage, explicit migrations, structured logs and health probes. No service
   mesh, Kubernetes or event bus until there is evidence it is needed.
6. **No premature packages.** Add a shared package or service only when a second
   real consumer exists.
7. **Content is governed.** Published lessons, questions and assets are
   versioned, provenance-bearing and immutable. The Content Engine owns
   validation, approval, publishing and rollback; a learner session pins the
   versions it uses.
8. **Identity is guest-first and Quira-owned.** A learner can start without
   registration; the canonical learner ID belongs to Quira, and provider
   identities map to it rather than replacing it.
9. **Learning state is domain-owned.** The Learning Engine owns lesson
   progression and evidence-based decisions. AI may propose interpretations,
   questions or interventions; it cannot publish content, write arbitrary
   learner state or declare mastery.

---

## 2. System context

```text
┌──────────────────────────────┐
│ Flutter app (Android first)  │
│ UI · local SQLite · outbox   │
└──────────────┬───────────────┘
               │ HTTPS /api/v1 (REST + JSON)
┌──────────────▼─────────────────────────────────────────────┐
│ Rust monolith (services/api)                               │
│                                                            │
│  HTTP transport → application workflows → domain rules     │
│         │                 │                  │             │
│         │                 ├─ learner evidence │             │
│         │                 ├─ assessment       │             │
│         │                 └─ AI orchestration │             │
│         │                          │           │            │
│         │                          ▼           │            │
│         │                  model adapters ─────┼──► providers
│         │                                      │            │
│         └──────────────► PostgreSQL ◄──────────┘            │
│                        object storage (media)               │
└────────────────────────────────────────────────────────────┘

Offline evaluation harness (evals/) ──► same contracts + adapters
                                         (never production data without consent)
```

The React prototype under `apps/web-prototype` is outside this runtime. It is a
design and interaction reference.

### 2.1 Content, identity and learning boundaries

The approved direction adds three first-class boundaries inside the same Rust
process and PostgreSQL database. They are not microservices.

```text
Git-backed authoring ──► Content Engine ──► published, immutable packages
                              │                        │
                              │ provenance, approval   │ pinned versions
                              ▼                        ▼
                        PostgreSQL  ◄──────────  Learning Engine
                              ▲                        │
                              │                        │ responses/evidence
                        Identity  ────────────────────┘
                     (guest + accounts)          mastery decisions
                              │
                              ▼
                         AI harness (proposal only)
```

| Boundary | Owns | Must not own |
| --- | --- | --- |
| Identity | Guest/account identity, sessions, credentials, authorization | Educational evidence or content |
| Content Engine | Packages, provenance, validation, approval, publishing, delivery, rollback | Learner progression or AI decisions |
| Learning Engine | Lesson runtime, baseline, evidence creation, mastery invocation, adaptation | Content authoring or provider calls |

The existing Phase 2 domain model remains the shared educational vocabulary.
These boundaries add workflows and storage; they do not replace the evidence,
assessment, diagnosis or mastery contracts.

---

## 3. Monorepo structure

```text
quira/
├── apps/
│   ├── mobile/                  Flutter production application
│   └── web-prototype/           Preserved React design prototype
├── services/
│   └── api/                     Rust backend monolith
│       ├── migrations/          Ordered, checksummed PostgreSQL migrations
│       └── src/
│           ├── bin/migrate.rs   Explicit migration command
│           ├── config.rs        Environment configuration
│           ├── db/              Pool, TLS and migration runner
│           ├── domain/          Educational types and invariants
│           ├── error.rs         RFC 9457 boundary
│           ├── http/            Router, health, metadata, curriculum reads
│           ├── repository/      Ports and the PostgreSQL curriculum adapter
│           ├── state.rs         Shared application state
│           └── telemetry.rs     Tracing setup
├── contracts/
│   ├── openapi/                 Language-neutral HTTP contracts
│   └── README.md                Contract categories and versioning rules
├── infra/                       Local infrastructure manifests
├── evals/                       Harness, datasets and reports (deferred; Stage 5)
├── docs/
│   ├── adr/                     Architectural Decision Records
│   ├── ai/                      AI harness and contract design
│   ├── content/                 Content Engine specification
│   ├── domain/                  Educational domain model
│   ├── identity/                Authentication and identity specification
│   ├── learning/                Learning Engine specification
│   ├── phases/                  Historical phase records
│   └── archive/                 Superseded documents
├── PROJECT_CONTEXT.md
├── ARCHITECTURE.md
├── ROADMAP.md
├── DECISIONS.md
├── DEVELOPMENT.md
├── README.md
├── Makefile
└── .github/workflows/ci.yml
```

### Why this structure

| Directory | Rationale |
| --- | --- |
| `apps/mobile` | The production client is a distinct deployable artefact with its own SDK, tests and release cadence. Keeping it under `apps/` prevents backend conventions leaking into Flutter code. |
| `apps/web-prototype` | Preserves historically tested learner-state behaviour and visual decisions without pretending the React stack is production. It has its own `package.json` and verification script; typecheck, 40/40 tests and the build passed on 2026-11-24. |
| `services/api` | One deployable backend. The plural `services/` leaves room for a genuinely independent extraction later, not an invitation to create one now. |
| `contracts` | Language-neutral source of truth shared by Flutter, Rust, the harness and future clients. Avoids generated DTOs being owned by one runtime. |
| `evals` | Evaluation datasets, contracts under test, prompts and reports have a different lifecycle and confidentiality profile from production code. Separation keeps them out of the API image while preserving atomic changes in one commit. |
| `infra` | Local and deployment manifests. No application logic. |
| `docs` | Architecture, ADRs, phase evidence and archived proposals. Phase records state what was reported as verified at the time. |
| Root files | One README, one Makefile, one CI workflow and one ignore file for the repository. |

**No shared Dart package yet.** There is one Flutter consumer. A second consumer
or a demonstrated reuse boundary should precede extraction.

**No Cargo workspace yet.** `services/api` is a standalone crate. When the
Stage 5 AI harness needs the same provider adapters, introduce a Cargo workspace
with shared library crates rather than duplicating clients. Do not create empty
crates now.

---

## 4. Backend module boundaries

Phase 2 implements the educational domain and its PostgreSQL schema. The
following logical modules remain the approved boundaries. They live inside the
single Rust process and communicate through explicit Rust interfaces; only the
modules marked *implemented* have code today.

| Module | Responsibility | Must not own | Current code (Phase 2 baseline) |
| --- | --- | --- | --- |
| Identity and access | Guest/account identity, sessions, credentials, authorization | Learner evidence rules | Approved direction; spec only; no code or tables |
| Learner profiles | Goals, study configuration, preferences, accessibility settings | Assessment scoring | Table only |
| Curriculum and CDG integration | Subjects, topics, objectives, prerequisites, provenance | Learner mastery claims | Implemented |
| Content Engine | Structured packages, lessons/steps, media metadata, provenance, validation, approval, publishing, delivery, rollback | Learner progression or AI decisions | Question/version lifecycle only; no package, lesson, publishing or delivery workflow |
| Learning Engine | Lesson runtime, baseline, progression, evidence creation, mastery invocation, next-action policy | Content authoring or provider SDK calls | Session lifecycle only; no lesson runtime |
| Question and assessment engine | Item selection, response capture, deterministic grading, assessment definitions | Diagnosis prose | Definitions and response capture; no selection or grading |
| Learner evidence | Evidence records, classifications, uncertainty, conflicting evidence | Model invocation | Implemented |
| Diagnosis | Hypothesis generation and investigation workflow | Unvalidated permanent labels | Types and transitions; no workflow |
| Adaptive questioning | Selection policy for the next informative question | Content authoring | Part of the approved Learning Engine; no selection policy implemented |
| Intervention | Hints, explanations, remediation, sequencing decisions | Direct model calls | Types and lifecycle; no delivery |
| Mastery and progress | Objective-specific mastery dimensions, retention/transfer records | A single global percentage | Conservative evaluator implemented |
| AI orchestration | Build permitted context, invoke contracts, validate outputs, persist traces | Educational policy definitions, content publishing, learner-state authority or mastery claims | Design spike only; module declared, compiles and mock-tested; no HTTP path |
| Model adapters | Provider-independent request/response mapping, retries, usage and cost | Learner state | Design spike only; `MockAdapter` only; module declared and mock-tested |
| Model harness and evaluation | Dataset execution, comparison, quality and failure analysis | Production request path | Design spike only; in-memory store, no datasets or runs |
| Escalation and routing | Capability-driven routing and escalation records | Unconditional “try a bigger model” | Design intent only; deferred |
| Offline synchronisation | Change intake, idempotency, conflict detection | AI reasoning while offline | SQLite outbox foundation; no sync engine |
| Analytics and audit | Operational and audit events with data minimisation | Mastery inference | Audit types and append-only schema |

Dependency rule: transport → application workflows → domain rules; adapters
depend inward on domain ports. Domain modules never import HTTP, SQL or provider
SDKs. Circular dependencies are prohibited.

A practical file layout has emerged with real code:

```text
src/
  domain/<context>/        pure types and rules
  http/                    transport and DTO mapping
  repository/              ports and PostgreSQL adapters
  bin/                     API and migration entry points
```

Application workflows and AI/object-storage adapters are added when a real
workflow needs them. Do not create empty directories in advance.

---

## 5. HTTP API conventions

- **Base path:** `/api/v1`. Breaking changes require a new major path. Additive
  fields are allowed within v1.
- **Format:** JSON, UTF-8, `application/json`. Request and response member names
  use `snake_case`, matching Rust and PostgreSQL and avoiding per-field rename
  noise.
- **Resources:** nouns, plural where a collection exists. Verbs belong to
  workflow endpoints only when the operation is not a resource mutation.
- **Errors:** RFC 9457 `application/problem+json` with `type`, `title`, `status`,
  `detail` and a stable machine-readable `code`. Internal errors never leak
  database or provider detail.
- **Time:** RFC 3339 UTC timestamps with `Z`. Durations in integer seconds unless
  a contract states otherwise.
- **IDs:** opaque strings at the API boundary. Phase 2 selected server-generated
  UUIDv7, exposed as text. Clients must not parse or sort IDs. Offline mutations
  use a separate client idempotency key, unique per learner.
- **Request correlation:** `x-request-id` is accepted or generated and returned.
  Logs and traces include it.
- **Health:** `/health/live` (process alive) and `/health/ready` (dependencies
  usable) are unversioned operational endpoints. Readiness fails closed.
- **Lists:** direct arrays are acceptable for small fixed collections; paginated
  collections use an object with `items` and a cursor. Phase 2 uses named lists
  with a `count`; cursor pagination is deferred.
- **Mutations:** idempotency keys are required for retryable offline sync. The
  domain input exists; learner mutation endpoints are not exposed until
  authentication and ownership enforcement are implemented and verified.
- **Auth:** opaque bearer session tokens over TLS, approved by D-020. Guest
  access and email/password accounts are the approved direction; no
  authentication code or route exists. No learner endpoint is public. Only
  read-only curriculum reference data is exposed because it contains no learner
  data.
- **Deprecation:** announce in the contract, keep the old shape for at least one
  client release, and record the decision.

Current endpoints:

| Method | Path | Purpose |
| --- | --- | --- |
| GET | `/health/live` | Process liveness; no database required |
| GET | `/health/ready` | Database readiness; 503 Problem Details when unavailable |
| GET | `/api/v1/meta` | Service name, crate version and API version |
| GET | `/api/v1/curriculum/subjects` | Current subjects |
| GET | `/api/v1/curriculum/subjects/{subject_id}` | Subject and its topics |
| GET | `/api/v1/curriculum/topics/{topic_id}` | Topic and its objectives |
| GET | `/api/v1/curriculum/objectives/{objective_id}` | Objective, prerequisites, mastery criteria and external mappings |
| GET | `/api/v1/curriculum/competencies` | Competencies |

Curriculum routes fail closed with `503 service_unavailable` when the repository
is not configured.

The implemented HTTP surface also includes native authentication, learner
content delivery, Learning Engine sessions and the staff Content Engine
workflow. Learner and staff routes require a bearer session; staff publishing
requires the `administrator` role. There is no generic diagnosis, intervention
or mastery HTTP endpoint, and learner schemas omit answer keys.

The OpenAPI description for the implemented endpoints is
[`contracts/openapi/quira.v1.json`](contracts/openapi/quira.v1.json), with a
human-readable coverage list in [`contracts/README.md`](contracts/README.md).

---

## 6. Persistence

### PostgreSQL (server)

- PostgreSQL is the system of record for identity, curriculum, content metadata,
  sessions, responses, evidence, diagnoses, assessment decisions, interventions,
  mastery and AI traces.
- Phase 2 adds 30 tables: curriculum and CDG provenance, questions and immutable
  versions, sessions, responses and interpretations, evidence, hypotheses and
  findings, interventions, mastery evaluations, items, external references,
  status history and audit. Two views expose evidence summary and the latest
  mastery evaluation.
- The current schema has **no** accounts, credentials, auth sessions, content
  packages, lessons, lesson-step state or delivery manifests. Those require new
  forward migrations; the existing domain migration must not be edited again.
  See [`docs/MIGRATION_INTEGRITY.md`](docs/MIGRATION_INTEGRITY.md).
- Connections use `deadpool-postgres` over `tokio-postgres` with rustls and
  webpki roots. Production requires TLS; local development may use the compose
  database.
- No ORM. Queries are explicit SQL through `tokio-postgres`, with explicit row
  mapping in `repository/postgres.rs`.
- The API fails startup if a configured database is unreachable. Readiness
  probes the pool at request time.
- Migrations are ordered `.sql` files applied by `src/bin/migrate.rs`. The runner
  takes a PostgreSQL advisory lock, records a SHA-256 checksum in
  `quira_migrations`, and refuses to run if an applied file has changed.
- Applying migrations is explicit and separate from API startup. A deployment
  runs the migration binary as a release step, then starts the API.
- Migration files are immutable once applied. Corrections arrive as new files.
- Append-only tables reject `UPDATE` and `DELETE` by trigger. Corrections create
  superseding rows. Foreign keys use `RESTRICT`; there is no server-side cascade.
- The Phase 2 migration has been executed under PGlite PostgreSQL 18.7 in this
  environment (30 tables, 166 checks, 78 foreign keys, 29 triggers, 100 indexes,
  2 views; 19 invariant cases and both views passed). It has **not** been applied
  to a native PostgreSQL server because PRoot cannot initialize the server's
  shared memory. The gated `tokio-postgres` test still requires a native
  disposable database.

### SQLite (device)

- `sqflite` owns local persistence on Android.
- Schema version 2 added read-through curriculum cache tables, mastery criteria
  cache, a durable response outbox and sync cursors; schema version 3 adds the
  onboarding profile and ordered subjects. The cache is disposable; the outbox
  is the only place an unsynchronised learner response lives.
- The outbox has explicit states (`pending`, `in_flight`, `synced`, `rejected`,
  `conflict`), retry counters and server response ID. It does not resolve
  conflicts automatically.
- Learner evidence may be cached for offline explanation in a later stage, but
  server-side evidence remains authoritative once synchronised.
- Deterministic grading may run offline only for validated content and rules.
  AI-dependent interpretation is queued and clearly marked pending.
- The Flutter sync path drains pending responses when the lesson screen loads,
  preserves the learner ID and idempotency key, and stops on rejected or
  conflicting responses for explicit handling. The Dart schema and tests now run
  under Flutter 3.50.1; an Android build and device journey remain unverified.

### Object storage

Large media and generated assets will live in object storage behind a domain
port. The provider is not selected. URLs must be signed and short-lived; the
database stores object keys and metadata, not permanent public URLs.

---

## 7. AI architecture

This section defines the intended AI boundary. A partial AI design and
implementation spike exists in `services/api/src/ai/`. Its adapter, experiment and
orchestration modules are declared in `ai/mod.rs`, compile and pass mock-only
tests, but there is no HTTP integration, durable store, dataset or provider call.
No AI output reaches a learner-facing decision. The spike is deferred to Stage 5
(D4).

```text
application workflow
   │  builds permitted context from learner + curriculum + evidence
   ▼
AI orchestration ──► contract registry (versioned)
   │                     │
   │                     ├─ operational schema validation
   │                     └─ educational constraints and prohibited outputs
   ▼
model router ──► primary adapter ──► provider
   │                  │
   │                  └─ trace: prompt version, model, usage, latency, cost
   └──► escalation adapter (only when routing criteria justify it)
   ▼
validated result or explicit insufficient-evidence / failure outcome
   │
   ▼
evidence update / diagnosis / assessment / intervention proposal
```

Rules:

- Provider SDK types never cross the adapter boundary.
- Contracts are versioned independently of models and prompts.
- Output validation failure is a first-class outcome, not a retry-forever loop.
- Escalation records why it happened and whether it improved the result.
- A model output is evidence for a decision, never the decision itself.
- No AI call is simulated while offline.
- Trace storage minimises student content and follows the retention policy.
- AI cannot approve or publish content, mutate a published content version, write
  arbitrary learner state, or declare mastery. Those are domain and human
  authorities.
- AI may propose an interpretation, diagnosis, question or intervention only
  through a versioned contract with provenance and validation status.

The independent harness lives in `evals/`. It runs the same contracts and
adapters against versioned datasets, measures quality as well as cost/latency,
and produces comparison reports. It must never be imported by the production
request path.

---

## 8. Curriculum Dependency Graph boundary

The CDG is an external, unfinished asset. Quira integrates it behind a
curriculum-source port rather than importing its storage format everywhere.

The historical Phase 2 record states that the GLM Academy Mathematics export at
`examples/math_cdg_v2.json` was inspected. That file is **absent from the
repository and Git history**, so the inspection is not reproducible from this
checkout. The record reported 450 entities (103 knowledge components, 99 task
models, 162 methods, 82 items, 3 subjects and 1 misconception), 725 reified
claims, 359 evidence records and 86 sources. It reported no
`CurriculumFramework` or `CurriculumItem` rows. Quira therefore keeps its own
curriculum model and does not invent a topic hierarchy from the export.

The boundary exposes:

- local subjects, topics, objectives and competencies;
- source rows with version, retrieval time, hash and licence note;
- verified, inferred and unverified external mappings;
- confidence and provenance where the source provides it;
- exactly one local target per external reference.

Rules:

- A graph edge is a hypothesis about curriculum structure, not evidence of
  learner mastery or transfer.
- Missing mappings remain missing; they are not invented to complete a path.
- Official JAMB/WAEC alignment is not claimed without documented evidence.
- The external export is referenced, not copied wholesale into Quira tables.
- Biology CDG work requires separate authorization and is not started.

---

## 9. Offline synchronisation direction

The mobile app is local-first for study:

1. Downloaded content and validated rules are stored locally.
2. A study session writes responses and checkpoints locally, transactionally.
3. An outbox records mutations with client-generated idempotency keys.
4. Sync pushes the outbox when connectivity is available and pulls content and
   server decisions incrementally.
5. The server validates, deduplicates and records evidence; conflicts are
   surfaced or resolved by explicit rules, never last-write-wins by default.
6. AI-dependent outcomes return later and are linked to the original response.

The historical Phase 2 work implemented steps 1 and 3 as schema foundations:
cached curriculum, cached mastery criteria, a response outbox and sync cursors.
Schema version 4 adds delivery-manifest and lesson-state caches plus a
`response_outbox.step_id` column while preserving existing data. The server
remains authoritative for evidence and mastery. Pending responses are retried
with their learner ID and idempotency key; rejected and conflicting responses are
retained for explicit handling. Conflict policy beyond stop-and-report remains a
Stage 4 decision; the full policy is recorded in `DECISIONS.md` (D-019, O-003).

The Content Engine delivery manifest and the Learning Engine lesson runtime are
implemented consumers of this offline foundation. Delivery manifests are cached
and hash-pinned; queued responses carry the learner ID and client idempotency
key. AI-dependent feedback is not simulated.

---

## 10. Security and privacy

- Production traffic must use TLS, including database connections. The current
  configuration validates the `postgres://`/`postgresql://` scheme but does not
  yet enforce `sslmode=verify-full`; deployment must set it explicitly. Enforcing
  it in code remains an open pre-production requirement.
- Secrets from environment or a platform secret store; never committed.
- Credentials redacted from configuration debug output.
- Authentication and authorization arrive before any learner endpoint is
  public. Every query is scoped to the authenticated learner or an explicit
  staff role.
- The approved auth direction uses Argon2id passwords, opaque hashed session
  tokens, expiring/revocable sessions, rate limiting, enumeration protection,
  single-use reset tokens, CSRF protection for cookie-backed browser requests
  and audit events. See [`docs/identity/AUTHENTICATION.md`](docs/identity/AUTHENTICATION.md).
- Input validation at the transport boundary and again in domain constructors.
- Student data minimisation: collect what an educational decision needs, not
  everything a device can report.
- AI prompts include only permitted context; providers receive no unnecessary
  identity data.
- Audit events for assessment decisions, interventions, escalations and
  administrative access.
- Retention and deletion policy is an open decision (see `DECISIONS.md`).

---

## 11. Observability

Current: `tracing` with environment filtering, pretty local logs, JSON in
production, request IDs and HTTP tracing. Health endpoints distinguish liveness
from readiness. Database errors are logged with detail, returned without it.

Planned: structured spans for learning workflows, AI calls, contract validation,
routing, escalation, sync batches and assessment decisions; metrics for latency,
error rate, token usage, cost and queue depth; audit records for consequential
decisions. Do not log full student responses or prompt content by default.

---

## 12. Testing strategy

| Level | Current Stage 1 baseline | Planned |
| --- | --- | --- |
| Rust unit | 109 tests passed, including domain invariants, configuration, migration discovery, router/error/request-ID behaviour, curriculum handlers and mock-only AI harness tests | Application workflows and AI contracts |
| Rust integration | 9 educational edge-case tests and 8 static contract/migration/OpenAPI tests passed; the gated PostgreSQL test returned early because no native database was reachable | Live repository and workflow integration in CI |
| Contract | OpenAPI 0.3.0 and static migration surface checks passed | JSON Schema validation and consumer/provider checks |
| HTTP smoke | Live/meta 200, ready/curriculum 503, malformed UUID 400, unknown 404, request ID preserved; no database configured | PostgreSQL-backed route and client integration |
| Flutter unit/widget | Schema v3 cache/outbox/onboarding tests authored; never executed in this environment | Session, sync, accessibility and offline conflict tests |
| Prototype | React: typecheck, 40/40 unit tests and production build passed. Static UI: 32/32 tests passed. Playwright UI journey and screenshots were not re-run. | Keep as references; do not extend indefinitely |
| AI evaluation | No evaluation run; 22 mock-only AI test attributes are included in the 109 library tests | Stage 5 mock-only datasets, runs and comparison reports |
| End-to-end | None | Stage 3 vertical slice, Stage 4 device flows |

Compilation and static analysis are necessary but not sufficient. A phase record
must state which checks actually ran and which did not.

---

## 13. Deployment topology

Initial production is intentionally small:

- One Rust API deployment (stateless; can scale horizontally later).
- Managed PostgreSQL with backups and TLS.
- Object storage bucket with signed access.
- Provider APIs reached through adapters.
- Migration binary run once per release before the API rollout.
- Platform TLS termination or direct TLS; health probes use `/health/live` and
  `/health/ready`.
- No Redis, queue, search cluster, service mesh or Kubernetes until a measured
  need appears.

Local development uses `infra/compose.yaml` for PostgreSQL. Docker is not
available in the current environment, so this compose file is authored but not
executed here. Deployment steps and the pre-production checklist are in
[`docs/DEPLOYMENT.md`](docs/DEPLOYMENT.md).

---

## 14. Guided lesson runtime and the future interactive classroom

The approved MVP direction includes a guided, interactive lesson runtime, not
only independent question practice. The Learning Engine specification defines
structured instructional steps, visuals, worked examples, embedded questions,
answer-responsive feedback, baseline assessment and adaptive progression. That
runtime is implemented for synthetic pinned content: sessions, bounded baseline,
deterministic feedback, branching, pause/resume, progress and append-only
adaptation records. Production content and a full mastery-evaluation workflow
remain missing.

A later interactive classroom stage may add real-time transport, richer diagrams,
mathematical manipulation and teacher-like state. To keep that evolution
possible:

- Lesson sessions must reference the same objectives, evidence and interventions
  as independent study.
- Real-time transport must not become the owner of educational state; the lesson
  state machine belongs to the domain.
- Generated diagrams and expressions need versioned artefacts, not opaque chat
  attachments.
- Multimodal interaction must preserve provenance so evidence can be traced to
  what the learner actually did.
- The AI orchestration boundary must support streaming and multi-turn context
  without weakening contract validation.
- Content used in a lesson must be a pinned, published version; real-time
  interaction must not mutate it.

No real-time infrastructure is introduced in the current stage.

---

## 15. Implemented versus planned

| Capability | Current baseline |
| --- | --- |
| Monorepo | Implemented |
| Flutter app | Local UI foundation plus SQLite schema v3; no backend client; not compiled or tested here |
| Rust API | Implemented in source: config, TLS pool, migrations, health/meta, curriculum reads, errors, logs, graceful shutdown; format/check/Clippy/tests passed locally; no-database HTTP smoke passed, PostgreSQL-backed routes not run |
| PostgreSQL schema | 30 domain tables plus two views; PGlite execution passed, native PostgreSQL not executed here |
| Auth | Approved direction (D-020/ADR 0016); no module, tables, routes or security scheme; learner endpoints deliberately absent |
| Content Engine | Approved direction and specification (D-022/ADR 0017); existing question/version lifecycle only; no packages, lessons, publishing or delivery |
| Learning Engine | Approved direction and specification (D-023/ADR 0018); session lifecycle only; no guided lesson runtime or baseline |
| Learning domain | Types, invariants and schema implemented; no workflows |
| Evidence and mastery | Conservative types and evaluator; no learner API |
| AI adapters / orchestration / harness | Design and implementation spike; modules declared, compile and mock tests pass; no durable store, dataset or provider; deferred to Stage 5 |
| Offline sync | Local cache/outbox schema only; no sync engine |
| CI | Authored; not executed locally |
| Deployment | Documented direction; no manifests beyond local compose |
