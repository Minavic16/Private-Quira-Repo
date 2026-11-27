# Quira

Quira is being built as an AI-powered adaptive learning system for learners
preparing for examinations such as JAMB UTME and WAEC. It is designed around
evidence of understanding, not question counts, streaks or a single mastery
percentage.

## Current status — authoritative

**Status as of 2026-11-27. Baseline commit
`e1bf338d8dfb5e862a9ec206657f7ea303febbf1`, plus the Stage 1 engineering commit
made on 2026-11-27.** This section is the single authoritative statement of
Quira's current implementation status. The [roadmap](ROADMAP.md) owns the
development sequence, [decisions](DECISIONS.md) own decision status, and
[architecture](ARCHITECTURE.md) owns the design. If another document disagrees
with this section about *current* status, this section governs; historical phase
records remain evidence of what was reported at the time.

**Position:** Stage 0 is complete. Stage 1 (reproducible engineering baseline) is
**in progress and only partially verified**. The Rust API, the two web
prototypes, the migration SQL and the database invariants have been executed in
the current environment. Flutter/Android, the CI workflow and any deployment
have **not** been executed. The repository owner reports manually verifying the
PostgreSQL database on 2026-11-27; the exact commands and outputs were not
captured in this repository. Quira is **not an MVP**, not a deployable learner
product, and not an operating AI system.

The implementation changes that produced this status are committed in the
Stage 1 engineering commit dated 2026-11-27. The Stage 0 baseline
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
| Rust/Axum backend | Yes: process, configuration, telemetry, health/meta and curriculum reads | Partial: no production deployment | **Yes, locally:** Rust 1.100.0 format, check, Clippy, 126 non-database tests, clean `cargo audit` | Implemented; builds and unit/static tests pass |
| HTTP API | 8 GET routes: liveness, readiness, metadata and five read-only curriculum endpoints | Partial: routes exist; no client consumes curriculum | **Yes, locally:** smoke-tested live/meta/readiness/curriculum/error responses and request-ID preservation | Read-only surface only; no learner writes |
| PostgreSQL schema | Yes: 30 tables, 166 `CHECK` constraints, 78 foreign keys, 29 non-internal triggers, 100 indexes, 2 views | **No** — not applied to native PostgreSQL in the engineering environment | **Partial:** applied and exercised under PGlite PostgreSQL 18.7 (WASM); owner reports a manual PostgreSQL check on 2026-11-27 | Authored and substitution-tested; automated native PostgreSQL gate open |
| Curriculum content | No seed, importer or production dataset | No | No | **Blocked by D6** (source, provenance, licensing, seed strategy) |
| Authentication and ownership | None: no auth module, routes, dependencies, tables or OpenAPI security schemes | No | No | **Blocked by D3**; no learner endpoint may be exposed |
| Learner write APIs | Domain types and schema only; no HTTP adapter, repository or workflow | No | No | Blocked by D3 and the native-database hardening gate |
| Flutter application | Yes: local UI foundation, onboarding, shell, screens, design tokens, SQLite cache/outbox schema | **No** — no HTTP, auth or sync client | **No** — Flutter/Dart and Android SDK absent | Local-only UI foundation, unverified |
| Web prototypes | Yes: static HTML/CSS/JS UI reference and earlier React prototype | **No** — neither calls the API | **Yes, locally:** React 40/40 tests plus typecheck/build; static UI 32/32 tests | Design references, not production |
| AI harness | Yes: modules declared in the Rust build; mock adapter, orchestration and in-memory experiment store | **No** — no HTTP path, persistent store or provider | **Yes for compilation and mock tests:** included in the 109 unit tests; 22 AI test attributes | Implemented spike; **deferred** by D4 until Stage 5 |
| CI | Rust+PostgreSQL, React, static UI, Flutter and contract jobs; dependency audits | Partial; workflow not executed | **No** — workflow never run | Authored Stage 1 baseline; not proven |
| Deployment | Documentation only; local compose file | No | No | **Blocked by D10** (platform) |

### Backend

- A Rust/Axum backend foundation exists. The API exposes health, readiness,
  metadata and five read-only curriculum GET endpoints. The OpenAPI document
  describes eight paths in total.
