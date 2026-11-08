# Phase 1 — Production Foundation

**Date:** 2026-10-30
**Status:** Implemented. Executable checks that the environment permits have
passed; Flutter, live PostgreSQL, Docker and CI checks are blocked and are **not**
claimed as verified.
**Approval:** Phase 2 has not started and requires explicit approval.

---

## 1. Objective

Establish a clean, working foundation for Quira's production system without
implementing the learning engine, AI workflows or Phases 2–8:

- Polyglot monorepo with a Flutter app, Rust backend, contracts, infrastructure,
  evaluation space and documentation.
- Configuration and environment management.
- PostgreSQL integration and migration infrastructure.
- SQLite local foundation.
- API conventions, logging and error handling.
- Automated tests, CI and development/deployment documentation.
- Preserve and re-verify the existing React prototype.

---

## 2. What was inspected

- Complete prototype source: routes, screens, components, styles, content
  fixtures, domain rules, storage adapter, build configuration and tests.
- Domain behaviour: deterministic evaluation, continuation/recommendation rules,
  progress and session persistence, study setup and local reset.
- Prototype verification assets: 40 Node tests and the Playwright UI journey.
- Existing documentation and its separate-repository production proposal.
- Toolchain availability: Rust/Cargo/rustfmt/Clippy, Node/npm/Make present;
  Flutter, Dart, PostgreSQL, `psql`, Docker/Podman and `sqlite3` absent.
- Host constraints: ARM64 Linux, limited free disk and memory; SQLx macro
  compilation exhausted the filesystem.

---

## 3. Architecture selected

- **Polyglot monorepo:** `apps/mobile`, `apps/web-prototype`, `services/api`,
  `contracts`, `infra`, `evals`, `docs`.
- **Backend:** Rust modular monolith with Axum/Tokio. One deployable process.
- **Database:** PostgreSQL server-side; `sqflite` SQLite on device.
- **API:** versioned REST/JSON at `/api/v1`, `snake_case`, RFC 9457 Problem
  Details, request IDs, explicit health probes.
- **Migrations:** ordered SQL, separate `migrate` binary, advisory lock,
  SHA-256 checksums, no auto-migration.
- **AI:** provider-independent adapters, versioned operational/educational
  contracts, independent harness. No AI code in Phase 1.
- **Mobile:** Flutter/Dart, Android-first, offline-first foundations.
- **Prototype:** retained as a tested design and behaviour reference, not the
  production client.

Full rationale and module boundaries are in [`/ARCHITECTURE.md`](../../ARCHITECTURE.md)
and [`/docs/adr/`](../adr/).

---

## 4. What was delivered

### 4.1 Monorepo

- Prototype moved intact from the repository root to `apps/web-prototype`.
- Old proposal archived at `docs/archive/production-architecture-proposal.md`
  with a superseded notice.
- Root README, Makefile, `.gitignore`, CI workflow and documentation.
- No commits were created; the repository remains on branch `main` with all files
  untracked.

### 4.2 Rust API (`services/api`)

- `Config` with environment parsing, validation and credential-redacted debug
  output.
- TLS PostgreSQL pool via `deadpool-postgres`, `tokio-postgres` and
  `tokio-postgres-rustls`.
- Custom checksummed migration runner and a separate `src/bin/migrate.rs`.
- Initial migration `20261030000100_foundation.sql` creating only
  `app_metadata`.
- Axum router with:
  - `GET /health/live`
  - `GET /health/ready`
  - `GET /api/v1/meta`
  - Problem Details fallback
- RFC 9457 error boundary that logs internal detail and returns none.
- Request IDs and HTTP tracing.
- Pretty local logs, JSON logs in production, `RUST_LOG` filtering.
- Graceful Ctrl+C/SIGTERM shutdown.
- 14 unit tests covering configuration, migration discovery, HTTP errors and request IDs.

### 4.3 Flutter application (`apps/mobile`)

- `pubspec.yaml` and strict `analysis_options.yaml`.
- Build-time `AppConfig` with environment parsing and production HTTPS
  enforcement.
- Design tokens and Material theme derived from the prototype (paper, ink green,
  clay, editorial serif display).
- `AppDatabase` using `sqflite`, schema version 1, `local_metadata` table,
  explicit upgrade failure and injectable database factory.
- Startup gate with loading, honest failure/retry and local database
  initialisation.
- Startup screen reporting foundation status only; no fabricated streaks, scores
  or mastery.
- Tests authored for configuration, SQLite metadata and the startup screen.
- **These files have not been compiled, analysed or tested.**

### 4.4 Contracts and infrastructure

- `contracts/openapi/quira.v1.json` covering only the implemented endpoints.
- Contract category and versioning guidance.
- `infra/compose.yaml` for local PostgreSQL 17.
- `evals/README.md` defining the harness boundary, workloads, dataset policy and
  measures without inventing results.
- `.github/workflows/ci.yml` with Rust, prototype, Flutter and contract jobs.

### 4.5 Documentation

