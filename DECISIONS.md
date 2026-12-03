# Quira — Decisions

**Status:** authoritative register of approved, provisional and unresolved
decisions. Last reviewed 2026-11-27. Current implementation status is in
[`README.md`](README.md); sequence is in [`ROADMAP.md`](ROADMAP.md).

A decision is not approved merely because it appears in code. Each entry states
its status and evidence. Changes require an ADR amendment or a new ADR, not a
silent edit.

Statuses:

- **Approved** — binding for current work.
- **Provisional** — chosen to unblock a phase, pending evidence or review.
- **Open** — not decided; work must not assume an answer.
- **Superseded** — retained for history.

---

## Approved

### D-001 — Polyglot monorepo with one deployable backend

**Decision:** One repository containing `apps/mobile`, `apps/web-prototype`,
`services/api`, `contracts`, `infra`, `evals` and `docs`.

**Rationale:** Contracts, Flutter DTOs, Rust handlers and evaluation datasets
change together. One CI and one review surface reduce drift. A monorepo does not
imply a monolith at runtime; the API remains the single deployable backend
because no extraction is justified.

**Consequences:** Toolchain-specific commands live in each app/service; root
tooling orchestrates them. No shared package until a second consumer exists.

**ADR:** [0001](docs/adr/0001-polyglot-monorepo.md)

### D-002 — Preserve the React prototype as a reference, not production

**Decision:** Keep the tested prototype at `apps/web-prototype`. Do not extend it
as the student application and do not discard its learner-state behaviour.

**Rationale:** It contains tested continuation, evaluation and progress rules,
plus visual decisions worth carrying into Flutter. Its stack is not the approved
production stack.

**Consequences:** Prototype tests remain runnable. Production behaviour must be
reimplemented deliberately in Flutter/Rust, with the prototype as reference.

**ADR:** [0002](docs/adr/0002-preserve-web-prototype.md)

### D-003 — Rust modular monolith using Axum and Tokio

**Decision:** One Rust backend process with explicit internal domain modules;
Axum for HTTP and Tokio for async runtime.

**Rationale:** The initial scale does not justify distributed complexity. Axum is
small, typed and compatible with Tower middleware. Domain boundaries are enforced
by interfaces, not network hops.

**Consequences:** One deployment, one database, one migration stream. Extraction
requires a documented technical reason.

**ADR:** [0003](docs/adr/0003-rust-modular-monolith.md)

### D-004 — PostgreSQL server-side, SQLite on device

**Decision:** PostgreSQL is the server system of record. `sqflite` is the Flutter
local store.

**Rationale:** PostgreSQL provides transactions, constraints and relational
integrity for evidence and assessment. SQLite is the maintained, Android-ready
local option and supports offline sessions.

**Consequences:** Two schemas, two migration paths, explicit sync. Local evidence
is not automatically authoritative.

**ADR:** [0004](docs/adr/0004-postgresql-and-sqlite.md)

### D-005 — `deadpool-postgres` with rustls instead of SQLx

**Decision:** Use `deadpool-postgres`, `tokio-postgres` and
`tokio-postgres-rustls` for database access.

**Rationale:** SQLx's compile-time macro build exhausted the constrained host
filesystem during Phase 1. The chosen stack provides a maintained async pool,
TLS and explicit SQL without a compile-time database requirement. This is an
engineering decision driven by build feasibility and operational simplicity, not
a claim that SQLx is unsuitable in general.

**Consequences:** No compile-time query verification. Stage 1 must add repository
integration tests against a real PostgreSQL instance. SQL must remain explicit
and parameterised.

**ADR:** [0005](docs/adr/0005-database-client-and-migrations.md) (covers D-005 and
D-006)

### D-006 — Explicit, checksummed, forward-only migrations

**Decision:** Ordered `.sql` files applied by a separate `migrate` binary. The
runner takes an advisory lock and records SHA-256 checksums. The API never
auto-migrates.

**Rationale:** Schema changes are operational events. A failed API start must not
leave a partially migrated database. Checksums detect edited history.

