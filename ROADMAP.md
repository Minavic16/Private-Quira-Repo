# Quira — Roadmap

**Status:** Stage 0 complete on 2026-11-19 (commit `e1bf338`). Stage 1 is
partially verified as of 2026-12-03: Rust, Flutter and native PostgreSQL checks
passed locally, but GitHub Actions and an Android build were not executed. Stage
2 is partially resolved: native authentication, the governed Content Engine and
the Learning Engine now have synthetic implementations. Curriculum licensing, AI
data handling, Android identity, deployment, password-reset delivery and exact
MVP acceptance criteria remain open. This roadmap is the approved MVP-first
sequence; current implementation status is in [`README.md`](README.md),
engineering evidence in [`docs/ENGINEERING_STATUS.md`](docs/ENGINEERING_STATUS.md),
decisions in [`DECISIONS.md`](DECISIONS.md), and design in
[`ARCHITECTURE.md`](ARCHITECTURE.md). The new specifications are
[`docs/content/CONTENT_ENGINE.md`](docs/content/CONTENT_ENGINE.md),
[`docs/identity/AUTHENTICATION.md`](docs/identity/AUTHENTICATION.md) and
[`docs/learning/LEARNING_ENGINE.md`](docs/learning/LEARNING_ENGINE.md).

This is a sequence of evidence-producing stages, not a feature checklist. A
stage is complete only when its exit condition is met with recorded evidence. A
file existing, a design being written, or a plan being approved is not evidence
that a stage is complete. Dates are deliberately absent until capacity and
external dependencies are known.

---

## 1. Position and sequencing rules

Quira completed the historical Phase 0–2 work: repository and architecture
records, the production foundation, and the domain contracts and core data
model. The last of those is recorded in
[`docs/phases/PHASE_2.md`](docs/phases/PHASE_2.md). Those phase records are
historical evidence and are retained. The former Phase 3–8 plan is superseded
for planning purposes by the Stage 0–6 sequence below.

Rules:

1. **Truth before velocity.** A document that overstates completion misdirects
   every later decision.
2. **Reproducibility before new features.** A local success claim without a
   pinned toolchain and a real database is not verification.
3. **Decisions before implementation.** Authentication, curriculum licensing and
   deployment are decisions, not coding tasks to be guessed.
4. **Content before AI.** A learner cannot learn from an empty curriculum; AI
   cannot compensate for missing content.
5. **One verified journey before scaling content.** Prove the learner journey
   end to end before adding many subjects. This does not permit a one-subject
   MVP: the approved MVP must demonstrate meaningful breadth across multiple
   subjects, with coverage stated transparently.
6. **AI after the production MVP.** The existing AI harness is a deferred design
   spike, preserved and compile-tested but not integrated into the production
   request path.
7. **Every stage has an exit gate with evidence.** No stage is complete because
   files or interfaces exist.

The current implementation is **not an MVP**. The production MVP is a working
learner-facing product, not a backend foundation or a collection of interfaces.
Its exact acceptance criteria are a Stage 2 decision.

---

## 2. Stage overview