- `PROJECT_CONTEXT.md` — product vision, educational requirements, AI
  responsibilities, CDG constraints, standards.
- `ARCHITECTURE.md` — system context, monorepo rationale, module boundaries, API
  conventions, persistence, AI boundary, offline direction, security,
  observability, testing, deployment.
- `ROADMAP.md` — phases, dependencies, exit criteria, risks.
- `DECISIONS.md` — approved, provisional, open and superseded decisions.
- `DEVELOPMENT.md` — setup, commands, migrations, conventions, CI, troubleshooting.
- `docs/DEPLOYMENT.md` — release artefacts, configuration, migration sequence,
  health checks, TLS, security checklist and deliberate omissions.
- Eight ADRs (`docs/adr/0001`–`0008`).
- API, mobile, contracts and evals READMEs; root README; this phase record.

---

## 5. Directory structure

```text
quira/
├── apps/
│   ├── mobile/
│   │   ├── lib/app/quira_app.dart
│   │   ├── lib/core/config/app_config.dart
│   │   ├── lib/core/database/app_database.dart
│   │   ├── lib/core/theme/quira_theme.dart
│   │   ├── lib/features/startup/startup_screen.dart
│   │   ├── test/
│   │   └── pubspec.yaml
│   └── web-prototype/            preserved React prototype
├── services/api/
│   ├── migrations/20261030000100_foundation.sql
│   ├── src/{bin,db,http}/, config.rs, error.rs, state.rs, telemetry.rs
│   └── Cargo.toml
├── contracts/
│   ├── openapi/quira.v1.json
│   └── README.md
├── infra/compose.yaml
├── evals/README.md
├── docs/
│   ├── adr/0001–0008
│   ├── archive/production-architecture-proposal.md
│   └── phases/PHASE_1.md
├── .github/workflows/ci.yml
├── Makefile
├── README.md
├── PROJECT_CONTEXT.md
├── ARCHITECTURE.md
├── ROADMAP.md
├── DECISIONS.md
└── DEVELOPMENT.md
```

No empty domain modules or fake services were created.

---

## 6. Verification

### 6.1 Executed and passed

| Check | Command | Actual result |
| --- | --- | --- |
| Rust formatting | `cargo fmt --all -- --check` | Exit 0 |
| Rust compilation | `cargo check --all-targets` | Passed |
| Rust lint | `cargo clippy --all-targets -- -D warnings` | Passed, no warnings |
| Rust tests | `cargo test` | **14 passed, 0 failed** |
| API binary build | `cargo build --bin quira-api` | Passed |
| API liveness | `curl /health/live` | `200 application/json`, `{"status":"ok","service":"quira-api","version":"0.1.0"}` |
| API readiness without DB | `curl /health/ready` | `503 application/problem+json`, code `service_unavailable` |
| API metadata | `curl /api/v1/meta` | `200`, `api_version` = `v1` |
| Unknown route | `curl /api/v1/nope` | `404 application/problem+json`, code `not_found` |
| Graceful shutdown | SIGTERM to running binary | Logged shutdown; process exited cleanly |
| Request IDs | `curl` with and without `x-request-id` | Generated UUID returned; supplied `smoke-request` preserved |
| CI/compose YAML syntax | PyYAML `safe_load` | Valid YAML (syntax only) |
| OpenAPI JSON syntax | `python3 -m json.tool` | Valid JSON |
| Root Makefile | `make help`, `make check-openapi` | Targets discovered; contract check passed |
| Prototype typecheck | `npm run typecheck` | Passed |
| Prototype tests | `npm test` | **40 passed, 0 failed** |
| Prototype build | `npm run build` | Passed; JS 277.14 kB raw / 83.92 kB gzip; CSS 31.09 kB / 5.89 kB gzip |
| Prototype UI journey | `npm run verify:ui` (earlier in this phase) | **52 steps passed, 30 screenshots**, no console/page/request failures |

The UI journey was run after moving the prototype and before the final README-only
changes. The prototype source was not modified after that run except documentation.
Its Playwright browser cache was subsequently removed to free disk; rerunning the
journey requires reinstalling Chromium.

### 6.2 Not executed — blocked

| Check | Reason | Consequence |
| --- | --- | --- |
| `flutter pub get` | Flutter/Dart SDK absent | Dependencies not resolved |
| `flutter analyze` | SDK absent | Dart code unverified |
| `flutter test` | SDK absent | Three authored test files unverified |
| `dart format --check` | SDK absent | Formatting unverified |
| Android runner generation | SDK absent | No installable Android build |
| Migration against PostgreSQL | PostgreSQL, `psql` and Docker absent | SQL never executed |
| Repository/database integration tests | No database; none written yet | Query correctness unproven |
| Docker compose | Docker/Podman absent | Compose file unexecuted |
| CI workflow | GitHub Actions unavailable locally | Workflow authored, not run |
| Production TLS connection | No PostgreSQL server | rustls path not integration-tested |
| Low-end Android performance | No device/SDK | No performance claim |

