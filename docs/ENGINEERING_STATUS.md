# Quira — Engineering Status

**Snapshot:** 2026-12-03 for the uncommitted authentication, Content Engine,
Learning Engine, Flutter and deployment pass. Baseline commit
`e1bf338d8dfb5e862a9ec206657f7ea303febbf1` plus the committed Stage 1 changes of
2026-11-27. No push, reset, rebase, amend or history rewrite occurred.

**Implementation pass (2026-12-01 to 2026-12-03, uncommitted):** added native
authentication, authenticated staff and learner HTTP routes, the guided Learning
Engine runtime, fail-closed AI governance, an expanded OpenAPI contract, Flutter
API/auth/learning integration with an offline outbox, and provider-neutral
deployment/backup configuration. All five migrations and the gated PostgreSQL
suites now run against a disposable native PostgreSQL 18.2 cluster; a backup and
empty-database restore rehearsal passed. Evidence is in §4.8. Earlier sections are
retained as historical records and are labelled accordingly.

This document records what was actually executed. [`README.md`](../README.md)
remains the authoritative current-status document; [`ROADMAP.md`](../ROADMAP.md)
owns sequencing and [`DECISIONS.md`](../DECISIONS.md) owns decisions. If this
record and a command output disagree, the command output wins and this record
must be corrected. The 2026-11-28 documentation-alignment note and all 2026-11-29
Content Engine evidence remain below as history.

## 1. Position

- **Stage 0:** complete and committed as `e1bf338 docs: complete Stage 0 truth
  reset`.
- **Stage 1:** in progress, substantially verified locally. Rust format, check,
  Clippy, the full test suite, native PostgreSQL migrations and gated suites,
  backup/restore rehearsal, Flutter format/analyze/tests and the Node prototypes
  passed. GitHub Actions and an Android SDK/JDK build remain unexecuted.
- **Stage 2:** partially resolved. D-020/ADR 0016 resolves the authentication
  direction; D-021 requires multi-subject MVP breadth; D-022/ADR 0017 approves
  the governed Content Engine; D-023/ADR 0018 and D-024 approve the Learning
  Engine and its learning principles. Authentication, the Content Engine and the
  Learning Engine now have executable, natively tested implementations with
  synthetic content. D6/O-010, O-006, D9/O-009, D10/O-007, password-reset delivery
  and the exact MVP acceptance criteria remain open. ADR 0015 remains Proposed
  and is not adopted.
- **Stage 3:** in progress as a synthetic backend-and-client vertical slice; the
  exit condition is unmet because no licensed multi-subject curriculum or
  production deployment exists.
- **Stage 4:** in progress; the Flutter client is integrated and locally tested,
  but no Android build, physical-device journey, accessibility review or release
  signing has been completed.
- **Stage 5–6:** deferred / not started. Live AI is blocked by O-006; production
  readiness is blocked by D10/O-007.

Quira is not an MVP, not a deployable learner product and not an operating AI
system.

## 2. Environment

| Capability | State |
| --- | --- |
| OS/runtime | Ubuntu 24.04 PRoot on Android aarch64 |
| Rust | 1.100.0 with rustfmt and Clippy installed |
| Rust MSRV | 1.87 declared in `Cargo.toml`; satisfied by 1.100.0 |
| Rust advisory audit | cargo-audit 0.23.0, prebuilt aarch64 binary |
| Node.js | 24.18.0 installed at `/tmp/opencode/node` |
| Python | 3.13 with `pypdf` |
| Native PostgreSQL | 18.2 via Termux binaries on an unprivileged uid, TCP `127.0.0.1:55432`; disposable cluster used for migrations and gated tests |
| PostgreSQL client tools | 18.2 Termux binaries used for backup/restore; Ubuntu `psql` 16 is not used against the 18.2 server |
| PGlite | 0.5.17 (PostgreSQL 18.7 WASM), retained as historical supporting evidence |
| Flutter/Dart | Flutter 3.50.1 / Dart 3.14.0 fetched under `/tmp/opencode`; aarch64 Dart SDK used on the aarch64 host |
| Android SDK/JDK | Absent; no APK build or device journey |
| Docker/Podman | Absent |
| GitHub Actions | Not executed |

