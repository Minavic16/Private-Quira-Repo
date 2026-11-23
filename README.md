# Quira

Quira is being built as an AI-powered adaptive learning system for learners
preparing for examinations such as JAMB UTME and WAEC. It is designed around
evidence of understanding, not question counts, streaks or a single mastery
percentage.

## Current status — authoritative

**Status as of 2026-11-19, repository commit
`59f389fdcde5437f1cdf88eb33d821ceff0a628d`.** This section is the single
authoritative statement of Quira's current implementation status. The
[roadmap](ROADMAP.md) owns the development sequence, [decisions](DECISIONS.md)
own decision status, and [architecture](ARCHITECTURE.md) owns the design. If
another document disagrees with this section about *current* status, this
section governs; historical phase records remain evidence of what was reported
at the time.

**Position:** Stage 0 (documentation truth reset) of the approved Stage 0–6
sequence. The last implementation work recorded under the historical phase
numbering was Phase 2 (domain contracts and core data model). Quira is **not an
MVP**, not a deployable learner product, and not an operating AI system.

### Status vocabulary

| Term | Meaning in this repository |
| --- | --- |
| **Implemented in repository** | Source, schema or document exists in Git. This does not prove it compiles, runs or behaves correctly. |
| **Integrated** | The component is actually wired into the application or runtime path used by another component. |
| **Verified** | A build, test, migration or deployment check was executed and its result recorded. Stage 0 executed **none** of these. |
| **Designed only** | A decision, architecture or specification exists without executable implementation. |
| **Deferred** | Intentionally postponed by an approved decision. |
| **Blocked by decision** | Work must not start until a named open decision is resolved. |

### Baseline matrix

| Area | Implemented in repository | Integrated | Verified by execution | Current verdict |
| --- | --- | --- | --- | --- |
| Rust/Axum backend | Yes: process, configuration, telemetry, health/meta and curriculum reads | Partial: no production deployment | **No** — Stage 0 had no Rust toolchain | Implemented, unverified here |
| HTTP API | 8 GET routes: liveness, readiness, metadata and five read-only curriculum endpoints | Partial: routes and tests exist; no client consumes curriculum | **No** — no build or service run in Stage 0 | Read-only surface only; no learner writes |
| PostgreSQL schema | Yes: 29 tables, 166 `CHECK` constraints, 24 triggers, 41 indexes (33 regular + 8 unique), 2 views | **No** — migrations have never been executed in this environment | **No** — no PostgreSQL/psql/Docker | Authored SQL; database behaviour unverified |
| Curriculum content | No seed, importer or production dataset | No | No | **Blocked by D6** (source, provenance, licensing, seed strategy) |
| Authentication and ownership | None: no auth module, routes, dependencies, tables or OpenAPI security schemes | No | No | **Blocked by D3**; no learner endpoint may be exposed |
| Learner write APIs | Domain types and scaffold only; no HTTP adapter, repository or workflow | No | No | Blocked by D3 and database hardening (D5) |
| Flutter application | Yes: local UI foundation, onboarding, shell, screens, design tokens, SQLite cache/outbox schema | **No** — no HTTP, auth or sync client | **No** — Flutter/Dart SDK absent | Local-only UI foundation, unverified |
| Web prototypes | Yes: static HTML/CSS/JS UI reference and earlier React prototype | **No** — neither calls the API | Historical checks only; not re-run in Stage 0 | Design references, not production |
| AI harness | Yes: design/implementation spike; four AI modules declared, three harness modules orphaned | **No** — harness modules are not in the Rust module tree | **No** — not compiled or tested | **Deferred** by D4 until Stage 5 |
| CI | Yes: Rust, React, Flutter and OpenAPI JSON jobs | Partial; no PostgreSQL or static-UI job | **No** — workflow not executed in Stage 0 | Baseline work belongs to Stage 1 |
| Deployment | Documentation only; local compose file | No | No | **Blocked by D10** (platform) |

### Backend

- A Rust/Axum backend foundation exists. The API exposes health, readiness,
  metadata and five read-only curriculum GET endpoints. The OpenAPI document
  describes eight paths in total.