**Consequences:** Deployment runs migrations before the API. Applied files are
immutable. The API can fail readiness if the schema is behind, but does not
silently repair it.

### D-007 — REST/JSON under `/api/v1` with RFC 9457 errors

**Decision:** Versioned REST/JSON, `snake_case` members, Problem Details for
errors, request IDs and explicit health endpoints.

**Rationale:** Simple to consume from Flutter, inspectable, and sufficient for
the workflows planned. RFC 9457 gives a standard error shape; a stable `code`
supports client behaviour without parsing prose.

**Consequences:** Breaking changes require a new major path. Contracts are
language-neutral and documented in `contracts/openapi`. A future streaming
channel (a future real-time teaching stage) will sit beside REST, not replace it.

**ADR:** [0006](docs/adr/0006-rest-json-api-conventions.md)

### D-008 — Flutter, Android-first

**Decision:** Flutter/Dart is the production mobile stack, validated on Android
first.

**Rationale:** One codebase for a distinctive interface, strong offline storage
options and the target market's Android dominance. Android-first keeps
performance validation honest for inexpensive devices.

**Consequences:** iOS is not a Phase 1 target. Platform runner generation and
device testing require a Flutter SDK, which the current environment lacks.

**ADR:** [0007](docs/adr/0007-flutter-android-first.md)

### D-009 — AI contracts and a provider-independent harness

**Decision:** Every meaningful AI responsibility is governed by a versioned
contract. Model access goes through provider-independent adapters. A separate
harness evaluates quality, failure modes, cost and latency.

**Rationale:** Structural validity does not establish educational soundness. The
system must be able to compare models and routing configurations and to reject
unsupported conclusions.

**Consequences:** No provider SDK types outside adapters. No learner-visible AI
decision without a contract version and trace. The deferred harness (Stage 5)
must produce evaluation evidence before production use.

**ADR:** [0008](docs/adr/0008-ai-contracts-and-harness.md)

### D-010 — No authentication in Phase 1; no public learner endpoints either

**Decision:** Phase 1 exposes only liveness, readiness and service metadata. No
learner API is public until authentication and authorization exist. Phase 2
reaffirmed this: only read-only curriculum reference data, which contains no
learner data, is public.

**Rationale:** Shipping an unprotected learner endpoint, even a stub, creates a
security and privacy precedent that is hard to unwind.

**Consequences:** The authentication mechanism must be decided before the first
learner endpoint. CORS and rate limiting are not configured because there is no
browser client for the API yet; this must be revisited. Phase 2 therefore added
no learner endpoints.

**Status note (2026-11-27):** D-020 now approves the authentication architecture,
so the decision prerequisite is satisfied as a direction. This decision remains
in force operationally: no learner endpoint is exposed until authentication and
ownership enforcement are implemented and verified. O-002 is resolved as a
decision, not as implementation.

### D-011 — Temporary text wordmark

**Decision:** Use the word “Quira” in the product until a final logo is approved.

**Rationale:** Branding must not block engineering, and inventing a logo as a
permanent asset is out of scope.

**Consequences:** No logo files, icon grid or illustration system are committed.

### D-012 — No ORM

**Decision:** Explicit SQL through `tokio-postgres`; typed mapping may be added
later.

**Rationale:** Evidence and assessment queries will be relational and sometimes
complex. Hiding SQL behind an ORM makes performance and correctness harder to
inspect. The cost is more manual mapping, which is acceptable at this scale.

### D-013 — API JSON uses `snake_case`

**Decision:** Request and response members use `snake_case` across all versions.

**Rationale:** Matches Rust and PostgreSQL, avoids per-field rename attributes,
and keeps generated contracts unambiguous. The Flutter client maps DTOs to Dart
camelCase at its boundary.

### D-014 — UUIDv7 server IDs and separate client idempotency keys

**Decision:** Generate canonical entity IDs server-side as UUIDv7, expose them as
opaque strings, and keep offline client mutation keys separate.