The earlier PRoot `shmget` failure was bypassed by starting PostgreSQL through
`setpriv` on an unprivileged Termux uid. PGlite remains supporting evidence only;
the native `tokio-postgres` gate is now closed for the disposable cluster.

## 3. Classification

| Area | Classification | Evidence / limit |
| --- | --- | --- |
| Rust formatting, check, Clippy | **Implemented / verified** | All three commands passed with Rust 1.100.0 |
| Rust unit, contract and integration tests | **Implemented / verified** | Full suite passed on 2026-12-03; counts are in §4.8 |
| HTTP surface | **Implemented / verified** | Health/meta and curriculum smoke tests plus route-level tests for auth, bearer ownership, staff roles, delivery, learning writes and error mapping |
| Gated PostgreSQL contract tests | **Implemented / verified** | Domain, content, auth and learning suites passed against disposable PostgreSQL 18.2 with `QUIRA_REQUIRE_DATABASE_TESTS=1` |
| Database hardening migration | **Implemented / verified natively** | Native contract suite includes the NULL-bypass, cross-learner, diagnosis/mastery and append-only invariants |
| Native PostgreSQL migration | **Implemented / verified** | All five migrations applied to PostgreSQL 18.2; checksum ledger recorded; backup/restore rehearsal reproduced 56 tables, 2 views and 5 migrations |
| OpenAPI/Cargo version alignment | **Implemented / verified** | Both `0.3.0`; contract test asserts equality; 34 paths and unique operation IDs |
| Provenance/confidence deserialization validation | **Implemented / verified** | Library tests prevent constructor bypass |
| AI harness modules | **Implemented / verified as mock-only spike** | Modules compile; mock and governance tests pass; no network call |
| AI governance | **Implemented / verified** | Fail-closed policy, timeouts, bounded retries, fallback, structured-output validation, identifier rejection, redaction and five tests |
| AI provider integration | **Missing / owner-blocked** | O-006 open; no provider adapter or learner data path |
| Durable experiment store and datasets | **Partial / missing** | In-memory store only; no datasets, prompts or reports |
| React prototype | **Implemented / verified** | Typecheck, 40/40 tests and build passed |
| Static UI prototype | **Implemented / verified** | 32/32 tests passed |
| Prototype dependency audit | **Implemented / verified** | 0 high-or-greater vulnerabilities in both |
| Rust dependency audit | **Implemented / verified** | cargo-audit 0.23.0 on 2026-12-03: 0 vulnerabilities across 171 dependencies; `pin-project-lite` updated to 0.2.19 |
| Flutter/Dart | **Implemented / verified locally** | Format, analyze and tests executed with Flutter 3.50.1 / Dart 3.14.0; no APK build |
| Android release identity/signing | **Owner-blocked** | D9/O-009 open; placeholder app ID and debug signing |
| Authentication and learner ownership | **Implemented / verified** | Guest, registration, sign-in/out, sessions, conversion, recovery/reset, Argon2id, hashed tokens, rate limits, audit and bearer ownership; unit and native PostgreSQL tests pass |
| Content Engine | **Implemented with synthetic fixtures / production-blocked** | Contract, validation, lifecycle, CLI, staff HTTP workflow, learner delivery and session pinning; native content tests pass; no licensed production content |
| Content Engine CLI | **Implemented / verified** | `validate`, `inspect`, `diff` and `help` integration tests pass; database operations exercised through repository tests |
| Learning Engine | **Implemented with synthetic fixtures / production-blocked** | Guided runtime, baseline, deterministic feedback, branching, idempotency, ownership, progress and append-only records; native learning test passes; no production content |
| Curriculum content/import | **Missing / owner-blocked** | D6/O-010 open; no seed or licensed source; D-021 requires multiple subjects |
| Learner write APIs | **Implemented / verified** | Authenticated sessions, baseline, responses, step completion, pause/resume/complete and progress with idempotency and ownership |
| CI definition | **Implemented / unverified** | Six jobs authored; workflow never executed |
| Deployment/staging | **Reference configuration only / owner-blocked** | D10/O-007 open; env template, systemd unit, backup/restore scripts and local rehearsal exist |