| Stage | Name | Status | Exit condition |
| --- | --- | --- | --- |
| 0 | Truth reset | **Complete** — documentation reconciled and committed | Status documents agree; implemented, integrated, verified, designed, deferred and blocked work are distinguished; open decisions are explicit; reviewed documents contain no unsupported completion claim |
| 1 | Reproducible engineering baseline | **In progress — partial** — Rust, Flutter, prototypes, native PostgreSQL, backup/restore and CI definition executed/authored; GitHub Actions and Android build remain unexecuted | Pinned toolchains; Rust, Flutter, Node and PostgreSQL checks executed with captured logs; migrations applied to a disposable native database; Flutter checks pass; CI runs PostgreSQL-backed verification, the static UI checks and dependency/security scanning |
| 2 | Product and architecture decisions | **Partially resolved** — auth, Content Engine and Learning Engine implemented with synthetic content; D6/O-010, O-006, D9/O-009, D10/O-007, password-reset delivery and exact MVP criteria remain open | MVP acceptance criteria, curriculum source/licensing, AI data handling, CI requirements, Android identity/signing and deployment strategy recorded as decisions; approved architecture has a specification |
| 3 | Production MVP vertical slice | **In progress — synthetic slice** — one guest/account learner can run the backend and Flutter journey against synthetic pinned content; real multi-subject content and production deployment are blocked by D6/O-010 and D10/O-007 | One learner can onboard (guest or account), use real multi-subject content, run a guided lesson, submit answers, have evidence recorded and view evidence-based progress backed by the real database |
| 4 | Flutter product completion | **In progress — integration and offline outbox authored**; analyze/tests pass locally, but no Android build, device journey, accessibility review or release signing | Installable release candidate on a physical Android device, with offline operation, retry/conflict handling, accessibility and release signing verified |
| 5 | AI harness revival | **Deferred** by D4 — modules compile, governance is fail-closed and mock tests pass, but no datasets or approved provider | Reproducible mock-only experiments run against versioned contracts and datasets; no live learner data used before approval |
| 6 | Production readiness | **Not started** — blocked by D10 and Stage 3–4 | Production readiness review passed; staging deployment, rollback and restore demonstrated |

Only Stage 0 is complete. Stage 1 has produced partial evidence. The other
statuses must not be read as progress claims.

---

## 3. Stage 0 — Truth reset

**Goal:** establish one accurate, internally consistent account of what exists,
what is integrated, what has been verified, what is designed only, what is
deferred, and what is blocked by a decision.

**Work performed**

- Reconciled the status claims in `README.md`, `PROJECT_CONTEXT.md`,
  `ROADMAP.md`, `ARCHITECTURE.md`, `DECISIONS.md`, the ADR index, the historical
  Phase 2 record, the API and client READMEs, and the AI design documents.
- Made `README.md` the single authoritative statement of current status.
- Distinguished repository implementation from integration and from executed
  verification. The Stage 0 audit executed no build, test, migration, service or
  deployment.
- Recorded the database integrity gates, the absent curriculum path and the
  local-only Flutter foundation as current limitations rather than completed
  work.
- Reclassified the AI harness as an existing design/implementation spike that is
  not integrated and is deferred.
- Kept authentication, curriculum licensing, Android identity/signing and
  deployment platform as open decisions.

**Exit condition**

- Status documents agree on the current baseline.
- Implemented, integrated, verified, designed-only, deferred and
  decision-blocked work are explicitly distinguished.
- Open decisions are explicit and not silently resolved.
- Reviewed documents contain no unsupported completion claim.

**Exit evidence:** the documentation diff for this change set and the Stage 0
report written outside the repository. Stage 0 does not certify any build, test,
migration or deployment. The reset was committed as
`e1bf338 docs: complete Stage 0 truth reset`; no push occurred.

---

## 4. Stage 1 — Reproducible engineering baseline

**Goal:** make the existing codebase reproducibly verifiable before adding
learner functionality.

**Expected work**

1. **Toolchains**
   - Pin and install Rust, Flutter/Dart, Node/npm and PostgreSQL.
   - Add repository-level toolchain pins where supported.
   - Align `apps/mobile/pubspec.yaml` constraints, `pubspec.lock` and the CI
     Flutter channel.

2. **Rust verification**
   - Run `cargo fmt --all -- --check`, `cargo check --all-targets`,
     `cargo clippy --all-targets -- -D warnings`, and `cargo test`.
   - Record the actual test counts and any failures. Reconcile the historical
     83/93/94 discrepancy from output, not from documentation.
   - Resolve the OpenAPI/Cargo version drift and update the contract test
     accordingly. This was completed at `0.3.0`.

3. **PostgreSQL verification**
   - Start a disposable PostgreSQL instance.
   - Apply all forward migrations from an empty database and from the Phase 1
     schema.
   - Run the gated `postgres_contract` test with `TEST_DATABASE_URL`.
   - Verify constraints, triggers, views and the curriculum repository against
     real rows.
   - Record the four NULL-bypassable checks and the mastery/diagnosis integrity
     findings as behavioral tests. The approved D5 hardening was applied to the
     unapplied migration and verified under PGlite; native PostgreSQL
     verification remains required before the gate closes.