- `cargo fmt --all -- --check`, `cargo check --locked --all-targets` and
  `cargo clippy --locked --all-targets -- -D warnings` passed with Rust 1.100.0.
- `cargo test --locked` reported **126 passing non-database tests** plus one
  gated PostgreSQL test that returned early because `TEST_DATABASE_URL` was
  unset. The skip is **not** database verification.
- There are **no completed learner-facing write APIs**. Learner, response,
  evidence, diagnosis, intervention and mastery contracts exist in Rust but have
  no HTTP adapter or persistence workflow.
- Authentication, authorization and learner ownership enforcement are **not
  implemented**. Only public, non-learner curriculum reference data is exposed.
- The API process was started without a database and smoke-tested on 2026-11-24,
  then re-smoked on 2026-11-26:
  `/health/live` 200, `/api/v1/meta` 200 with version `0.3.0`, `/health/ready`
  503, curriculum 503, malformed UUID 400 and unknown path 404. A supplied
  `x-request-id` was preserved.

### Database

- The schema is authored in
  `services/api/migrations/20261030000200_domain_foundation.sql`. Executing both
  migrations under PGlite PostgreSQL 18.7 produced 30 tables, 166 `CHECK`
  constraints, 78 foreign keys, 29 unique constraints, 29 non-internal triggers,
  100 indexes and 2 views.
- The migration has **not** been applied to a native PostgreSQL server in this
  environment. Native `initdb` fails under PRoot with
  `shmget(...) Input/output error`. PGlite is a real PostgreSQL build executed
  through WASM, but it is not the same engine runtime as the gated
  `tokio-postgres` test and does not satisfy that gate.
- Database hardening is **implemented in the migration and exercised under
  PGlite**:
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
- The PGlite invariant script executes 16 positive and negative cases, including
  cross-learner session/response/evidence rejection, diagnosis independence and
  mastery status consistency. It also queried both derived views successfully.
  All checks passed.
- **The database hardening gate is not fully closed** until the same migration
  and gated contract test run against a disposable native PostgreSQL instance.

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

### Flutter application

- A local Flutter UI foundation exists: onboarding rules, application shell,
  Home/Learn/Progress/Profile screens, design tokens, reusable widgets and
  SQLite schema foundations including a curriculum cache and response outbox.
- It is **not integrated** with backend authentication, HTTP APIs or a completed
  synchronization mechanism. There is no API client, auth client, sync worker or
  conflict-resolution engine.
- The manifest and lockfile constraints are now aligned to Dart `>=3.13.0` and
  Flutter `>=3.44.0`, and CI pins Flutter 3.44.0. The code has **not** been
  fetched, formatted, analyzed, tested or built because the SDK is absent and
  was not installed in this pass.
- The Android runner is committed, but the application ID is the placeholder
  `com.quira.quira_mobile` and release builds currently use debug signing.
  Android identity and signing remain open (D9).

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
- `services/api/src/ai/mod.rs` now declares `adapter`, `experiment`,
  `orchestration`, `redact`, `time` and `usage`. The modules compile as part of
  the crate; the in-memory experiment store and mock-only tests are present.
- There are **22 AI test attributes** and these tests are included in the 109
  passing library tests. No test contacts a network provider.
- `MockAdapter` is the only adapter. There is no live provider adapter, no
  persistent experiment store, no evaluation dataset, no prompt set and no
  harness run.
- No AI output drives a learner-facing decision. No live provider receives
  learner data.

### CI and verification

- CI defines five jobs: Rust with a PostgreSQL 17 service and migration
  execution, React prototype, static UI prototype, Flutter and OpenAPI JSON
  validation. Rust, React and static-UI jobs run dependency audits.
- The PostgreSQL job sets `TEST_DATABASE_URL` and
  `QUIRA_REQUIRE_DATABASE_TESTS=1`, so the gated test fails rather than skipping
  when the database is unavailable.
- The crate declares `rust-version = "1.87"` (raised from 1.85 so the patched
  `ctutils 0.4.4` can be used); the pinned 1.100.0 toolchain satisfies it.