- There are **no completed learner-facing write APIs**. Learner, response,
  evidence, diagnosis, intervention and mastery contracts exist in Rust but have
  no HTTP adapter or persistence workflow.
- Authentication, authorization and learner ownership enforcement are **not
  implemented**. Only public, non-learner curriculum reference data is exposed.
- Source code existing is not proof that it compiles. Stage 0 did not run
  `cargo fmt`, `cargo check`, Clippy, tests, or the API process.

### Database

- A substantial PostgreSQL schema is authored in
  `services/api/migrations/20261030000200_domain_foundation.sql`: 29 tables,
  166 `CHECK` constraints, 24 triggers, 41 indexes and 2 views, with append-only
  history and supersession rules.
- The migration has **never been executed** against PostgreSQL in this
  environment. Constraint, trigger, view and repository behaviour are unverified.
- The original audit identified three `CHECK` constraints that are bypassable
  through SQL `NULL` semantics. The Stage 0 review independently identified a
  fourth, `evidence_records.transfer_context`. The complete set is:
  - `assessment_sessions.transfer_context`
  - `responses.void_reason`
  - `evidence_records.transfer_context`
  - `interventions.outcome_notes`
- Further integrity concerns exist around mastery evaluations (`status` is not
  tied to dimension results; criteria are not bound to the evaluation's
  objective; evidence can be linked across learners/objectives), diagnosis
  confirmation (any two conclusive records, regardless of support or session
  independence), response draft state (domain permits an empty draft; database
  requires content on non-voided rows) and provenance construction
  (deserialization can bypass validation).
- These constraints are **not fixed**. Database hardening is an explicit
  prerequisite for learner write APIs (decision D5; Stage 3 gate).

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
- The learner journey is therefore not a completed end-to-end product.
- Version and platform concerns are unresolved: `pubspec.yaml` declares Dart
  `>=3.6.0` and Flutter `>=3.27.0`, while `pubspec.lock` requires Dart
  `>=3.13.0` and Flutter `>=3.44.0`. The historical claim that the app was
  verified with Flutter 3.47.9 / Dart 3.13.7 was not reproduced in Stage 0.
- The Android runner is committed, but the application ID is the placeholder
  `com.quira.quira_mobile` and release builds currently use debug signing.
  Android identity and signing remain open (D9).

### Web prototypes

- `apps/ui-prototype/` is the current static HTML/CSS/JS design reference. It
  reports 32 checks executed on 2026-11-02; this was not re-run in Stage 0
  because Node is absent. It is not connected to the API and its data is
  illustrative.
- `apps/web-prototype/` is the earlier React design and behaviour reference. Its
  historical verification reported typecheck, 40 tests, a production build and
  52 Playwright steps with 30 screenshots. It was not re-run in Stage 0. It is
  not deployed as the production client and stores progress locally only.
- Neither prototype is a production application or evidence that the production
  learner journey works.

### AI harness

- The AI harness exists as an existing design and implementation spike. It is
  **not operational** and is intentionally deferred until after the production
  MVP (D4; Stage 5).
- `services/api/src/ai/mod.rs` declares only `error`, `redact`, `time` and
  `usage`. `adapter.rs`, `experiment.rs` and `orchestration.rs` are orphaned from
  the module tree and are not compiled into the crate. Static inspection found
  multiple likely compilation and interface errors in those modules.
- `MockAdapter` is the only adapter; there is no live provider adapter, no
  experiment-store implementation, no evaluation dataset and no harness run.
- The harness code is preserved. It must not be deleted, rewritten or integrated
  merely to make documentation claims true. No AI output drives a learner-facing
  decision.

### CI and verification

- CI defines four jobs: Rust, React prototype, Flutter and OpenAPI JSON
  validation. It has **no PostgreSQL service**, no migration execution, no
  static UI prototype job and no dependency or security scanning.
- The gated PostgreSQL test skips when `TEST_DATABASE_URL` is unset; a skip is not
  verification.
- Stage 0 itself executed **no builds, tests, migrations, services or
  deployments**. Every historical result below is a report from the phase that
  recorded it, not a Stage 0 result.

### Historical verification claims

