# Quira

Quira is being built as an AI-powered adaptive learning system for learners
preparing for examinations such as JAMB UTME and WAEC. It is designed around
evidence of understanding, not question counts, streaks or a single mastery
percentage.

## Current status — authoritative

**Status as of 2026-12-03. Baseline commit
`e1bf338d8dfb5e862a9ec206657f7ea303febbf1`, plus the committed Stage 1
engineering changes of 2026-11-27 and the **uncommitted** authentication, Content
Engine, Learning Engine and Flutter integration work described below.** This
section is the single authoritative statement of Quira's current implementation
status. The [roadmap](ROADMAP.md) owns the development sequence,
[decisions](DECISIONS.md) own decision status, and [architecture](ARCHITECTURE.md)
owns the design. If another document disagrees with this section about *current*
status, this section governs; historical phase records remain evidence of what
was reported at the time.

**Position:** Stage 0 is complete. Stage 1 (reproducible engineering baseline) has
native PostgreSQL 18.2 evidence and both Rust and Flutter checks executed
locally; the GitHub Actions workflow and an Android build still have not run.
Stage 2 is **partially resolved**: native authentication (D-020), the governed
Content Engine (D-022) and the Learning Engine (D-023/D-024) now have executable
implementations, but production content and several owner decisions are open.
Curriculum source/licensing (D6/O-010), AI data handling (O-006), Android
identity/signing (D9/O-009), deployment (D10/O-007), password-reset delivery and
the exact MVP acceptance criteria remain open.

The Rust API, PostgreSQL migrations, gated PostgreSQL tests, the two web
prototypes and the database invariants have been executed in the current
environment. The OpenAPI contract now covers authentication, learner delivery,
Learning Engine and staff content routes. Flutter format, analysis and tests are
recorded separately below; an Android build, the CI workflow and any deployment
have **not** been executed. Quira is **not an MVP**, not a deployable learner
product, and not an operating AI system.

The current implementation pass is **not committed** as of this review. It adds
native authentication with guest conversion, the Content Engine staff workflow
and learner delivery endpoint, the guided Learning Engine runtime, AI governance
that fails closed, an expanded OpenAPI contract, Flutter API/auth/learning
integration with an offline outbox, and deployment/backup documentation and
scripts. It does **not** add production curriculum, a live AI provider,
password-reset email delivery, release signing or a production deployment.

The Stage 1 implementation changes that preceded this pass are committed on
2026-11-27. The Stage 0 baseline
`e1bf338 docs: complete Stage 0 truth reset` is unchanged. No push occurred.

### Status vocabulary

| Term | Meaning in this repository |
| --- | --- |
| **Implemented in repository** | Source, schema or document exists in Git. This does not prove it compiles, runs or behaves correctly. |
| **Integrated** | The component is actually wired into the application or runtime path used by another component. |
| **Verified** | A build, test, migration or deployment check was executed and its result recorded, including the engine and environment used. |
| **Designed only** | A decision, architecture or specification exists without executable implementation. |
| **Deferred** | Intentionally postponed by an approved decision. |
| **Blocked** | Work must not start until a named open decision or missing environment capability is resolved. |

### Baseline matrix

