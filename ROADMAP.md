# Quira — Roadmap

**Status:** Stage 0 documentation truth reset performed on 2026-11-19. No later
stage has started. This roadmap is the approved MVP-first sequence; current
implementation status is in [`README.md`](README.md), decisions in
[`DECISIONS.md`](DECISIONS.md), and design in
[`ARCHITECTURE.md`](ARCHITECTURE.md).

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
5. **One vertical slice before breadth.** One verified learner journey is worth
   more than several partial subsystems.
6. **AI after the production MVP.** The existing AI harness is a deferred design
   spike, preserved but not integrated.
7. **Every stage has an exit gate with evidence.** No stage is complete because
   files or interfaces exist.

The current implementation is **not an MVP**. The production MVP is a working
learner-facing product, not a backend foundation or a collection of interfaces.
Its exact acceptance criteria are a Stage 2 decision.

---

## 2. Stage overview

| Stage | Name | Status | Exit condition |
| --- | --- | --- | --- |
| 0 | Truth reset | Documentation reconciled; review pending | Status documents agree; implemented, integrated, verified, designed, deferred and blocked work are distinguished; open decisions are explicit; reviewed documents contain no unsupported completion claim |
| 1 | Reproducible engineering baseline | **Not started** | Pinned toolchains; Rust, Flutter, Node and PostgreSQL checks executed with captured logs; migrations applied to a disposable database; Flutter checks pass; CI runs PostgreSQL-backed verification, the static UI checks and dependency/security scanning |
| 2 | Product and architecture decisions | **Not started** | MVP acceptance criteria, authentication/ownership, curriculum source and licensing, AI data handling, CI requirements, Android identity/signing and deployment strategy recorded as decisions |
| 3 | Production MVP vertical slice | **Not started** — blocked by D3, D5 and D6 | One learner can onboard, use real curriculum, start a session, submit an answer, have evidence recorded, and view progress backed by the real database |
| 4 | Flutter product completion | **Not started** | Installable release candidate on a physical Android device, with offline operation, retry/conflict handling, accessibility and release signing verified |
| 5 | AI harness revival | **Deferred** by D4 | Reproducible mock-only experiments run against versioned contracts and datasets; no live learner data used before approval |
| 6 | Production readiness | **Not started** — blocked by D10 and Stage 3–4 | Production readiness review passed; staging deployment, rollback and restore demonstrated |

Only Stage 0 documentation work has been performed. The other statuses must not
be read as progress claims.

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
migration or deployment.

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
   - Resolve the `Cargo.toml` `0.3.0` versus OpenAPI `0.2.0` version drift and
     update the contract test accordingly.

3. **PostgreSQL verification**
   - Start a disposable PostgreSQL instance.
   - Apply both migrations from an empty database and from the Phase 1 schema.
   - Run the gated `postgres_contract` test with `TEST_DATABASE_URL`.
   - Verify constraints, triggers, views and the curriculum repository against
     real rows.
   - Record the four NULL-bypassable checks and the mastery/diagnosis integrity
     findings as behavioral tests that must fail before the fix and pass after
     it. Do not mark them fixed in this stage.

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

**Blocked in the current environment:** no Rust/Cargo, Flutter/Dart, Node/npm,
PostgreSQL/psql, Docker/Podman, JDK or Android SDK is installed. Stage 1 cannot
be executed or claimed here.

---

## 5. Stage 2 — Product and architecture decisions

**Goal:** resolve the decisions required to build the MVP safely. No provider or
platform is selected by Stage 0.

**Expected decisions**

| Decision | Required outcome | Related item |
| --- | --- | --- |
| MVP definition | Written functional acceptance criteria for the learner journey | D2 |
| Authentication and ownership | Architecture, identity model and provider for learner accounts and resource ownership | D3 / O-002 |
| Curriculum source and licensing | Source, provenance, permission and seed/import strategy for at least one exam and subject | D6 / O-010 |
| AI data handling | Permitted context, redaction, provider retention and trace-retention rules before any live AI call | O-006 |
| CI requirements | Required checks, database service and security baseline | D7 / O-008 |
| Android identity and signing | Application ID, signing keys and release process | D9 / O-009 |
| Deployment strategy | Platform, database hosting, secrets, backups and environments | D10 / O-007 |

**Exit condition:** each decision is recorded in `DECISIONS.md` and, where
architectural, an approved ADR. Open items remain visibly open until then. No
implementation may assume an unapproved answer.

**Current state:** all seven outcomes remain unresolved. ADR 0015 is a
**proposal**, not an approved authentication decision, and does not resolve
O-002/D3.

---

## 6. Stage 3 — Production MVP vertical slice

**Goal:** deliver the first working learner-facing product against real content
and a real database.

**Expected capabilities**