**Rationale:** Time-ordered IDs index well and do not require a central sequence.
Opaque strings prevent clients from depending on ordering. A client-generated
mutation key can be retried without becoming an entity ID or leaking a client
clock into the primary key.

**Consequences:** UUID columns are mapped explicitly in SQL; the API never parses
or sorts IDs on the client's behalf. `client_mutation_id` is unique per learner
for responses. Other offline mutations must define their own idempotency scope.

**ADR:** [0014](docs/adr/0014-uuidv7-and-idempotency.md)

### D-015 — Append-only educational history with explicit supersession

**Decision:** Evidence, response interpretations, question versions, mastery
evaluations, status transitions and audit events are append-only. Corrections are
new records with `supersedes_id`; historical rows remain readable. This is not
global event sourcing.

**Rationale:** A mastery decision or diagnosis must be explainable in terms of
the evidence that existed when it was made. Silent edits destroy that account.
Full event sourcing would add complexity the product does not need.

**Consequences:** Current state stays in ordinary tables. PostgreSQL triggers
reject mutation of append-only tables. A partial unique index allows at most one
successor per record. User-facing deletion is restricted; retention policy is a
separate decision.

**ADR:** [0009](docs/adr/0009-evidence-history-and-immutability.md)

### D-016 — Objective- and dimension-specific mastery, evaluated conservatively

**Decision:** Mastery is evaluated per learner and objective across seven explicit
dimensions. Criteria state required evidence, independent sessions, retention
delay and transfer context. A mastery claim requires at least two validated
observations across two sessions even when a criterion asks for one. Conflict
and insufficient evidence are outcomes, not errors to hide.

**Rationale:** A global percentage would conflate dimensions, contexts and
evidence quality. The conservative rule prevents one answer from becoming a
mastery claim and makes uncertainty visible.

**Consequences:** No universal mastery percentage or global learner score.
Retention and transfer are separate evidence dimensions. A context-specific
competence and struggle produce conflict until a later policy defines
context-scoped mastery. Numerical knowledge tracing is deferred until evaluation
justifies it.

**ADR:** [0010](docs/adr/0010-multidimensional-mastery.md)

### D-017 — Reference the real CDG; do not invent its missing hierarchy

**Decision:** Keep Quira's own curriculum model and record external CDG
references with source provenance and `verified`/`inferred`/`unverified` status.
The Mathematics export described in the Phase 2 record is referenced, not copied
wholesale. No topic hierarchy is fabricated from absent
`CurriculumFramework`/`CurriculumItem` rows. The named file
`examples/math_cdg_v2.json` is absent from the repository and Git history, so the
historical inspection claim is not reproducible.

**Rationale:** The GLM Academy export was reported to be real but incomplete for
Quira's needs. Importing its storage format would couple Quira to an unfinished
external shape; inventing missing rows would create false curriculum claims.

**Consequences:** Each external reference has exactly one local target and a
confidence value when verified. Biology CDG work remains blocked pending explicit
authorization. A future importer must preserve source version and hash.

**ADR:** [0011](docs/adr/0011-cdg-integration-boundary.md)

### D-018 — Phase 2 exposes read-only curriculum only

**Decision:** The only new public endpoints in Phase 2 are read-only curriculum
references: subjects, topics, objectives, competencies and external mappings.
Learner, response, evidence, diagnosis, intervention and mastery endpoints remain
unexposed.

**Rationale:** Curriculum data contains no learner information and supports
contract testing and future client development. Learner data requires an
authentication and authorization decision.

**Consequences:** Repository coverage is intentionally narrow. Learner mutation
contracts exist in the domain but have no HTTP adapter. Health and curriculum
routes fail closed when dependencies are unavailable.

**Status note (2026-11-27):** O-002 is resolved as a direction by D-020. The
read-only surface remains correct until authentication, ownership enforcement
and the native database gate are implemented and verified.

**ADR:** [0012](docs/adr/0012-read-only-curriculum-api.md)