| Area | Implemented in repository | Integrated | Verified by execution | Current verdict |
| --- | --- | --- | --- | --- |
| Rust/Axum backend | Yes: process, configuration, telemetry, health/meta, curriculum, authentication, Content Engine, Learning Engine and AI governance | Partial: no production deployment; AI execution fails closed | **Yes, locally:** Rust 1.100.0 format, check, Clippy and the full test suite, including gated native PostgreSQL tests | Implemented and locally verified; production blockers remain |
| HTTP API | 34 OpenAPI paths: health/meta, curriculum, auth, learner delivery, Learning Engine and staff content workflow | Partial: OpenAPI and in-process HTTP tests; the Flutter client is locally verified but no device build exists | **Yes, locally:** route-level tests for auth, ownership, staff roles and learner writes; contract-surface assertions | Implemented; production exposure blocked by deployment and content decisions |
| PostgreSQL schema | Yes: 56 base tables and 2 views after five forward migrations; 271 `CHECK` constraints, 114 foreign keys, 40 unique constraints, 58 non-internal triggers and 157 indexes | Yes, against the disposable native database; no production database | **Yes, locally:** all migrations applied to PostgreSQL 18.2; gated contract, content, auth and learning tests passed; backup/restore rehearsal passed | Authored and natively verified; production migration approval still required |
| Curriculum content | No seed, importer or production dataset | No | No | **Blocked by D6/O-010** (source, provenance, licensing, seed strategy); D-021 requires multi-subject breadth |
| Content Engine | Yes: canonical package contract, validation, lifecycle, forward migration, PostgreSQL/in-memory adapters, operator CLI, staff HTTP workflow and learner delivery query | Yes: staff and learner routes are wired | **Yes, locally:** unit, CLI, migration-contract, content HTTP and native PostgreSQL tests passed | Implemented with synthetic fixtures; production content blocked by D6/O-010 |
| Authentication and ownership | Yes: guest-first auth, registration, sign-in/out, session listing/revocation, guest conversion, password recovery/reset, Argon2id hashes, hashed tokens, rate limiting, audit events and bearer enforcement | Yes: learner and staff routes use the session identity; staff publishing requires `administrator` | **Yes, locally:** unit and native PostgreSQL auth tests passed | Implemented; password-reset delivery and production secret/email providers remain owner-blocked |
| Learning Engine | Yes: session lifecycle, baseline, next-step selection, deterministic feedback, branching, step completion, pause/resume, progress, ownership and append-only records | Yes: content delivery and HTTP learner routes use the service | **Yes, locally:** unit, HTTP and native PostgreSQL learning tests passed | Implemented with synthetic content; single responses are `insufficient_evidence`, never mastery |
| Learner write APIs | Yes: authenticated session creation, baseline, next step, response submission, step completion, pause/resume/complete and progress | Yes: bearer ownership plus idempotency keys | **Yes, locally:** HTTP and native PostgreSQL tests cover ownership, idempotency and append-only guards | Implemented; production use still depends on D6/O-010 and deployment |
| Flutter application | Yes: API client, secure session storage, guest/auth flows, delivery cache, lesson runtime, response outbox and schema-v4 migration | Yes: shell and Learn flow call the API repository | **Yes, locally:** Flutter 3.50.1 / Dart 3.14.0 format, analyze and 97 tests passed (4 screenshot tests skipped); no Android build | Integrated and locally verified; release candidate blocked by Android/device and backend content/deployment decisions |
| Web prototypes | Yes: static HTML/CSS/JS UI reference and earlier React prototype | **No** — neither calls the API | **Yes, locally:** React 40/40 tests plus typecheck/build; static UI 32/32 tests | Design references, not production |
| AI harness | Yes: mock adapter, orchestration, in-memory experiment store and fail-closed governance | **No** — no live provider or learner-data path | **Yes for compilation and synthetic tests:** mock-only; no network call | Implemented governance spike; live AI **blocked by O-006** |
| CI | Six jobs: Rust+PostgreSQL, React, static UI, Flutter, contracts and operations-file validation; dependency audits | Definition updated for the current surface; workflow not executed | **No** — workflow never run on GitHub | Authored; not proven |
| Deployment | Provider-neutral deployment guide, env template, systemd unit, backup and restore scripts; local compose file | Scripts exercised locally | **Yes, locally:** backup and empty-database restore rehearsal against PostgreSQL 18.2 | **Blocked by D10/O-007** for a real environment |

### Backend

- A Rust/Axum backend exists. The API exposes health, readiness, metadata,
  curriculum reads, native authentication, learner content delivery, the guided
  Learning Engine and the staff content workflow. The OpenAPI document describes
  34 paths and 35 operations; every learner and staff route declares bearer
  authentication.