4. **Flutter verification**
   - Run `flutter pub get`, formatting, `flutter analyze` and `flutter test`.
   - Verify the SQLite schema tests and the onboarding/shell tests.
   - Confirm whether the committed Android runner builds; record the result
     without claiming device readiness.

5. **Prototype verification**
   - Run the React prototype typecheck/tests/build and the static UI prototype
     tests.
   - Record actual results. Do not extend either prototype into production.

6. **CI baseline**
   - Add a PostgreSQL service container and migration execution.
   - Wire `TEST_DATABASE_URL` so the database test cannot pass by skipping.
   - Add the static UI prototype job.
   - Add dependency and security scanning.
   - Run the workflow and capture results.

**Exit condition:** every command above has been executed in a capable
environment with captured logs; the migration applies cleanly; Flutter checks
pass or their failures are recorded; CI runs PostgreSQL-backed verification and
the static UI checks; no check passes only because it skipped.

**Historical environment limit (superseded):** the earlier Stage 1 attempt on
Ubuntu 24.04 PRoot/Android aarch64 could not initialize native PostgreSQL because
`shmget` failed, and Flutter/Dart and the Android SDK were absent. A disposable
PostgreSQL 18.2 cluster was later started on an unprivileged Termux uid, and
Flutter 3.50.1 was fetched for the 2026-12-03 pass. The Android SDK remains absent,
and CI still has not run.

**Work executed on 2026-11-24 to 2026-11-26 (partial):**

- Installed Rust 1.100.0 with rustfmt and Clippy, Python 3.13 with `pypdf`, and
  Node 24.18.0 in an external tool directory.
- Passed `cargo fmt`, `cargo check --locked --all-targets`,
  `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked`
  (126 non-database tests at that time; the database test returned early).
- Applied both migrations and 19 invariant cases under PGlite PostgreSQL 18.7.
- The repository owner reported manually verifying the PostgreSQL database on
  2026-11-27; commands and outputs were not captured in the repository.
- Passed React typecheck, 40/40 tests and production build; passed 32/32 static
  UI tests; both `npm audit` runs found 0 vulnerabilities.
- Passed `cargo audit` with 0 vulnerabilities after updating `ctutils` 0.4.2 →
  0.4.4 for RUSTSEC-2026-0385; raised the declared MSRV to Rust 1.87 and re-ran
  the Rust gate.
- Passed `make verify` end to end, covering the Rust checks/tests, React and
  static UI suites and OpenAPI JSON validation.
- Smoke-tested the API process without a database: live/meta 200, ready and
  curriculum 503, malformed UUID 400, unknown path 404, request ID preserved.
- Added PostgreSQL service/migration/test gating, static UI and dependency-audit
  jobs to CI, plus Rust and Node toolchain pins.
- Aligned Flutter/Dart constraints with the lockfile and CI.
- Resolved OpenAPI/Cargo version drift at `0.3.0` with a contract assertion.
- Reconciled the AI modules with the build; mock tests pass, provider work
  remains deferred.

**Still required for Stage 1 exit:** execute Flutter format/analyze/test and an
Android build with SDKs; execute migrations and the gated contract test against
a disposable native PostgreSQL instance; run the CI workflow and capture results.

---

## 5. Stage 2 — Product and architecture decisions

**Goal:** resolve the decisions required to build the MVP safely. No provider or
platform is selected by Stage 0.

**Expected decisions**