### D-019 — SQLite schema v2 is an offline foundation, not a sync engine

**Decision:** The Flutter local schema adds a disposable curriculum cache, mastery
criteria cache, a durable response outbox with explicit states and retry
metadata, and sync cursors. The server remains authoritative for evidence and
mastery.

**Rationale:** Offline response capture must survive restarts and retries without
pretending the device can decide competence. A narrow cache and outbox is enough
to validate the local shape before building synchronisation.

**Consequences:** Cached curriculum uses local cascades because it is disposable.
The outbox is not automatically reconciled; conflicts must be explicit. Schema
version 4 adds cached delivery manifests, cached lesson state and
`response_outbox.step_id` while preserving existing data. The Flutter repository
drains pending responses with the stored learner ID and idempotency key and
retains rejected/conflicting rows for explicit handling. Full conflict
resolution beyond stop-and-report remains deferred. The Dart schema and tests now
run under Flutter 3.50.1.

**ADR:** [0013](docs/adr/0013-sqlite-offline-foundation.md)

### D-020 — Native Rust authentication with guest-first identity

**Decision:** Quira implements authentication natively in the Rust backend.
Learners may start as guests without registration. Registered accounts use email
and password, with password recovery. Quira owns the canonical learner ID
(UUIDv7); external or provider identities are linked through an explicit
identity-mapping boundary. No managed authentication provider is required.

Passwords are hashed with Argon2id. Session tokens are opaque, high-entropy
values stored only as hashes; sessions expire and are revocable. Authentication
endpoints are rate-limited and resistant to account enumeration. Password reset
uses single-use, hashed, expiring tokens. State-changing browser requests are
CSRF-protected. Authentication and account-security events are audited.

**Rationale:** Guest-first entry removes registration friction and supports the
local-first learning model. Native Rust keeps identity inside the existing
deployable and avoids a provider dependency. Quira-owned learner IDs preserve
learning records if an external identity provider is added later.

**Consequences:** O-002/D3 is resolved as a direction, not as implementation.
No authentication module, table, route or OpenAPI security scheme exists, so no
learner endpoint may be exposed. ADR 0015 remains a non-adopted proposal; its
JWT/HS256 proposal is not the approved token model. The detailed contract is in
[`docs/identity/AUTHENTICATION.md`](docs/identity/AUTHENTICATION.md).

**Approved:** 2026-11-27 by the repository owner's consolidated product and
architecture direction. **ADR:** [0016](docs/adr/0016-native-authentication.md).

### D-021 — Multi-subject MVP breadth

**Decision:** The production MVP must demonstrate meaningful breadth across
multiple subjects, not exhaustive depth in one subject. A one-subject MVP is
rejected. Each included subject must support a coherent lesson-and-practice
journey; a token sample is not breadth. Content coverage must be stated
transparently, including what is and is not available.

The exact subjects, topics, depth and MVP acceptance criteria remain owner
decisions. This record does not approve any subject or curriculum source.

**Rationale:** Quira's product claim is adaptive learning across an examination
syllabus, not a single-topic demonstration. Breadth exposes content-model,
delivery and assessment assumptions that a one-subject prototype can hide.

**Consequences:** Stage 0 approval D2 is refined by this record. D6/O-010 still
governs curriculum source, licensing, provenance and seed strategy. The Content
Engine and Learning Engine must support multi-subject packaging and delivery.
No subject is approved merely because it is named in planning material.

**Approved:** 2026-11-27.

### D-022 — Governed Content Engine with Git-backed authoring

**Decision:** The Content Engine is a first-class Quira subsystem. It owns
structured content packages, mandatory provenance, the lifecycle
`draft → validated → approved → published → deprecated`, immutable published
versions, session version pinning, scope-aware delivery, rollback, dependency
management, content CI/CD and a Git-backed authoring source of truth.

AI may draft, suggest or review content, but it cannot approve or publish it,
mutate a published version, or bypass provenance and validation. The existing
question/version lifecycle is a foundation, not the complete Content Engine.