These are preserved from the Phase 2 record and API README. They are not
independently verified in the current checkout.

| Check | Historical result |
| --- | --- |
| Rust formatting, check, Clippy | Reported passed on 2026-10-30 |
| Rust tests | Reported: 83 library, 6 contract and 9 educational edge-case tests passed |
| Live PostgreSQL test | **Skipped** — no `TEST_DATABASE_URL`/PostgreSQL |
| PostgreSQL migration execution | **Not run** — PostgreSQL/Docker absent |
| API smoke without PostgreSQL | Reported passed: live/meta 200, ready and curriculum 503, malformed UUID 400, request IDs preserved |
| OpenAPI JSON | Parsed; version `0.2.0`; 8 paths |
| Static SQLite schema | SQL executed with Python `sqlite3`; Dart/Flutter not executed |
| React prototype checks | Reported from Phase 1; not re-run in Phase 2 or Stage 0 |
| Flutter analyze/tests | **Not run** — SDK absent |
| CI workflow | Authored; not executed here |

Known status inconsistencies that are **not resolved by Stage 0**:

- `services/api/Cargo.toml` is version `0.3.0`; OpenAPI and older documentation
  use `0.2.0`. Runtime metadata uses the Cargo version, so it reports `0.3.0`.
- Test counts have been stated as 83 and 93 in different documents; static
  inspection counts 94 test attributes in declared Rust modules. No count is
  currently verified by execution.

### Open decisions

| ID | Decision | Status |
| --- | --- | --- |
| D3 | Authentication architecture and provider (register item O-002) | **Open**; blocks learner endpoints and Stage 3 |
| D6 | Curriculum source, licensing, provenance and seed/import strategy (O-010) | **Open**; blocks usable content and Stage 3 |
| D9 | Android application ID and release-signing configuration (O-009) | **Open**; blocks a releasable Android build |
| D10 | Deployment platform (O-007) | **Open**; blocks staging and Stage 6 |

Stage 0 approved D1 (accept the reconciled status baseline), D2 (MVP-first
direction), D4 (defer the AI harness), D5 (harden the database before learner
writes), D7 (establish a reproducible CI/PostgreSQL baseline) and D8 (adopt the
Stage 0–6 sequence). Approval of direction is not evidence that the related work
has been implemented.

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

These commands describe the intended development setup. They were not executed
during Stage 0; the current environment lacks Rust, Flutter, Node, PostgreSQL and
Docker/Podman.

### Rust API (no database required)

```bash
cd services/api
cargo run
# GET http://127.0.0.1:8080/health/live
# GET http://127.0.0.1:8080/api/v1/meta
# /health/ready returns 503 until PostgreSQL is configured
```

### PostgreSQL and migrations

Requires Docker or Podman. From the repository root:

```bash
make db-up
cd services/api
export DATABASE_URL='postgres://quira:quira@127.0.0.1:5432/quira?sslmode=prefer'
cargo run --bin migrate
cargo run
```

The migration is authored but has not been executed in this environment. See
the database status above.

### Static UI prototype (current design reference)

Open `apps/ui-prototype/onboarding.html` in a browser, or serve the folder:

```bash
cd apps/ui-prototype
python3 -m http.server 8080   # http://localhost:8080/onboarding.html
node --test tests/            # onboarding rules and structure checks
```

This is a design prototype, not the production client. Its illustrative data is
not connected to the API.

### Earlier React prototype

```bash
cd apps/web-prototype
npm install
npm run dev        # http://localhost:5173
```

### Flutter

The committed `pubspec.yaml` declares Flutter 3.27+ / Dart 3.6+, but
`pubspec.lock` currently requires Flutter 3.44+ / Dart 3.13+. Align the
constraints in Stage 1 before treating these commands as a supported setup.

```bash
cd apps/mobile
flutter pub get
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

Do not begin Stage 1 or any later stage without approval. Do not expose learner
data before D3 (authentication and ownership) and the database hardening gate
(D5) are resolved. Do not treat the AI design spike as an operational system, and
do not turn Quira into a conventional CBT application, treat AI as a chatbot, or
present activity as mastery. The domain foundation exists so the learning engine
can be built on explicit educational contracts.