| Decision | Required outcome | Related item |
| --- | --- | --- |
| MVP definition | Written functional acceptance criteria for the learner journey; multi-subject breadth, not a one-subject MVP | D2 / D-021 |
| Authentication and ownership | **Resolved as direction:** native Rust auth, guest-first, email/password, Quira-owned IDs, provider mapping; implementation pending | D3 / O-002 / D-020 |
| Content Engine | **Resolved as direction and synthetically implemented:** packages, provenance, validation, lifecycle, immutable publishing, rollback, delivery queries and CLI exist; production content, staff API, session pinning and native PostgreSQL verification pending | D-022 |
| Learning Engine | **Resolved as direction:** guided lesson runtime, baseline, evidence-based adaptation, AI limits; implementation pending | D-023 / D-024 |
| Curriculum source and licensing | **Open:** source, provenance, permission and seed/import strategy for multiple subjects | D6 / O-010 |
| AI data handling | **Open:** permitted context, redaction, provider retention and trace-retention rules before any live AI call | O-006 |
| CI requirements | **Partially addressed:** required checks, database service and security baseline; workflow not executed | D7 / O-008 |
| Android identity and signing | **Open:** application ID, signing keys and release process | D9 / O-009 |
| Deployment strategy | **Open:** platform, database hosting, secrets, backups and environments | D10 / O-007 |

**Exit condition:** each decision is recorded in `DECISIONS.md` and, where
architectural, an approved ADR; approved architecture has a concrete
specification; open items remain visibly open; no implementation assumes an
unapproved answer; the exact MVP acceptance criteria are written and approved.

**Current state:** Stage 2 is partially resolved. D-020/ADR 0016 resolves the
authentication direction; D-021 refines the MVP as multi-subject; D-022/ADR 0017
approves the Content Engine; D-023/ADR 0018 and D-024 approve the Learning Engine
and its learning principles. Native authentication, the Content Engine staff and
delivery workflow, and the guided Learning Engine runtime now have executable,
natively tested implementations using synthetic fixtures. D6/O-010, O-006,
D9/O-009, D10/O-007, password-reset delivery and the exact MVP acceptance criteria
remain open. ADR 0015 remains **Proposed** and is not adopted. The Content Engine
is not a production publishing service until licensed content and operational
approval exist.

### 5.1 Implementation order after decision alignment

The approved direction does not authorize implementation in arbitrary order. The
recommended sequence is:

1. Reconcile decisions, architecture, specifications and roadmap (this pass).
2. Content Engine package contract and synthetic validation/publishing path
   (implemented; production content remains blocked by D6/O-010).
3. Define the auth/identity contracts and forward migration.
4. Define the Learning Engine contracts: lesson session, baseline, step
   progression, adaptation decisions and evidence linkage.
5. Approve curriculum source, licensing and the multi-subject scope (D6/O-010).
6. Harden the synthetic content pipeline for production and seed the approved
   content.
7. Native auth and guest-to-account conversion (implemented; password-reset
   delivery remains unconfigured).
8. Guided lesson runtime against pinned published content (implemented with
   synthetic fixtures).
9. Adaptive learner state and evidence-based next actions (deterministic runtime
   implemented; full mastery workflow not implemented).
10. Expand content breadth across the approved subjects (blocked by D6/O-010).
11. Run the deferred platform checks: Flutter/Android and CI (Flutter checks now
   pass; GitHub Actions and Android build remain open).

Stage 1 verification gates can run in parallel. Authentication and the native
database gate are now implemented, but production exposure still requires D10
hosting and secret management. No production content may be published until
D6/O-010 and an approved rollback procedure exist. No MVP claim may be made until
the owner-approved acceptance criteria are met with recorded evidence.

---

## 6. Stage 3 — Production MVP vertical slice

**Goal:** deliver the first working learner-facing product against real content
and a real database.

**Expected capabilities**

1. Content Engine package contract, validation, approval, immutable publishing,
   delivery manifests and session version pinning.
2. Curriculum seed or importer with source provenance, version, hash and licence
   note for the approved multi-subject scope; no fabricated hierarchy and no
   claim of official alignment.
3. Native authentication and learner ownership enforcement: guest access,
   email/password registration/sign-in/recovery, guest-to-account conversion,
   expiring/revocable sessions, rate limiting, enumeration protection, CSRF
   controls and audit events.
4. Learning Engine guided lesson runtime: topic-level baseline, structured
   instructional steps, embedded questions, answer-responsive feedback,
   pause/resume, evidence creation and explainable progression.
5. Learner, session, response and evidence APIs with ownership filters and
   idempotent writes.