## 4. Executed verification

### 4.1 Rust

Commands, run from `services/api`:

```bash
cargo fmt --all -- --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo audit
```

Results (historical Stage 1 run, 2026-11-27/28; the 2026-11-29 Content Engine
result is in §4.7):

- format, check and Clippy passed with no warnings;
- `cargo test --locked` reported:
  - 109 library tests passed;
  - 8 contract-surface tests passed;
  - 9 educational edge-case tests passed;
  - 1 PostgreSQL contract test returned early because `TEST_DATABASE_URL` was
    unset;
  - 0 doc tests.

The 126 passing tests include mock-only AI harness tests. No test made a network
provider call. The PostgreSQL test result is **not** evidence that the migration
ran on native PostgreSQL.

The Rust format, check, Clippy and full test commands were re-run on 2026-11-28
after the documentation-alignment pass with the same result: 126 non-database
tests passed and the gated PostgreSQL test returned early. The 8 contract-surface
tests were also re-run separately after the OpenAPI description update and
passed.

The skip guard was also tested deliberately: with
`QUIRA_REQUIRE_DATABASE_TESTS=1` and no `TEST_DATABASE_URL`, the contract test
failed with the expected assertion (exit 101). `make api-test-db` likewise fails
closed when `TEST_DATABASE_URL` is unset. These are correct guard behaviours, not
test failures caused by the code.

On 2026-11-26, `cargo audit` (cargo-audit 0.23.0) initially found
`RUSTSEC-2026-0385` in `ctutils 0.4.2`, reached through
`digest`/`sha2`/`postgres-protocol`. `ctutils` was updated to 0.4.4, the declared
MSRV was raised from 1.85 to 1.87, and `src/domain/time.rs` was adjusted for the
`manual_is_multiple_of` Clippy lint that the higher MSRV exposed. All four Rust
commands were re-run afterwards and passed. A follow-up audit scanned 167
dependencies and reported 0 vulnerabilities.

### 4.2 PGlite PostgreSQL 18.7

Both migrations were applied from an empty database:

- `20261030000100_foundation.sql`
- `20261030000200_domain_foundation.sql`

Observed schema metrics:

| Object | Count |
| --- | --- |
| Tables | 30 |
| `CHECK` constraints | 166 |
| Foreign keys | 78 |
| Unique constraints | 29 |
| Non-internal triggers | 29 |
| Indexes (including primary-key and unique indexes) | 100 |
| Views | 2 |

The invariant script executed 19 invariant cases plus two view queries, all passing:

1. a response cannot join another learner's session;
2. evidence cannot join another learner's session;
3. a transfer assessment needs a context;
4. a voided response needs a reason;
5. transfer evidence needs a context;
6. AI interpretations need provider and model;
7. a completed intervention needs outcome notes;
8. evidence cannot link another learner's response;
9. a response cannot supersede another learner's response;
10. a question version cannot supersede another question's version;
11. an interpretation cannot supersede another response's interpretation;
12. one observation cannot confirm a diagnosis;
13. an intervention cannot reference another learner's finding;
14. a mixed `not_mastered` evaluation is accepted;
15. mastery requires two independent supporting observations;
16. mastery evidence cannot belong to another learner;
17. evidence is append-only (updates rejected);
18. a submitted response is immutable (updates rejected);
19. responses cannot be deleted.

Both derived views were then queried successfully:
`v_objective_evidence_summary` returned the seeded learner/objective row with the
expected insufficient-evidence count, and `v_latest_mastery_evaluation` returned
one row for that learner/objective.

The script lives outside the repository at
`/tmp/opencode/pglite/verify-invariants.mjs`. It is an execution aid, not a
replacement for the committed native-PostgreSQL test.

### 4.3 Prototypes

React prototype (`apps/web-prototype`):