- `cargo fmt --all -- --check`, `cargo check --locked --all-targets` and
  `cargo clippy --locked --all-targets -- -D warnings` passed with Rust 1.100.0.
- The full `cargo test --locked` suite passed against native PostgreSQL 18.2 with
  `QUIRA_REQUIRE_DATABASE_TESTS=1`; exact counts are recorded in the executed
  verification table below. A skip is **not** database verification, so the
  PostgreSQL tests were required rather than allowed to return early.
- Native authentication is implemented: guest creation, registration, sign-in,
  sign-out, session listing and revocation, guest-to-account conversion,
  password recovery/reset, Argon2id password hashes, SHA-256 token hashes,
  rate limiting, generic enumeration-resistant responses and audit events.
- Learner routes derive the learner from the bearer session, never from a request
  field. Staff publishing requires the `administrator` account role; no separate
  publisher role is provisioned.
- Password-reset email delivery is not configured. The recovery request stores a
  hashed token and fails closed on delivery without revealing whether the account
  exists, so recovery is not usable end to end until an owner-approved transport
  is supplied.
- The API process was smoke-tested without a database on 2026-11-24 and
  2026-11-26: `/health/live` 200, `/api/v1/meta` 200 with version `0.3.0`,
  `/health/ready` 503, curriculum 503, malformed UUID 400 and unknown path 404.
  A supplied `x-request-id` was preserved. Database-backed route tests now run in
  the gated PostgreSQL suite.

### Database

- Five forward migrations are authored in `services/api/migrations/`: the
  foundation, domain foundation, Content Engine, authentication and Learning
  Engine runtime. The current schema has **56 base tables and 2 views**, with 271
  `CHECK` constraints, 114 foreign keys, 40 unique constraints, 58 non-internal
  triggers and 157 indexes. Historical baseline metrics are preserved in
  [`docs/ENGINEERING_STATUS.md`](docs/ENGINEERING_STATUS.md).
- The schema now includes accounts, account roles, auth sessions, password-reset
  tokens, auth rate-limit buckets, auth audit operations, content packages and
  releases, learner profiles, lesson sessions, baselines, step state, feedback,
  adaptation decisions and append-only evidence records.
- All five migrations were applied to a disposable native PostgreSQL 18.2 server
  and exercised by the gated `postgres_contract`, `content_postgres`,
  `auth_postgres` and `learning_postgres` tests. A logical backup and
  empty-database restore rehearsal also passed.
- The domain migration was edited in place in `5990538`; see
  [`docs/MIGRATION_INTEGRITY.md`](docs/MIGRATION_INTEGRITY.md) before applying it
  to any shared or previously initialized database. The migration runner
  enforces version ordering and checksums and applies each migration in a
  transaction. Applied migrations are forward-only.
- No production or owner-operated database has been inspected or migrated in
  this pass. The disposable test database is not production evidence.
- Database hardening is **implemented in the migration and exercised natively
  and under PGlite**:
  - all four documented `CHECK` constraints that were bypassable through SQL
    `NULL` semantics are fixed;
  - AI-origin evidence and interpretations require provider and model;
  - submitted responses require an answer, while drafts may be incomplete;
  - composite foreign keys keep responses, evidence, interpretations, question
    versions, sessions, interventions, mastery evaluations and diagnostic
    evidence within one learner/objective;
  - deferred triggers require two independent, supporting, validated
    observations for confirmed mastery and diagnosis;
  - `not_mastered` and `insufficient_evidence` states are constrained to their
    documented meanings.
- The PGlite invariant script executes 19 positive and negative cases, including
  cross-learner session/response/evidence rejection, diagnosis independence and
  mastery status consistency. It also queried both derived views successfully.
  All checks passed.
- The hardening gate is closed against the disposable native PostgreSQL 18.2
  instance: `postgres_contract`, content, auth and learning PostgreSQL tests all
  passed. A production database has not been migrated or inspected, and the
  owner still has to approve the operational migration window and backup.