**Rationale:** A learner cannot learn from an empty or untraceable curriculum.
Content needs the same explicit versioning, review and rollback discipline as
code, and published content must remain stable for sessions already using it.

**Consequences:** Publishing is a controlled operation, not a database edit.
Published versions are immutable; corrections create new versions. Session
records pin the exact content versions they used. D6/O-010 remains open for
curriculum source, licensing and initial seed content. The contract, validation,
lifecycle, migration, PostgreSQL adapter, CLI, staff HTTP workflow, learner
delivery surface and learning-session pinning are implemented with synthetic
fixtures. Production content, an approved rollback procedure, object storage and
automated content CI remain missing. The detailed contract is in
[`docs/content/CONTENT_ENGINE.md`](docs/content/CONTENT_ENGINE.md).

**Approved:** 2026-11-27. **ADR:** [0017](docs/adr/0017-governed-content-engine.md).

### D-023 — Learning Engine and guided interactive lesson runtime

**Decision:** The Learning Engine owns session orchestration, topic-level
baseline assessment, guided lesson-step progression, response capture, evidence
creation, deterministic mastery evaluation and adaptive next-action policy.
The Content Engine supplies pinned published content. AI may provide governed
interpretations, diagnoses, question proposals and intervention proposals, but
it does not own the lesson state machine, write arbitrary learner state or
declare mastery.

The learner experience is Dudely-inspired guided interactive teaching, without
copying Dudely branding or content: structured instructional steps, visuals,
worked examples, embedded questions, answer-responsive feedback and adaptive
progression.

**Rationale:** A lesson is an instructional workflow, not a chat transcript or a
sequence of unrelated questions. Keeping the state machine in the domain makes
the same evidence model usable for independent study, assessment, retention and
future real-time teaching.

**Consequences:** The MVP requires a minimal guided lesson runtime, not only a
question list. Deterministic grading and feedback come first; AI-dependent
interpretation remains queued and clearly marked when unavailable. A synthetic
runtime now implements sessions, bounded baseline, next-step selection,
deterministic feedback, branching, pause/resume, progress and append-only
records under learner ownership. Production content and a full mastery-evaluation
workflow remain open, as do the exact MVP acceptance criteria. The detailed
contract is in [`docs/learning/LEARNING_ENGINE.md`](docs/learning/LEARNING_ENGINE.md).

**Approved:** 2026-11-27. **ADR:** [0018](docs/adr/0018-learning-engine.md).

### D-024 — Learning and assessment principles for the MVP

**Decision:** The following principles are binding for the MVP and for later
stages unless a new decision replaces them:

- Assess a topic-level baseline before instruction; do not require an exhaustive
  diagnostic.
- Use at most three pre-instruction questions. Instruction and feedback follow.
- Evaluate mastery from evidence, not exposure, completion or answer counts.
- Keep competence separate from observed performance on a particular occasion.
- Use Bloom's Revised Taxonomy as a classification of cognitive process, not as
  a difficulty scale or a mastery percentage.
- Keep task complexity separate from the learner's experienced difficulty.
- Preserve diagnostic uncertainty; an incorrect answer is evidence to
  investigate, not automatically a confirmed gap.
- Teach progressively and make feedback respond to the learner's answer.
- Use anchoring deliberately, state where an analogy fails, and de-anchor
  explicitly.
- Treat retention and transfer as separate evidence dimensions. Schedule
  delayed retrieval at approximately two, three and four weeks after
  instruction; exact scheduling is configurable and evidence-based.
- Every assessment item must have an objective, an assessment purpose, an
  intended evidence requirement and traceable conditions.
- Do not present a single global mastery percentage, streak or engagement metric
  as learning.

**Rationale:** These principles prevent the product from drifting into a
conventional CBT question bank or an AI chatbot that asserts learning without
evidence.

**Consequences:** Specifications and implementation must encode these rules or
state a deliberate exception. Numerical knowledge tracing, item calibration and
forgetting-curve modelling remain deferred until evaluation evidence justifies
them. D-016 and the existing evidence/mastery contracts remain in force.