- `npm run typecheck` passed;
- `npm test` passed 40/40;
- `npm run build` passed;
- `npm audit --audit-level=high` found 0 vulnerabilities.

Static UI prototype (`apps/ui-prototype`):

- `npm test` passed 32/32;
- `npm audit --audit-level=high` found 0 vulnerabilities.

The Playwright browser journey was not re-run; its historical 52-step report is
not current verification. Neither prototype is connected to the API.

`make verify` was also run end to end on 2026-11-26 on the final tree and passed:
it repeated the Rust checks/tests, React typecheck/40 tests/build, static UI 32
tests and OpenAPI JSON validation.

### 4.4 Not executed

- Android debug or release build, emulator/physical-device journey and
  accessibility review.
- GitHub Actions workflow, including its PostgreSQL service and dependency
  audits.
- Any deployment, staging environment or off-site restore.
- Any live AI provider call.
- The Playwright browser journey for the React prototype in this pass; only its
  historical report is available.

### 4.5 API smoke test

The API binary was started on `127.0.0.1:18080` without `DATABASE_URL` on
2026-11-24 and re-smoked on `127.0.0.1:18081` on 2026-11-26, then stopped.
Observed:

| Request | Result |
| --- | --- |
| `GET /health/live` | 200 `{"status":"ok","service":"quira-api","version":"0.3.0"}` |
| `GET /health/ready` | 503 `application/problem+json`, `service_unavailable` |
| `GET /api/v1/meta` | 200 `{"service":"quira-api","version":"0.3.0","api_version":"v1"}` |
| `GET /api/v1/curriculum/subjects` | 503 `application/problem+json` |
| `GET /api/v1/curriculum/subjects/not-a-uuid` | 400 `invalid_request`, `field: subject_id` |
| `GET /api/v1/nope` | 404 |
| Request with `x-request-id: smoke-test-1234` | Response preserved `smoke-test-1234` |

This verifies the no-database HTTP path only. It does not verify repository
queries or any PostgreSQL-backed route.

### 4.6 Owner-reported PostgreSQL verification

On 2026-11-27 the repository owner reported manually verifying the PostgreSQL
database. They also added the `deadpool_postgres::Runtime::Tokio1` pool runtime
pin in `src/db/mod.rs`, which the full Rust gate covers. The exact database
commands, schema checks and outputs were **not** captured in this repository.
No local PostgreSQL server was reachable from the engineering session
afterwards, so the gated `postgres_contract` result could not be reproduced.
This attestation is recorded as owner-supplied evidence and does not by itself
close the automated native-PostgreSQL gate.

### 4.7 Content Engine implementation (2026-11-29, uncommitted)

Commands, run from `services/api`:

```bash
cargo fmt --all -- --check
cargo check --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Results:

- format, check and Clippy passed with no warnings;
- 131 library tests passed;
- 5 CLI tests passed (`validate`, `inspect`, `diff`, `help`, invalid-package exit
  code);
- 6 synthetic end-to-end content tests passed (validate, approve, release,
  scoped delivery, supersede, rollback, deprecate, invalid-package rejection and
  dependency closure);
- 6 static content-migration contract tests passed;
- 8 existing contract-surface tests and 9 educational edge-case tests passed;
- 165 non-database tests passed in total;
- the existing domain PostgreSQL test and the new Content Engine PostgreSQL test
  both returned early because `TEST_DATABASE_URL` was unset. These skips are not
  native verification;
- 0 doc tests.

The CLI was also executed directly:

```bash
cargo run --quiet --bin quira-content -- validate \
  tests/fixtures/content/valid_lesson.quira.json \
  --catalog tests/fixtures/content/catalog.quira.json --seal --json