### Curriculum

- Read-only curriculum retrieval infrastructure exists: a repository port, a
  parameterized PostgreSQL adapter, handlers and OpenAPI definitions.
- No production-ready curriculum seeding or import pipeline exists. A fresh
  database would contain no usable curriculum content even if the migration ran.
- The historical Phase 2 record says the GLM Academy Mathematics export at
  `examples/math_cdg_v2.json` was inspected. That file is **absent from the
  repository and from Git history**, so the claim is not reproducible from this
  checkout. No replacement is invented.
- Curriculum provenance, licensing and official-alignment claims remain open
  (D6). No JAMB or WAEC alignment is claimed.
- D-021 requires meaningful breadth across multiple subjects; a one-subject MVP
  is rejected. The exact subjects/topics and coverage remain open.
- D-022 approves a governed Content Engine with Git-backed authoring, structured
  packages, provenance, lifecycle, immutable publishing, session pinning,
  scope-aware delivery, rollback and content CI/CD. The package contract,
  validation, lifecycle, migration, PostgreSQL adapter, operator CLI, staff HTTP
  workflow, learner delivery endpoint and learning-session version/hash pinning
  are **implemented with synthetic fixtures**. There is no production
  curriculum, automated content CI, authoring UI or approved rollback procedure
  yet. See [`docs/content/CONTENT_ENGINE.md`](docs/content/CONTENT_ENGINE.md).

### Flutter application

- The Flutter application now has an injectable HTTP client, secure bearer-token
  storage, guest bootstrap, sign-in/out, registration, guest conversion,
  password recovery, delivery caching, lesson sessions, baseline, next-step
  retrieval, response submission, step completion, pause/resume, progress and an
  offline response outbox with idempotency handling.
- SQLite schema v4 adds cached delivery manifests, cached lesson state and
  `response_outbox.step_id` while preserving existing local data. The migration
  and repository tests use synthetic data only.
- Flutter 3.50.1 / Dart 3.14.0 was used for this pass. `flutter pub get
  --enforce-lockfile`, formatting, analysis and the test suite passed locally:
  97 tests passed and 4 screenshot tests were skipped by design. The client uses
  the official `material_ui` 1.12 package rather than Flutter's deprecated
  Material import. No Android SDK/JDK build, emulator or physical-device journey
  has been run.
- The Android runner is committed, but the application ID is the placeholder
  `com.quira.quira_mobile` and release builds currently use debug signing.
  Android identity and signing remain open (D9).

### Learning Engine

- D-023 approves a Learning Engine with a guided interactive lesson runtime:
  topic-level baseline (at most three pre-instruction questions), structured
  instructional steps, visuals, worked examples, embedded questions,
  answer-responsive feedback, pause/resume and adaptive progression.
- D-024 makes evidence-based mastery, competence/performance separation,
  Bloom-as-classification, task complexity versus experienced difficulty,
  diagnostic uncertainty, anchoring/de-anchoring, retrieval at approximately
  2/3/4 weeks and assessment traceability binding principles.
- The runtime now implements session creation against a pinned published
  package, bounded baseline capture, deterministic next-step and branching
  decisions, deterministic answer feedback, idempotent response submission,
  step completion, pause/resume/complete and progress summaries. A single
  response is classified as `insufficient_evidence`, never mastery.
- Adaptation, feedback and baseline records are append-only and learner scoped.
  Production content and an approved mastery-evaluation workflow are still
  missing. See [`docs/learning/LEARNING_ENGINE.md`](docs/learning/LEARNING_ENGINE.md).

### Web prototypes

- `apps/ui-prototype/` is the current static HTML/CSS/JS design reference. Its
  suite passed **32/32 tests** on 2026-11-24 using Node 24.18.0. The test glob was
  corrected for Node 24. It is not connected to the API and its data is
  illustrative.