- The workflow pins Rust 1.100.0, Flutter 3.44.0 and Node through `.nvmrc`
  (24.18.0). `rust-toolchain.toml` and `.nvmrc` are repository-level pins.
- **CI has not been executed.** No GitHub Actions run, green badge or remote
  result is claimed.

### Executed verification — 2026-11-24 to 2026-11-26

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
The CI workflow definition parses as valid YAML with five jobs, but it has still
never run on GitHub Actions.

The first Rust advisory scan (2026-11-26) found `RUSTSEC-2026-0385` in
`ctutils 0.4.2`, a transitive dependency through `digest`/`sha2`/`postgres-protocol`.
`ctutils` was updated to 0.4.4, the declared MSRV was raised to Rust 1.87 and the
leap-year code was adjusted to satisfy Clippy at that MSRV. Format, check, Clippy
and all 126 non-database tests were then re-run and passed; a follow-up audit of
the same lockfile reported 0 vulnerabilities.

**Owner-attested PostgreSQL check:** the repository owner reported manually
verifying the PostgreSQL database on 2026-11-27. The commands, schema checks and
outputs were not captured in this repository. This is recorded as owner-supplied
evidence; it does not replace the gated `postgres_contract` result, which remains
unrecorded.

Known resolved inconsistencies:

- OpenAPI version is now `0.3.0`, matching `services/api/Cargo.toml`; a contract
  test asserts equality with `CARGO_PKG_VERSION`.
- Flutter/Dart constraints now match the lockfile and CI pin.
- Historical 83/93/94 test-count discrepancies are superseded by the executed
  counts above.

### Open decisions

| ID | Decision | Status |
| --- | --- | --- |
| D3 | Authentication architecture and provider (register item O-002) | **Open**; blocks learner endpoints and Stage 3 |
| D6 | Curriculum source, licensing, provenance and seed/import strategy (O-010) | **Open**; blocks usable content and Stage 3 |
| D9 | Android application ID and release-signing configuration (O-009) | **Open**; blocks a releasable Android build |
| D10 | Deployment platform (O-007) | **Open**; blocks staging and Stage 6 |
| O-006 | AI data handling, provider retention and trace retention | **Open**; blocks any live provider call with learner data |

Stage 0 approved D1 (accept the reconciled status baseline), D2 (MVP-first
direction), D4 (defer the AI harness), D5 (harden the database before learner
writes), D7 (establish a reproducible CI/PostgreSQL baseline) and D8 (adopt the
Stage 0–6 sequence). Approval of direction is not evidence that the related work
has been implemented. ADR 0015 remains **Proposed**, not approved.

## Repository map

```text
apps/mobile/          Flutter local UI foundation (not backend-integrated)
apps/ui-prototype/    Static HTML design reference (onboarding + app screens)
apps/web-prototype/   Earlier React design and behaviour reference
services/api/         Rust backend monolith
contracts/            Language-neutral HTTP contracts
infra/                Local PostgreSQL compose
evals/                AI evaluation placeholder (no datasets or runs)
docs/                 ADRs, phase records, domain and AI design documents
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

Native PostgreSQL could not initialize under the current PRoot environment.
PGlite execution of the same SQL is recorded above but does not replace this
gate. See `docs/ENGINEERING_STATUS.md` for the exact limitation.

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

The manifest and lockfile now both require Flutter 3.44+ / Dart 3.13+. Flutter
and the Android SDK are not installed in this environment, so these commands are
authored but unexecuted.

```bash
cd apps/mobile
flutter pub get --enforce-lockfile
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
- [ADRs](docs/adr/)
- [Phase 0 record](docs/phases/PHASE_0.md)
- [Phase 1 record](docs/phases/PHASE_1.md)
- [Phase 2 record — historical](docs/phases/PHASE_2.md)

## Scope discipline

Do not expose learner data before D3 (authentication and ownership) and the
database hardening gate are resolved and verified on native PostgreSQL. Do not
treat the AI design spike as an operational system, and do not turn Quira into a
conventional CBT application, treat AI as a chatbot, or present activity as
mastery. The domain foundation exists so the learning engine can be built on
explicit educational contracts.