```

It reported `valid: true` and content hash
`d1d8c62403fd655b720c1892be3583894093b6d44c8bab098d3886d9462e9293`. The
invalid-answer-key fixture reported `valid: false` with
`answer_key_not_acceptable` and exited with status 1.

PGlite PostgreSQL 18.7 (WASM) applied all three migrations from an empty
database and reported 43 tables, 221 `CHECK` constraints, 100 foreign keys, 31
unique constraints, 46 non-internal triggers, 124 indexes and 2 views, with
`schema_stage = content_engine`. The Content Engine invariant script
`services/api/tests/pglite/content_engine_invariants.mjs` executed 39 checks,
all passing. Categories:

1. illegal lifecycle shortcuts and rejection transitions;
2. published package, child, asset and audit immutability;
3. validation, lifecycle, release-package and delivery-manifest append-only
   history;
4. release requires a published package and an exact content hash;
5. one active release per channel/scope and immutable release identity;
6. release dependencies must be published and hash-matched;
7. deprecated versions cannot be republished or released;
8. package questions reference the existing question bank;
9. SHA-256 content-hash shape.

Implementation files:

- `services/api/src/domain/content/model.rs`
- `services/api/src/domain/content/validation.rs`
- `services/api/src/domain/content/lifecycle.rs`
- `services/api/src/content/mod.rs`
- `services/api/src/content/memory.rs`
- `services/api/src/repository/content.rs`
- `services/api/src/bin/quira-content.rs`
- `services/api/migrations/20261128000100_content_engine.sql`
- `services/api/tests/content_engine.rs`
- `services/api/tests/content_cli.rs`
- `services/api/tests/content_migration_contract.rs`
- `services/api/tests/content_postgres.rs`
- `services/api/tests/fixtures/content/`
- `services/api/tests/pglite/content_engine_invariants.mjs`

Acceptance status:

- **Accepted for the synthetic internal contract:** canonical package model,
  deterministic validation, lifecycle/versioning, forward migration, PostgreSQL
  and in-memory persistence, CLI operations and internal delivery resolution.
- **Not accepted for production publishing:** D6/O-010 source and licensing,
  native PostgreSQL verification, staff authentication/HTTP API, learner
  delivery authorization, session pinning, object storage and automated content
  CI remain missing or blocked.
- The pre-`5990538` migration-integrity issue is unchanged. The content migration
  is new and forward-only; no historical migration was edited and no checksum was
  patched.

### 4.8 Final local verification (2026-12-03)

Toolchain: Rust 1.100.0, Flutter 3.50.1 / Dart 3.14.0, Node 24.18.0 and native
PostgreSQL 18.2. The Flutter archive and aarch64 Dart SDK were checksum-verified
before use.

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo check --locked --all-targets` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed, no warnings |
| `cargo audit` | 0 vulnerabilities across 171 dependencies; no warnings |
| `cargo test --locked` with `QUIRA_REQUIRE_DATABASE_TESTS=1` and native PostgreSQL | **198 passed, 0 failed, 0 ignored** |
| Rust test breakdown | 160 library; auth PostgreSQL 1; content CLI 5; content end-to-end 6; content migration contract 6; content PostgreSQL 1; contract surface 8; educational edge cases 9; learning PostgreSQL 1; domain PostgreSQL 1 |
| `flutter pub get --enforce-lockfile` | Passed |
| `dart format --output=none --set-exit-if-changed lib test` | Passed, 56 files unchanged |
| `flutter analyze` | Passed, no issues |
| `flutter test` | **97 passed, 4 skipped, 0 failed**; skips are screenshot tests disabled unless `QUIRA_SCREENSHOTS=true` |
| React `npm run typecheck` / `npm test` / `npm run build` | Passed / **40/40** / Passed |
| Static UI `npm test` | **32/32** passed |
| Both prototype `npm audit --audit-level=high` runs | 0 vulnerabilities |
| OpenAPI/Cargo version and operation-ID check | `0.3.0`; 34 paths, 35 operations, 80 schemas, unique IDs |
| Operations checks | Shell syntax passed; 5 ordered forward-only migrations validated |
| CI YAML parse | Six jobs parsed: `rust`, `prototype`, `ui-prototype`, `flutter`, `contracts`, `operations` |

The Flutter client now imports the official `material_ui` 1.12 package because
Flutter 3.50 deprecates `package:flutter/material.dart`; the dependency is locked
and the analyzer is clean. `flutter_secure_storage` 11.2 supplies the Android
secure-session store. Neither the Android APK build nor the GitHub Actions
workflow was executed.