1. Curriculum seed or importer with source provenance, version, hash and licence
   note; no fabricated hierarchy and no claim of official alignment.
2. Authentication and learner ownership enforcement per the Stage 2 decision.
3. Learner, session, response and evidence APIs with ownership filters and
   idempotent writes.
4. Database hardening before writes:
   - fix the four NULL-bypassable `CHECK` constraints;
   - bind mastery status, dimensions, criteria and evidence to the correct
     learner and objective;
   - require supporting, independent evidence for diagnosis confirmation;
   - reconcile the response draft rule between domain and database;
   - prevent provenance validation bypass.
5. Conservative deterministic mastery evaluation persisted through an explicit
   workflow. No numerical knowledge tracing and no single global score.
6. Flutter API client, authentication integration and local response capture.
7. Outbox synchronization with explicit retry and conflict handling.
8. PostgreSQL integration and behavioral tests for the full write path.

**Exit condition:** one learner can onboard, access real curriculum content,
start a learning session, submit an answer, have evidence recorded, and view
meaningful progress backed by the real database. A mocked or seeded-only path
does not satisfy this condition.

**Dependencies:** Stage 1 baseline, Stage 2 decisions, database hardening (D5).
**Current state:** not started. No learner write endpoint, authentication table,
curriculum seed or sync engine exists.

---

## 7. Stage 4 — Flutter product completion

**Goal:** complete the learner-facing mobile experience for a release candidate.

**Expected work**

- Full onboarding-to-progress journey against the real API.
- Offline operation and synchronization for the supported study path.
- Retry, conflict, error and empty states that state limitations honestly.
- Accessibility review and fixes.
- Android application identity and release signing.
- Physical-device testing, including a low-end device and unreliable network.

**Exit condition:** an installable release candidate runs the full journey on a
physical Android device, including offline capture and later synchronization,
with signing, identity and known limitations recorded.

**Current state:** not started. The Flutter app is a local UI foundation with no
HTTP, auth or sync client.

---

## 8. Stage 5 — AI harness revival

**Goal:** revive the preserved AI design spike only after the production MVP.

**Expected work**

1. Reconcile the orphaned modules with `ai/mod.rs`; resolve the static compile
   and interface errors.
2. Declare the modules in the build only when they compile and their tests run.
3. Implement the missing `ExperimentStore` and persistence path.
4. Define explicit, versioned contracts and schemas for the intended workloads
   rather than relying on a generic envelope.
5. Add evaluation datasets, prompts, rubrics and mock-only execution.
6. Run reproducible mock experiments and publish comparison reports.
7. Introduce provider adapters only after O-006 (AI data handling) is decided.
8. Keep AI outside the production request path until a learner-visible decision
   has a contract, trace, validation and evaluation basis.

**Exit condition:** the harness compiles, mock-only experiments run
reproducibly, datasets and reports are versioned, and no live learner data is
sent to a provider without an approved data-handling decision.

**Current state:** deferred. `adapter.rs`, `experiment.rs` and
`orchestration.rs` are orphaned; `evals/README.md` is an empty placeholder; there
is no experiment store, dataset or live provider. The code is preserved, not
operational.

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

**Current state:** not started. There is no container image, production
deployment, backup, monitoring stack or platform decision.

---

## 10. Cross-stage gates and risks

| Risk or dependency | Gate |
| --- | --- |
| Toolchains absent | Stage 1 cannot be claimed until Rust, Flutter, Node, PostgreSQL and a container runtime are available and checks have executed |
| PostgreSQL migration unexecuted | No database claim is accepted until migrations and behavioral tests run against disposable PostgreSQL |
| Authentication undecided | No learner endpoint may be exposed before D3, even as a stub |
| Curriculum licensing and seed undecided | No production content import or official-alignment claim before D6 |
| Database integrity gaps | No learner write API before the Stage 3 hardening gate (D5) |
| Android identity/signing unresolved | No release candidate or store build before D9 |
| Deployment platform unselected | No staging or production claim before D10 |
| AI harness deferred | No AI work before Stage 5; no live provider before O-006 |
| Low-end Android performance unmeasured | Measure on target hardware before Stage 4 exit |
| AI overreach | No learner-visible AI conclusion without contract, trace, validation and evaluation evidence |
| Scope drift toward CBT | Every question must have an objective, evidence requirement and assessment purpose |

---

## 11. Current recommendation

Proceed through Stage 0 review, then Stage 1 in a capable environment. Do not
start Stage 3 until Stage 2 has resolved authentication, curriculum licensing and
the MVP acceptance criteria. Do not start Stage 5 before the MVP is working.

The immediate next action after Stage 0 approval is to establish the reproducible
baseline, not to add features. Do not treat the existing AI harness, the domain
schema, the Flutter screens or either prototype as evidence that the MVP exists.