**Approved:** 2026-11-27.

### Stage 0 remediation approvals — 2026-11-18

These approvals establish the remediation baseline. They are not evidence that
the related implementation work exists.

| Approval | Decision | Status |
| --- | --- | --- |
| D1 | Accept the audit reconciliation and use it to correct documentation, subject to repository verification | Approved |
| D2 | Adopt an MVP-first direction: the production MVP is a working learner-facing product, with acceptance criteria recorded, not assumed achieved | Approved; refined 2026-11-27 by D-021 (multi-subject breadth, one-subject MVP rejected) |
| D3 | Authentication architecture and provider | **Resolved 2026-11-27 by D-020** (native Rust, guest-first, email/password, Quira-owned learner IDs) |
| D4 | Preserve the existing AI harness as a design/implementation spike; do not integrate, delete, rewrite or complete it during Stage 0 | Approved |
| D5 | Database hardening is a prerequisite for learner write APIs | Approved |
| D7 | Establish a reproducible CI and PostgreSQL verification baseline in the roadmap | Approved |
| D8 | Adopt the corrected Stage 0–6 sequence with explicit exit conditions | Approved |

The following remain open and must not be treated as resolved: D6 (curriculum
source, licensing and seed/import strategy), D9 (Android application ID and
release signing), D10 (deployment platform), O-006 (AI data handling and
retention), password-reset delivery and the exact MVP acceptance criteria. The
Content Engine and Learning Engine architectures are approved by D-022 and D-023
and have synthetic implementations; neither is production-ready.

---

## Provisional

### P-001 — Model candidates

| Role | Candidate | Status |
| --- | --- | --- |
| Primary | DeepSeek V4.1-Flash | Provisional |
| Escalation | Anthropic Claude Opus 5.5 | Provisional |
| Future | Google Gemini 4 Carbon | Provisional, subject to developer availability |

**Before integration:** verify exact model identifiers, API availability,
licensing, pricing, context limits and capabilities from current official
documentation. Do not invent capabilities or assume an old version still exists.

### P-002 — Harness implemented in Rust first

**Direction:** Build the Stage 5 harness in Rust, reusing adapter interfaces via
a Cargo workspace. Introduce Python only for a specialised ML workload that Rust
cannot reasonably serve.

**Rationale:** One language for contracts and adapters avoids duplicate provider
implementations. The harness is execution and reporting, not model training.

**Revisit when:** dataset tooling or statistical analysis becomes materially
cheaper in Python. Do not create a second backend.

### P-003 — Object storage behind a port

**Direction:** Store media keys and metadata in PostgreSQL; bytes in an
S3-compatible object store behind a domain interface. Sign URLs and keep them
short-lived.

**Provider:** Not selected. Local development may use a filesystem adapter until
object storage is available.

### P-004 — Cargo workspace introduced with the harness

**Direction:** Keep `services/api` standalone in Phase 1. Introduce a workspace
when shared adapter/contract code has a second real consumer (Stage 5).

**Reason:** Avoid empty crates and premature abstraction now.

---

## Open and historical items

Each item states its own status. O-001, O-004 and O-005 were resolved in Phase 2;
O-002 was resolved as a direction by D-020 on 2026-11-27; O-003, O-008 and O-009
are only partially addressed; O-006, O-007 and O-010 remain open.

### O-001 — Server ID strategy

**Resolved in Phase 2 by D-014.** UUIDv7 server IDs, exposed as opaque strings,
with separate client idempotency keys.

### O-002 — Authentication and authorization

**Recommendation (historical):** Short-lived access tokens with refresh rotation;
learner accounts identified by a verified phone number or email, with an explicit
decision on which is primary for the Nigerian market. Evaluate a managed identity
provider before building password storage. Roles: learner, content author,
reviewer, administrator.