- `apps/web-prototype/` is the earlier React design and behaviour reference. On
  2026-11-24, type checking passed, **40/40 tests** passed and the production
  build completed. It is not deployed as the production client and stores
  progress locally only.
- `npm audit --audit-level=high` reported **0 vulnerabilities** in both
  prototypes.
- Neither prototype is a production application or evidence that the production
  learner journey works.

### AI harness

- The AI harness is **not operational** and remains deferred until after the
  production MVP (D4; Stage 5).
- `services/api/src/ai/mod.rs` declares `adapter`, `experiment`, `governance`,
  `orchestration`, `redact`, `time` and `usage`. The modules compile as part of
  the crate; the in-memory experiment store and mock-only tests are present.
- `services/api/src/ai/governance.rs` adds fail-closed execution policy,
  timeouts, bounded retries, fallback handling, structured-output validation,
  identifier rejection, redaction and execution metadata. Five governance tests
  pass.
- `MockAdapter` is the only adapter. There is no live provider adapter, no
  persistent experiment store, no evaluation dataset, no prompt set and no
  harness run.
- No AI output drives a learner-facing decision. No live provider receives
  learner data. Live execution remains disabled while O-006 is unresolved; only
  explicit synthetic/mock execution is permitted.
- AI is prohibited from approving or publishing content, mutating published
  versions, writing arbitrary learner state or declaring mastery. These are
  domain and human authorities.

### CI and verification

- CI defines six jobs: Rust with a PostgreSQL 17 service and migration
  execution, React prototype, static UI prototype, Flutter, OpenAPI/contract
  checks and operations-file validation. Rust, React and static-UI jobs run
  dependency audits.
- The PostgreSQL job sets `TEST_DATABASE_URL` and
  `QUIRA_REQUIRE_DATABASE_TESTS=1`, so the gated tests fail rather than skipping
  when the database is unavailable.
- The crate declares `rust-version = "1.87"` (raised from 1.85 so the patched
  `ctutils 0.4.4` can be used); the pinned 1.100.0 toolchain satisfies it.
- The workflow pins Rust 1.100.0, Flutter 3.50.1 and Node through `.nvmrc`
  (24.18.0). `rust-toolchain.toml` and `.nvmrc` are repository-level pins.
- The contract job checks OpenAPI JSON validity, version agreement with Cargo
  and unique operation IDs. The operations job checks shell syntax and that the
  migration set is ordered and contains no destructive database statements.
- **CI has not been executed.** No GitHub Actions run, green badge or remote
  result is claimed.