6. Database hardening before writes (implemented and verified natively;
   production migration approval pending):
   - fix the four NULL-bypassable `CHECK` constraints;
   - bind mastery status, dimensions, criteria and evidence to the correct
     learner and objective;
   - require supporting, independent evidence for diagnosis confirmation;
   - reconcile the response draft rule between domain and database;
   - prevent provenance validation bypass.
7. Conservative deterministic mastery evaluation persisted through an explicit
   workflow. No numerical knowledge tracing and no single global score.
8. Flutter API client, authentication integration, lesson runtime client and
   local response capture.
9. Outbox synchronization with explicit retry and conflict handling.
10. PostgreSQL integration and behavioral tests for the full write path.

**Exit condition:** one learner can start as a guest or register, access real
content across multiple subjects, run a guided lesson, submit answers, receive
answer-responsive feedback, have evidence recorded, and view evidence-based
progress backed by the real database. Content versions must be pinned, coverage
must be stated transparently, and a mocked or seeded-only path does not satisfy
the condition. The exact acceptance criteria must be approved by the owner.

**Dependencies:** Stage 1 baseline, D6/O-010, implemented authentication,
implemented Content Engine publishing (the synthetic internal path exists but
production content is blocked by D6 and native PostgreSQL verification),
implemented Learning Engine runtime, database hardening (D5) and the exact MVP
acceptance criteria.

**Current state:** in progress as a synthetic vertical slice. Guest/account
authentication, learner ownership, staff content publishing, learner delivery,
guided lesson sessions, baseline, response submission, deterministic feedback,
step completion, pause/resume and progress are implemented and natively tested.
The Flutter client is integrated with the API and an offline response outbox, but
no Android build or device journey has been verified. No licensed multi-subject
curriculum exists, so the Stage 3 exit condition is not met.

---

## 7. Stage 4 — Flutter product completion

**Goal:** complete the learner-facing mobile experience for a release candidate.

**Expected work**

- Full onboarding-to-progress journey against the real API, including guest and
  registered learners.
- Guided lesson runtime against pinned published content, including baseline,
  embedded questions, answer-responsive feedback and pause/resume.
- Offline operation and synchronization for the supported study path.
- Retry, conflict, error and empty states that state limitations honestly.
- Accessibility review and fixes.
- Android application identity and release signing.
- Physical-device testing, including a low-end device and unreliable network.

**Exit condition:** an installable release candidate runs the full journey on a
physical Android device, including offline capture and later synchronization,
with signing, identity and known limitations recorded.

**Current state:** in progress. The Flutter app has an API client, secure session
storage, guest/auth flows, delivery caching, lesson runtime, offline response
outbox and schema-v4 migration. Analyzer and tests pass locally, but no Android
build, physical-device journey, accessibility review or release signing has been
completed.

---

## 8. Stage 5 — AI harness revival

**Goal:** revive the preserved AI design spike only after the production MVP.

**Expected work**

1. **Completed:** reconcile the previously orphaned modules with `ai/mod.rs` and
   resolve the static compile and interface errors.
2. **Completed:** declare the modules in the build only when they compile and
   their tests run.
3. Implement the missing `ExperimentStore` and persistence path. A validated
   in-memory store exists; durable persistence does not.
4. Define explicit, versioned contracts and schemas for the intended workloads
   rather than relying on a generic envelope.
5. Add evaluation datasets, prompts, rubrics and mock-only execution.
6. Run reproducible mock experiments and publish comparison reports.
7. Introduce provider adapters only after O-006 (AI data handling) is decided.
8. Keep AI outside the production request path until a learner-visible decision
   has a contract, trace, validation and evaluation basis.
9. Enforce the approved AI limits: AI may draft, explain, interpret or propose,
   but it may not approve or publish content, mutate a published version, write
   arbitrary learner state, own the lesson state machine or declare mastery.

**Exit condition:** the harness compiles, mock-only experiments run
reproducibly, datasets and reports are versioned, and no live learner data is
sent to a provider without an approved data-handling decision.