**Status:** **Resolved 2026-11-27 by D-020.** The approved direction is native
Rust authentication, guest-first entry, email/password registration and
recovery, Quira-owned learner IDs, and provider identity mapping. No managed
authentication provider is required. Passwords use Argon2id; session tokens are
opaque, hashed, expiring and revocable; reset tokens are single-use; auth
endpoints are rate-limited and enumeration-resistant; browser state-changing
requests are CSRF-protected; auth events are audited. See
[`docs/identity/AUTHENTICATION.md`](docs/identity/AUTHENTICATION.md) and
[ADR 0016](docs/adr/0016-native-authentication.md).

**Implementation status:** Implemented with synthetic tests. Auth tables, service,
memory/PostgreSQL repositories, opaque hashed sessions, recovery/reset, guest
conversion, rate limiting, audit events, bearer middleware, OpenAPI security and
native PostgreSQL tests exist. Password-reset email delivery and production
secret/TLS configuration remain owner-blocked. ADR
[0015](docs/adr/0015-jwt-authentication.md) remains **Proposed** and is not the
approved token model.

**Decide in:** Resolved as a decision. Implementation is part of the Stage 2/3
workstream.

### O-003 — Offline identity and sync conflict policy

**Partially resolved in Phase 2.** D-014/D-019 fix client idempotency keys and the
local outbox shape. The device records responses locally; the server remains
authoritative for evidence. The conflict-resolution algorithm and sync engine
remain open for Stage 3/4.

**Recommendation:** Local-first append-only response records with client
idempotency keys. Server validates and assigns canonical evidence IDs. Conflicts
on mutable preferences are explicit; evidence is never overwritten by last-write
wins.

### O-004 — Evidence and mastery computation

**Representation resolved in Phase 2 by D-015/D-016.** Categorical evidence,
explicit uncertainty and a conservative objective/dimension evaluator are
implemented. Numerical knowledge tracing, decay and per-context mastery policy
remain deferred until after the production MVP and require evaluation evidence.

**Recommendation:** Start with categorical evidence and explicit uncertainty, not
a numerical knowledge-tracing model. Define per-objective evidence requirements
and require multiple, appropriate observations before any mastery claim. Add
numerical models only after evaluation shows they improve decisions.

### O-005 — CDG integration format and provenance

**Resolved in Phase 2 by D-017.** Quira keeps its own curriculum model and
external references carry source provenance and verified/inferred/unverified
status. The referenced `examples/math_cdg_v2.json` file is absent from the
repository and Git history, so the historical inspection claim is not
reproducible; the decision itself remains in force. Biology work remains blocked
pending authorization.

### O-006 — AI provider data handling and retention

**Recommendation:** Send the minimum necessary context, redact direct identifiers
where possible, document provider retention/training terms, and set a Quira
retention period for traces. Require explicit consent before using learner work
for evaluation datasets.

**Status:** **Open.** No live provider call is authorized. The approved
architecture also prohibits AI from publishing content, mutating published
content versions, writing arbitrary learner state or declaring mastery (D-020 to
D-024).

**Decide in:** Before Stage 5 or any live provider call sends real learner data.

### O-007 — Deployment platform

**Recommendation:** A small container platform or managed VM with managed
PostgreSQL, object storage and secret management. Do not introduce Kubernetes.

**Status:** **Open** (D10).

**Decide in:** Before Stage 6, and before the first staging deployment.

### O-008 — CI database integration approach

**Partially addressed.** A gated live-PostgreSQL test and static
migration/OpenAPI contract tests exist. Stage 1 work added a PostgreSQL 17
service container, migration step, `QUIRA_REQUIRE_DATABASE_TESTS=1`, static UI and
dependency-audit jobs. CI has still **not been executed**, so this remains open
until a workflow run passes and its results are recorded. A local `cargo audit`
(0.23.0) reported 0 vulnerabilities after the `ctutils` security update, and
both npm audits were clean; those local runs do not substitute for the workflow.

**Recommendation:** keep the GitHub Actions service container for PostgreSQL and
the dedicated test database. Add integration tests and required PostgreSQL checks
as Stage 1 evidence (D7), not just unit tests.