### Executed verification — 2026-11-24 to 2026-11-26 (historical)

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo check --locked --all-targets` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed |
| `cargo test --locked` | 109 unit + 8 contract-surface + 9 educational edge-case = 126 passed; 1 gated PostgreSQL test returned early (not run) |
| Database-skip guard | With `QUIRA_REQUIRE_DATABASE_TESTS=1` and no `TEST_DATABASE_URL`, the PostgreSQL test failed as intended (not a code failure) |
| `make verify` | Passed end to end: Rust checks/tests, React typecheck/40 tests/build, static UI 32 tests, OpenAPI JSON |
| PGlite migration application | Both migrations applied on PostgreSQL 18.7 (PGlite 0.5.17) |
| PGlite schema metrics | 30 tables, 166 checks, 78 foreign keys, 29 uniques, 29 triggers, 100 indexes, 2 views |
| PGlite invariant script | 19/19 cases passed |
| React typecheck / tests / build | Passed / 40/40 / Passed |
| Static UI tests | 32/32 passed |
| `npm audit --audit-level=high` | 0 vulnerabilities in both prototypes |
| `cargo audit` (cargo-audit 0.23.0) | 0 vulnerabilities across 167 dependencies after updating `ctutils` 0.4.2 → 0.4.4 (RUSTSEC-2026-0385) |
| API smoke without database | live 200, meta 200 (`0.3.0`), ready 503, curriculum 503, malformed UUID 400, unknown 404, request ID preserved |
| Native PostgreSQL migration and `postgres_contract` | **Automated run not executed** — PRoot shared-memory failure; owner reports manual PostgreSQL verification on 2026-11-27, exact scope not recorded |
| Flutter format/analyze/test/build | **Not executed** — SDK absent |
| Android build | **Not executed** — Flutter and Android SDK absent |
| CI workflow | **Not executed** |
| Live AI provider call | **Not executed** and not authorized |

The PGlite invariant suite was re-run on 2026-11-25 with three additional
append-only/immutability cases; all 19 cases and both derived-view queries passed.
The historical evidence above is retained; it is superseded for current status by
the 2026-12-03 verification below. The CI workflow definition now has six jobs,
but it has still never run on GitHub Actions.

### Executed verification — 2026-12-03 (current)

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo check --locked --all-targets` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed, no warnings |
| `cargo audit` | 0 vulnerabilities across 171 dependencies |
| `cargo test --locked` with required native PostgreSQL 18.2 | **198 passed, 0 failed, 0 ignored** (160 library + 38 integration) |
| Native PostgreSQL 18.2 schema | 5 migrations; 56 tables, 2 views, 271 checks, 114 foreign keys, 40 uniques, 58 triggers, 157 indexes |
| Backup/restore rehearsal | Passed; checksum verified and all 5 migrations/56 tables/2 views reproduced in an empty database |
| Flutter 3.50.1 / Dart 3.14.0 | `pub get --enforce-lockfile`, 56-file format check and `flutter analyze` passed; **97 tests passed, 4 skipped, 0 failed** |
| React prototype on Node 24.18.0 | Typecheck passed, **40/40** tests passed, production build passed |
| Static UI prototype on Node 24.18.0 | **32/32** tests passed |
| Prototype dependency audits | 0 high-or-greater vulnerabilities in both |
| OpenAPI contract | `0.3.0`; 34 paths, 35 operations, 80 schemas, unique operation IDs |
| CI/operations checks | Shell syntax passed; 5 ordered forward-only migrations validated; six-job YAML parsed |
| Android build, GitHub Actions, deployment, live AI | **Not executed** |

The Flutter client uses official `material_ui` 1.12 because Flutter 3.50
deprecates the SDK Material import. Detailed command evidence is in
[`docs/ENGINEERING_STATUS.md`](docs/ENGINEERING_STATUS.md) §4.8.

The first Rust advisory scan (2026-11-26) found `RUSTSEC-2026-0385` in
`ctutils 0.4.2`, a transitive dependency through `digest`/`sha2`/`postgres-protocol`.
`ctutils` was updated to 0.4.4, the declared MSRV was raised to Rust 1.87 and the
leap-year code was adjusted to satisfy Clippy at that MSRV. Format, check, Clippy
and all 126 non-database tests were then re-run and passed; a follow-up audit of
the same lockfile reported 0 vulnerabilities. The 2026-11-29 Content Engine pass
raised the non-database count to 165.

**Owner-attested PostgreSQL check:** the repository owner reported manually
verifying the PostgreSQL database on 2026-11-27. The commands, schema checks and
outputs were not captured in this repository. That historical attestation is now
superseded by automated native PostgreSQL 18.2 runs on 2026-12-02/03.

Known resolved inconsistencies:

- OpenAPI version is now `0.3.0`, matching `services/api/Cargo.toml`; a contract
  test asserts equality with `CARGO_PKG_VERSION`.