**Current state:** deferred. `adapter.rs`, `experiment.rs`, `governance.rs` and
`orchestration.rs` are declared and compile; mock-only and governance tests pass
as part of the Rust suite; an in-memory experiment store exists. `evals/README.md`
remains a placeholder; there is no durable experiment store, dataset, prompt set,
evaluation report or live provider. Live execution fails closed while O-006 is
open. The code is preserved and testable, not operational.

---

## 9. Stage 6 — Production readiness

**Goal:** operate the MVP responsibly in a real environment.

**Expected work**

- Select and configure the deployment platform (D10).
- Enforce TLS, including `sslmode=verify-full` or the provider equivalent for
  database connections.
- Configure backups and demonstrate restore and recovery.
- Add monitoring, alerting, audit review and incident-response runbooks.
- Add rate limits, CORS and request-size controls appropriate to the exposed
  clients.
- Complete a security and privacy review, including dependency scanning.
- Run performance and load tests against realistic content and devices.
- Rehearse migrations, rollback and disaster recovery.

**Exit condition:** a production readiness review is passed; staging and
rollback are demonstrated; no unresolved critical security, privacy or
educational-integrity issue remains.

**Current state:** not started. Provider-neutral deployment templates, backup and
restore scripts and a successful local restore rehearsal exist, but there is no
container image, production deployment, monitoring stack, provider backup/PITR or
platform decision.

---

## 10. Cross-stage gates and risks

| Risk or dependency | Gate |
| --- | --- |
| Toolchains partially available | Flutter checks now pass; an Android SDK/JDK build and device journey have not run. GitHub Actions has not run |
| Native PostgreSQL unavailable | Resolved for the disposable test environment: migrations and gated behavioral tests passed on PostgreSQL 18.2. No production database has been inspected |
| Authentication providers unconfigured | Native auth is implemented and tested, but password-reset delivery, secret management and production TLS enforcement remain open |
| Curriculum licensing and seed undecided | No production content import or official-alignment claim before D6 |
| Content Engine synthetic only | Staff workflow, learner delivery and session pinning exist, but no production content publishing before D6/O-010 and an approved rollback procedure |
| Learning Engine partial | Guided runtime exists with synthetic content; no production curriculum, full mastery workflow or measured learning-effectiveness claim |
| One-subject scope temptation | The MVP must demonstrate multi-subject breadth; exact subjects and coverage remain owner decisions |
| Database hardening verified only on a disposable engine | The native gate is closed for PostgreSQL 18.2; production migration approval, backup and monitoring remain required |
| Applied migration edited in place | Any pre-`5990538` database must be inspected and verified or brought forward non-destructively; no further in-place migration edits. See [`docs/MIGRATION_INTEGRITY.md`](docs/MIGRATION_INTEGRITY.md) |
| Android identity/signing unresolved | No release candidate or store build before D9 |
| Deployment platform unselected | No staging or production claim before D10 |
| AI harness deferred | No AI work before Stage 5; no live provider before O-006 |
| Low-end Android performance unmeasured | Measure on target hardware before Stage 4 exit |
| AI overreach | No learner-visible AI conclusion without contract, trace, validation and evaluation evidence; AI cannot publish content, write arbitrary learner state or declare mastery |
| Scope drift toward CBT | Every question must have an objective, evidence requirement and assessment purpose |

---

## 11. Current recommendation

Close Stage 1 by running an Android SDK/JDK build and the CI workflow, and record
the results. The Flutter analyzer/tests, native PostgreSQL migrations and gated
tests, and backup/restore rehearsal now have local evidence.

Resolve D6/O-010 and supply licensed multi-subject content before claiming the
Stage 3 exit condition. Resolve D10/O-007 to provision staging, TLS, secrets,
monitoring and off-site backups, then run the restoration and rollback rehearsal
against that environment. Configure password-reset delivery and complete Android
identity/signing (D9/O-009) before a release candidate is distributed.

Do not describe the synthetic client journey as an MVP. Do not start Stage 5
before the MVP is working. Do not treat the synthetic Content Engine, the
fail-closed AI harness, the domain schema, the Flutter screens, either prototype
or the specifications as evidence that the MVP exists.