### 6.3 Verification integrity

- No Flutter or database check is reported as passed.
- The 14 Rust tests are unit tests; they do not prove SQL execution.
- OpenAPI validation is JSON syntax only, not full OpenAPI semantics.
- CI is not evidence until it runs in GitHub Actions.
- YAML files were syntax-checked only; GitHub Actions and Compose semantics were
  not validated locally.

---

## 7. Deviations and decisions made during Phase 1

1. **SQLx replaced by `deadpool-postgres` + `tokio-postgres`.** SQLx macro
   compilation exhausted the host filesystem. Recorded in `DECISIONS.md` D-005 and
   ADR 0005. Phase 2 must add database integration tests to compensate for lost
   compile-time query checking.
2. **Custom migration runner instead of SQLx migrations.** Chosen to keep the
   explicit migrate-binary workflow and avoid the heavy dependency. It adds
   tests, advisory locking and checksums.
3. **Flutter runner not generated.** Generating platform scaffolding without the
   SDK would produce unverified files. The source skeleton is committed; the
   Android runner must be generated and reviewed on a Flutter-capable machine.
4. **No authentication and no learner endpoints.** Only operational and metadata
   endpoints exist, so no unprotected learner surface was created.
5. **`snake_case` JSON.** Chosen for consistency with Rust/PostgreSQL; Flutter
   maps at its boundary.
6. **Prototype retained rather than rewritten.** Its tested continuation,
   evaluation and progress behaviour remains reference material.

---

## 8. Outstanding decisions

The full register is [`/DECISIONS.md`](../../DECISIONS.md). The items that most
constrain Phase 2:

| ID | Decision | Recommendation |
| --- | --- | --- |
| O-001 | Server ID strategy | UUIDv7 server IDs; separate client idempotency keys |
| O-002 | Authentication/authorization | Short-lived access tokens, refresh rotation, managed identity evaluation, learner/content/admin roles |
| O-003 | Offline sync conflict policy | Append-only evidence with idempotency; no last-write-wins for evidence |
| O-004 | Evidence/mastery computation | Categorical evidence and uncertainty first; no numerical knowledge tracing until justified |
| O-005 | CDG integration | Inspect actual assets; provenance-aware curriculum port; no invented mappings |
| O-006 | AI data handling | Minimum context, redaction, retention policy, consent for evaluation data |
| O-007 | Deployment platform | Small container platform/managed VM with managed PostgreSQL; no Kubernetes |
| O-008 | CI database integration | PostgreSQL service container and dedicated test database |
| O-009 | Flutter application ID/runner | `com.quira.app` provisional; generate and review Android runner |
| O-010 | Content licensing/alignment | Keep sample content labelled; no JAMB/WAEC alignment claim without evidence |

Provisional model candidates (DeepSeek V4.1-Flash, Claude Opus 5.5, Gemini 4
Carbon) remain unverified. No model capability, availability or pricing claim is
made.

---

## 9. Known limitations

- Flutter code is unverified and has no Android runner, icon set, signing,
  release configuration or device build.
- The SQLite migration path only has version 1; upgrade behaviour is deliberately
  unimplemented and fails loudly.
- PostgreSQL migration SQL has never run. The `app_metadata` table is the only
  schema object.
- No learner, curriculum, content, session, evidence, assessment, intervention or
  mastery entities exist.
- No authentication, authorization, CORS, rate limiting or audit log.
- No AI adapters, contracts, traces, harness, datasets or evaluation results.
- No offline sync, outbox or conflict handling.
- No database integration tests; CI has not run.
- No production deployment manifests, backups or monitoring backend.
- Production TLS is not enforced by configuration validation yet; `sslmode` must
  be set correctly by the deployment platform.
- The repository has no commits; all files are untracked on `main`.
- The prototype is a reference only; its rules are not yet ported to Flutter.
- OpenAPI document is syntax-checked only; semantic linting is Phase 2 work.
- Disk headroom remains limited (about 760 MB at completion), so dependency
  additions must be deliberate.

---

## 10. Recommended next phase

Proceed to **Phase 2 — Domain contracts and core data model** only after approval
and, preferably, after running the blocked Phase 1 checks in a capable
environment.

Suggested Phase 2 order:

1. Inspect the existing CDG assets and record their actual structure.
2. Decide identity, idempotency and offline conflict rules (O-001–O-003).
3. Define foundational educational types and evidence classifications.
4. Write versioned operational and educational contracts with JSON Schema.
5. Add the minimum PostgreSQL schema and SQLite migration for the first workflow.
6. Add contract validation and database integration tests to CI.
7. Expose the first learner endpoints behind authentication decisions.
8. Record decisions and limitations in `docs/phases/PHASE_2.md`.

Phase 2 must not add AI provider calls or the learning engine. AI integration
belongs to Phase 3, and the first vertical slice to Phase 4.

---

## 11. Approval gate

Phase 1 is reported. No Phase 2 work has begun. Awaiting approval and any
corrections to the architecture, decisions or scope above.