- Flutter/Dart constraints require Dart `>=3.13.0` and Flutter `>=3.47.0`
  (the `material_ui` dependency's floor); the lockfile and CI pin were updated
  to Flutter 3.50.1, which ships Dart 3.14.
- Historical 83/93/94 test-count discrepancies are superseded by the executed
  counts above and in the current verification section.

### Decision status

| ID | Decision | Status |
| --- | --- | --- |
| D3 / O-002 | Authentication architecture and provider | **Resolved by D-020 and implemented:** native Rust, guest-first, email/password, Quira-owned IDs, opaque bearer sessions. Password-reset delivery and production providers remain open |
| D2 / D-021 | MVP definition | **Refined:** multi-subject breadth required; one-subject MVP rejected. Exact subjects/topics and acceptance criteria open |
| D-022 | Governed Content Engine | **Implemented with synthetic fixtures:** contract, validation, lifecycle, migration, CLI, staff HTTP workflow, learner delivery and session pinning. Production content and rollback procedure remain open |
| D-023 / D-024 | Learning Engine and learning principles | **Implemented with synthetic content:** guided sessions, baseline, deterministic feedback, branching, progress and append-only records. Production content and mastery workflow remain open |
| D6 / O-010 | Curriculum source, licensing, provenance and seed/import strategy | **Open**; blocks usable content and Stage 3 |
| O-006 | AI data handling, provider retention and trace retention | **Open**; live AI execution fails closed |
| D9 / O-009 | Android application ID and release-signing configuration | **Open**; blocks a releasable Android build |
| D10 / O-007 | Deployment platform | **Open**; blocks staging and Stage 6 |
| Password-reset delivery | Owner-approved email transport and credentials | **Open**; recovery stores hashed tokens but cannot deliver them |
| MVP acceptance criteria | Exact functional criteria for the learner journey | **Open**; required before MVP acceptance |

Stage 0 approved D1 (accept the reconciled status baseline), D2 (MVP-first
direction; refined by D-021), D4 (defer the AI harness), D5 (harden the database
before learner writes), D7 (establish a reproducible CI/PostgreSQL baseline) and
D8 (adopt the Stage 0–6 sequence). D3 is resolved as a direction by D-020.
Approval of direction is not evidence that the related work has been implemented.
ADR 0015 remains **Proposed** and is not adopted; ADRs 0016–0018 record the
approved direction for auth, Content Engine and Learning Engine.

## Repository map

```text
apps/mobile/          Flutter learner client (API/auth/learning integrated)
apps/ui-prototype/    Static HTML design reference (onboarding + app screens)
apps/web-prototype/   Earlier React design and behaviour reference
services/api/         Rust backend monolith
contracts/            Language-neutral HTTP contracts
deploy/               Provider-neutral env and systemd templates
infra/                Local PostgreSQL compose
scripts/              Backup and restore operations scripts
evals/                AI evaluation placeholder (no datasets or runs)
docs/                 ADRs, phase records, domain, AI, content, identity and learning specifications
```

## Quick start

Commands below are the supported local workflow. Environment notes state what
was actually executed in this checkout.

### Rust API (no database required)

```bash
cd services/api
cargo run
# GET http://127.0.0.1:8080/health/live
# GET http://127.0.0.1:8080/api/v1/meta
# /health/ready returns 503 until PostgreSQL is configured
```

The API process was smoke-tested without a database on 2026-11-24 and re-smoked
on 2026-11-26; see the
verification table above. It was not run against PostgreSQL.

### PostgreSQL and migrations

Requires Docker or Podman, or a native PostgreSQL installation that can
initialize its shared-memory segment. From the repository root:

```bash
make db-up
cd services/api
export DATABASE_URL='postgres://quira:quira@127.0.0.1:5432/quira?sslmode=prefer'
cargo run --bin migrate
cargo run
```

This pass used a disposable native PostgreSQL 18.2 cluster on an unprivileged
Termux uid; the full migration set and gated tests passed. PGlite execution is
retained as historical evidence only. See `docs/ENGINEERING_STATUS.md` for the
environment details.

Backup and restore use PostgreSQL client tools matching the server version:

```bash
DATABASE_URL='postgres://.../quira' scripts/backup-postgres.sh --output-dir ./backups
createdb quira_restore_check
DATABASE_URL='postgres://.../quira_restore_check' \
  scripts/restore-postgres.sh --backup backups/quira-...dump
```

### Static UI prototype (current design reference)

Open `apps/ui-prototype/onboarding.html` in a browser, or serve the folder:

```bash
cd apps/ui-prototype
python3 -m http.server 8080   # http://localhost:8080/onboarding.html
npm test
```

This is a design prototype, not the production client. Its illustrative data is
not connected to the API.

### Earlier React prototype

```bash
cd apps/web-prototype
npm ci
npm run dev        # http://localhost:5173
```

### Flutter

The manifest requires Dart `>=3.13.0` and Flutter `>=3.47.0`; CI pins Flutter
3.50.1 (Dart 3.14). On that version the lockfile resolves, formatting and
analysis are clean, and 97 tests pass with 4 screenshot tests skipped by design.
The client uses official `material_ui` 1.12 rather than Flutter's deprecated
Material import. An Android SDK/JDK was not available, so an APK build and device
journey remain unverified.

```bash
cd apps/mobile
flutter pub get --enforce-lockfile
dart format --output=none --set-exit-if-changed lib test
flutter analyze
flutter test
flutter run --dart-define=QUIRA_API_BASE_URL=http://10.0.2.2:8080/api/v1
```

The Android runner is committed under `apps/mobile/android/`. It is not
production-ready: the application ID is provisional and release signing uses
debug keys.

## Documentation

- [Project context](PROJECT_CONTEXT.md)
- [Architecture](ARCHITECTURE.md)
- [Roadmap — Stage 0–6](ROADMAP.md)
- [Decisions](DECISIONS.md)
- [Development guide](DEVELOPMENT.md)
- [Engineering status](docs/ENGINEERING_STATUS.md)
- [Deployment guide](docs/DEPLOYMENT.md)
- [Domain model](docs/domain/DOMAIN_MODEL.md)
- [Entity relationships](docs/domain/ENTITY_RELATIONSHIPS.md)
- [Learner evidence model](docs/domain/LEARNER_EVIDENCE_MODEL.md)
- [Assessment model](docs/domain/ASSESSMENT_MODEL.md)
- [Mastery model](docs/domain/MASTERY_MODEL.md)
- [Domain contracts](docs/domain/DOMAIN_CONTRACTS.md)
- [Content Engine specification](docs/content/CONTENT_ENGINE.md)
- [Authentication specification](docs/identity/AUTHENTICATION.md)
- [Learning Engine specification](docs/learning/LEARNING_ENGINE.md)
- [Migration integrity](docs/MIGRATION_INTEGRITY.md)
- [ADRs](docs/adr/)
- [Phase 0 record](docs/phases/PHASE_0.md)
- [Phase 1 record](docs/phases/PHASE_1.md)
- [Phase 2 record — historical](docs/phases/PHASE_2.md)

## Scope discipline

Native authentication, learner ownership, staff role checks and the database
hardening gate are implemented and verified on native PostgreSQL. Do not expose a
production learner deployment before D10/O-007 resolves hosting, secrets, TLS,
monitoring, backups and incident ownership, and before D6/O-010 supplies licensed
content.

Do not publish production content before D6/O-010 resolves source and licensing.
Package validation, approval, immutable storage, learner delivery and session
pinning now exist with synthetic fixtures; production content and an approved
rollback procedure do not. The guided Learning Engine can run pinned synthetic
content, capture responses, produce deterministic evidence and show an
evidence-based next step; it does not implement the full mastery-evaluation
workflow or measure learning effectiveness.

The MVP must demonstrate meaningful breadth across multiple subjects; a
one-subject MVP is rejected. Content coverage must be stated transparently. Do
not treat the AI design spike as an operational system, and do not turn Quira into
a conventional CBT application, treat AI as a chatbot, or present activity as
mastery. AI cannot publish content, write arbitrary learner state or declare
mastery. The domain foundation exists so the learning engine can be built on
explicit educational contracts.