### O-009 — Flutter platform scaffolding and application ID

**Partially addressed.** The Android runner is committed, but the application ID
is the placeholder `com.quira.quira_mobile` and release builds use debug signing.
No release identity or signing configuration has been approved.

**Recommendation:** `com.quira.app` (or the approved organisation domain), with a
reviewed release-signing process before a release candidate.

**Decide in:** Stage 2 (D9), before the Stage 4 release candidate.

### O-010 — Content licensing and official alignment

**Recommendation:** Keep sample content clearly labelled. Do not claim JAMB or
WAEC alignment until source provenance and permission are documented. Select
content for at least two subjects, in line with D-021, and state coverage
transparently. The Content Engine architecture is approved by D-022, but it does
not approve a source or licence.

**Status:** **Open** (D6). The required source, licence, provenance, subject and
topic scope, seed/import strategy and approval ownership are not decided.

**Decide in:** Stage 2 (D6), before any Stage 3 seed or production content import.

---

## Superseded

### S-001 — Separate production repositories

The archived proposal assumed a separate production system. Phase 0/1 replaced
this with the polyglot monorepo (D-001). Retained in
[`docs/archive/production-architecture-proposal.md`](docs/archive/production-architecture-proposal.md).

### S-002 — SQLx for PostgreSQL

Considered and replaced during Phase 1 by `deadpool-postgres` +
`tokio-postgres` (D-005) because the macro build exceeded the host's disk
capacity. Not a judgement on SQLx for other environments.

### S-003 — React prototype as the production client

Rejected. The prototype remains a tested reference; Flutter is production
(D-002, D-008).

---

## ADR index

| ADR | Title | Status |
| --- | --- | --- |
| [0001](docs/adr/0001-polyglot-monorepo.md) | Polyglot monorepo | Accepted |
| [0002](docs/adr/0002-preserve-web-prototype.md) | Preserve the web prototype | Accepted |
| [0003](docs/adr/0003-rust-modular-monolith.md) | Rust modular monolith | Accepted |
| [0004](docs/adr/0004-postgresql-and-sqlite.md) | PostgreSQL and SQLite | Accepted |
| [0005](docs/adr/0005-database-client-and-migrations.md) | Database client and migrations | Accepted |
| [0006](docs/adr/0006-rest-json-api-conventions.md) | REST/JSON API conventions | Accepted |
| [0007](docs/adr/0007-flutter-android-first.md) | Flutter, Android-first | Accepted |
| [0008](docs/adr/0008-ai-contracts-and-harness.md) | AI contracts and harness | Accepted |
| [0009](docs/adr/0009-evidence-history-and-immutability.md) | Evidence history and immutability | Accepted |
| [0010](docs/adr/0010-multidimensional-mastery.md) | Multidimensional mastery | Accepted |
| [0011](docs/adr/0011-cdg-integration-boundary.md) | CDG integration boundary | Accepted |
| [0012](docs/adr/0012-read-only-curriculum-api.md) | Read-only curriculum API | Accepted |
| [0013](docs/adr/0013-sqlite-offline-foundation.md) | SQLite offline foundation | Accepted |
| [0014](docs/adr/0014-uuidv7-and-idempotency.md) | UUIDv7 and idempotency | Accepted |
| [0015](docs/adr/0015-jwt-authentication.md) | JWT-based authentication (proposal) | Proposed — not adopted; reconciled by D-020/ADR 0016 |
| [0016](docs/adr/0016-native-authentication.md) | Native authentication and guest-first identity | Accepted as direction 2026-11-27; implementation pending |
| [0017](docs/adr/0017-governed-content-engine.md) | Governed Content Engine | Accepted as direction 2026-11-27; synthetic internal implementation 2026-11-29; production content, staff API, session pinning and native PostgreSQL verification pending |
| [0018](docs/adr/0018-learning-engine.md) | Learning Engine and guided lesson runtime | Accepted as direction 2026-11-27; implementation pending |