## 5. Changes made in this pass

### 5.1 Database hardening

`services/api/migrations/20261030000200_domain_foundation.sql` was edited in
place because it had never been applied anywhere shared. Changes include:

- all four documented `NULL`-bypassable checks fixed;
- AI-origin provider/model requirements;
- submitted-response answer requirement while permitting incomplete drafts;
- composite foreign keys binding responses, evidence, interpretations, question
  versions, sessions, interventions, mastery evaluations and diagnostic evidence
  to one learner and objective;
- deferred triggers enforcing mastery status consistency and confirmed-diagnosis
  evidence independence;
- corrected `not_mastered` and `insufficient_evidence` semantics;
- explicit `deadpool_postgres::Runtime::Tokio1` pool runtime in
  `src/db/mod.rs` so the pool builder does not depend on an implicit runtime;
- tests in `services/api/tests/postgres_contract.rs` and
  `services/api/tests/contract_surface.rs`.

### 5.2 AI harness

- Declared `adapter`, `experiment` and `orchestration` in `src/ai/mod.rs`.
- Repaired compilation and interface mismatches.
- Added `InMemoryExperimentStore` and mock-only tests.
- Removed the unused `reqwest` dependency so the crate does not imply a live
  transport.
- Kept the harness outside HTTP and learner data paths.

### 5.3 Contracts and toolchains

- OpenAPI version aligned to `0.3.0`; contract test asserts equality with
  `CARGO_PKG_VERSION`.
- Added `services/api/rust-toolchain.toml` (Rust 1.100.0) and `.nvmrc` (Node
  24.18.0).
- Aligned Flutter/Dart constraints with the lockfile; CI pins Flutter 3.50.1
  (Dart 3.14).
- Fixed the static UI test glob for Node 24.
- Updated `ctutils` 0.4.2 → 0.4.4 for RUSTSEC-2026-0385; raised the declared MSRV
  to 1.87 and updated the leap-year check for the newly enabled Clippy lint.

### 5.4 CI and Makefile

- Added a PostgreSQL 17 service, migration step and
  `QUIRA_REQUIRE_DATABASE_TESTS=1` to the Rust job.
- Added static UI and dependency-audit steps; removed `continue-on-error` from
  audits.
- Added `make ui-test` and `make api-test-db`.
- The workflow definition was parsed again on 2026-12-03 (six jobs: `rust`,
  `prototype`, `ui-prototype`, `flutter`, `contracts` and `operations`). It has
  **not** been executed on GitHub Actions.

### 5.5 Final consistency checks

- `git diff --check` passed (no whitespace errors).
- The PGlite invariant suite was re-run on 2026-11-25 with three append-only
  immutability cases; all 19 cases and both views passed.
- `cargo audit` reported 0 vulnerabilities on 2026-11-26 after the `ctutils`
  update; the Rust gate was re-run and passed.
- The final Stage 1 tree, including the owner's `db/mod.rs` runtime pin,
  re-passed format, check, Clippy and all 126 non-database tests on 2026-11-27.
  The 2026-11-29 Content Engine pass raised the non-database count to 164.

### 5.6 Authentication, Learning Engine, Flutter and operations pass

Authentication:

- forward migration `20261201000100_authentication.sql`;
- `src/auth/` service, token handling, Argon2id password policy, rate limits and
  memory/PostgreSQL repositories;
- `src/http/auth.rs` guest, registration, sign-in/out, session, conversion and
  recovery routes;
- `tests/auth_postgres.rs` native PostgreSQL coverage.

Learning Engine and learner delivery:

- forward migration `20261202000100_learning_runtime.sql`;
- `src/learning/mod.rs` runtime and deterministic feedback/branching logic;
- `src/repository/learning.rs` PostgreSQL adapter with append-only guards;
- `src/http/learning.rs` authenticated learner routes and delivery endpoint;
- `tests/learning_postgres.rs` native PostgreSQL coverage.

Staff content and AI governance:

- `src/http/staff.rs` authenticated ingest/validate/list/get/approve/release/
  deprecate workflow with `administrator` role enforcement;
- `src/ai/governance.rs` fail-closed execution policy, timeout, retry, fallback,
  structured-output validation, identifier rejection, redaction and metadata;
- `ModelAdapter` delegation through `Arc` and `?Sized` orchestration.

Contracts and Flutter:

- `contracts/openapi/quira.v1.json` expanded to 34 paths, 35 operations and 80
  schemas;
- `contracts/README.md` updated to the implemented surface;
- Flutter API client, secure auth store/repository, learning/curriculum
  repositories, lesson screen, shell wiring and SQLite schema v4;
- Flutter tests for API error mapping, auth, offline outbox, idempotency,
  learner mismatch and cached delivery;
- migration from the deprecated SDK Material import to the official
  `material_ui` 1.12 package, with a clean analyzer and a locked dependency set.

Operations:

- `docs/DEPLOYMENT.md` rewritten for the current surface with backup/recovery
  procedures;
- `deploy/quira-api.env.example` and `deploy/quira-api.service`;
- `scripts/backup-postgres.sh` and `scripts/restore-postgres.sh`;
- CI contract/version and operations checks, Flutter 3.50.1 pin and six jobs.

Acceptance status:

- **Accepted for the synthetic vertical slice:** auth, delivery, learning,
  staff workflow, governance, OpenAPI, Flutter integration and backup/restore.
- **Not accepted for production:** licensed content (D6/O-010), live AI (O-006),
  password-reset delivery, Android signing (D9/O-009), deployment/staging
  (D10/O-007), GitHub Actions execution and device verification.

## 6. Remaining gates

| Gate | Owner / dependency | Required evidence |
| --- | --- | --- |
| Native PostgreSQL | Resolved for disposable environment | All five migrations and the four gated suites passed on PostgreSQL 18.2; production database still requires an approved migration window |
| Migration integrity | D5 / owner | Automated native run closed; any pre-`5990538` database must still be identified and inspected; see [`MIGRATION_INTEGRITY.md`](MIGRATION_INTEGRITY.md) |
| Flutter and Android | Environment | Flutter format/analyze/tests pass; debug APK build, device journey and accessibility review remain unexecuted |
| CI | Repository/remote | A passing workflow run with database, Flutter, contracts and operations jobs |
| Authentication | D-020/ADR 0016 | Implemented and natively tested; password-reset delivery, production secrets and TLS enforcement remain open |
| Content Engine (synthetic) | D-022/ADR 0017 | Implemented and natively tested; staff workflow and learner delivery exist with synthetic fixtures |
| Content Engine (production) | D-022 + D6/O-010 | Licensed production content, approved rollback procedure, object storage and automated content CI |
| Learning Engine | D-023/ADR 0018 | Implemented guided runtime with synthetic content; production curriculum and full mastery workflow remain missing |
| Curriculum | D6/O-010 | Licensed source, provenance, import and seed for the approved multi-subject scope |
| Password-reset delivery | Owner | Approved email transport, credentials and delivery test |
| Android release | D9/O-009 | Approved application ID and release signing |
| Deployment | D10/O-007 | Selected platform, staging, off-site backup, monitoring and rollback |
| Live AI | O-006 | Approved data handling, retention and provider terms |

Learner write APIs are implemented and require a bearer session. Do not expose a
production deployment until D10/O-007 supplies TLS, secrets, monitoring, backups
and incident ownership, and D6/O-010 supplies licensed content.

## 7. Next actions

1. Run the GitHub Actions workflow and capture all job results.
2. Install Android SDK/JDK 36, build a debug APK, run the synthetic journey on an
   emulator or physical device, and record the result.
3. Configure an owner-approved password-reset delivery transport and test it with
   a non-learner mailbox.
4. Resolve D6/O-010 before importing or publishing production curriculum.
5. Resolve D10/O-007, then rehearse migration, restore and rollback in staging
   with off-site backup storage.
6. The 2026-12-01 to 2026-12-03 pass remains uncommitted. No push was performed.
