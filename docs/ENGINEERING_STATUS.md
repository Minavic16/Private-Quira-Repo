# Quira — Engineering Status

**Snapshot:** 2026-11-27. Baseline commit
`e1bf338d8dfb5e862a9ec206657f7ea303febbf1` plus the committed Stage 1
engineering changes dated 2026-11-27. No push, reset, rebase, amend or history
rewrite occurred.

This document records what was actually executed during the Stage 1 engineering
pass. [`README.md`](../README.md) remains the authoritative current-status
document; [`ROADMAP.md`](../ROADMAP.md) owns sequencing and
[`DECISIONS.md`](../DECISIONS.md) owns decisions. If this record and a command
output disagree, the command output wins and this record must be corrected.

## 1. Position

- **Stage 0:** complete and committed as `e1bf338 docs: complete Stage 0 truth
  reset`.
- **Stage 1:** in progress, partially verified. Rust checks/tests and advisory
  audit, Node prototypes, PGlite migration execution and static contract tests
  passed. The owner reports manually verifying the PostgreSQL database on
  2026-11-27; the exact scope was not captured. Flutter/Android, a reproducible
  native PostgreSQL contract run and CI execution remain open.
- **Stage 2:** not started; D3/O-002, D6/O-010, D9/O-009, D10/O-007 and O-006
  remain open. ADR 0015 remains Proposed.
- **Stage 3–6:** not started.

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
| Native PostgreSQL | Packages installed, but `initdb` fails with `shmget(...) Input/output error`; no local server. Owner reports a manual PostgreSQL check on 2026-11-27; commands not recorded |
| PGlite | 0.5.17 (PostgreSQL 18.7 WASM), used for migration and invariant execution |
| Flutter/Dart | Absent |
| Android SDK/JDK | Absent or not usable for a build |
| Docker/Podman | Absent |
| GitHub Actions | Not executed |

The native PostgreSQL failure is a PRoot shared-memory limitation, not a schema
failure. PGlite runs a real PostgreSQL engine compiled to WASM, but it is not a
TCP server for the Rust `tokio-postgres` contract test and is not a substitute
for the native gate.

## 3. Classification

| Area | Classification | Evidence / limit |
| --- | --- | --- |
| Rust formatting, check, Clippy | **Implemented / verified** | All three commands passed with Rust 1.100.0 |
| Rust unit, contract and edge-case tests | **Implemented / verified** | 109 library + 8 contract-surface + 9 edge-case = 126 passed |
| Read-only HTTP surface | **Implemented / verified** | Smoke test without a database: live/meta 200, ready and curriculum 503, malformed UUID 400, unknown 404, request ID preserved |
| Gated PostgreSQL contract test | **Implemented / unverified** | Test returned early because `TEST_DATABASE_URL` was unset; skip is not verification |
| Database hardening migration | **Implemented / verified under PGlite; owner-attested natively** | 19 invariant cases passed under PostgreSQL 18.7 WASM; owner reports manual PostgreSQL verification on 2026-11-27 |
| Native PostgreSQL migration | **Owner-attested / automation environment-blocked** | Owner reports manual verification; `initdb` fails under PRoot and the gated contract-test result is not recorded |
| OpenAPI/Cargo version alignment | **Implemented / verified** | Both `0.3.0`; contract test asserts equality |
| Provenance/confidence deserialization validation | **Implemented / verified** | Library tests prevent constructor bypass |
| AI harness modules | **Implemented / verified as mock-only spike** | Declared, compile, 22 test attributes included in 109 library tests |
| AI provider integration | **Missing / owner-blocked** | O-006 open; no provider adapter or learner data path |
| Durable experiment store and datasets | **Partial / missing** | In-memory store only; no datasets, prompts or reports |
| React prototype | **Implemented / verified** | Typecheck, 40/40 tests and build passed |
| Static UI prototype | **Implemented / verified** | 32/32 tests passed |
| Prototype dependency audit | **Implemented / verified** | 0 high-or-greater vulnerabilities in both |
| Rust dependency audit | **Implemented / verified** | cargo-audit 0.23.0: 0 vulnerabilities across 167 dependencies after updating `ctutils` 0.4.2 → 0.4.4 |
| Flutter/Dart | **Implemented / unverified** | SDK absent; no format, analyze, test or build |
| Android release identity/signing | **Owner-blocked** | D9/O-009 open; placeholder app ID and debug signing |
| Authentication and learner ownership | **Missing / owner-blocked** | D3/O-002 open; no module, table, route or security scheme |
| Curriculum content/import | **Missing / owner-blocked** | D6/O-010 open; no seed or licensed source |
| Learner write APIs | **Missing / blocked** | Requires D3 and native-verified hardening |
| CI definition | **Implemented / unverified** | Five jobs authored; workflow never executed |
| Deployment/staging | **Missing / owner-blocked** | D10/O-007 open |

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

Results:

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

- Flutter `pub get`, format, analyze, tests or build.
- Android debug or release build.
- Native PostgreSQL `initdb`, migration and `postgres_contract`.
- CI workflow, including the PostgreSQL service, audits and Flutter job.
- Any deployment or backup/restore.
- Any live AI provider call.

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
- Aligned Flutter/Dart constraints with the lockfile; CI pins Flutter 3.44.0.
- Fixed the static UI test glob for Node 24.
- Updated `ctutils` 0.4.2 → 0.4.4 for RUSTSEC-2026-0385; raised the declared MSRV
  to 1.87 and updated the leap-year check for the newly enabled Clippy lint.

### 5.4 CI and Makefile

- Added a PostgreSQL 17 service, migration step and
  `QUIRA_REQUIRE_DATABASE_TESTS=1` to the Rust job.
- Added static UI and dependency-audit steps; removed `continue-on-error` from
  audits.
- Added `make ui-test` and `make api-test-db`.
- The workflow definition was parsed as valid YAML on 2026-11-25 (five jobs:
  `rust`, `prototype`, `ui-prototype`, `flutter`, `contracts`). It has **not**
  been executed on GitHub Actions.

### 5.5 Final consistency checks

- `git diff --check` passed (no whitespace errors).
- The PGlite invariant suite was re-run on 2026-11-25 with three append-only
  immutability cases; all 19 cases and both views passed.
- `cargo audit` reported 0 vulnerabilities on 2026-11-26 after the `ctutils`
  update; the Rust gate was re-run and passed.
- The final tree, including the owner's `db/mod.rs` runtime pin, re-passed
  format, check, Clippy and all 126 non-database tests on 2026-11-27.

## 6. Remaining gates

| Gate | Owner / dependency | Required evidence |
| --- | --- | --- |
| Native PostgreSQL | Owner-attested / environment | Owner reports manual verification on 2026-11-27; reproducible evidence still requires applying migrations and passing `postgres_contract` on a disposable native server |
| Flutter and Android | Environment | `pub get`, format, analyze, tests and debug APK build with Flutter 3.44+ and SDK 36 |
| CI | Repository/remote | A passing workflow run with database, Flutter and audit jobs |
| Authentication | D3/O-002 | Approved architecture, ownership model and provider |
| Curriculum | D6/O-010 | Licensed source, provenance, import and seed |
| Android release | D9/O-009 | Approved application ID and release signing |
| Deployment | D10/O-007 | Selected platform, staging, backup/restore and rollback |
| Live AI | O-006 | Approved data handling, retention and provider terms |

Do not expose learner write APIs until authentication is decided and the
hardening migration passes native PostgreSQL verification.

## 7. Next actions

1. Run native PostgreSQL in a normal host or CI service, apply both migrations
   and execute `QUIRA_REQUIRE_DATABASE_TESTS=1 cargo test --locked --test
   postgres_contract`.
2. Install Flutter 3.44+ and Android SDK 36; run the Flutter checks and debug APK
   build; record actual results.
3. Run the GitHub Actions workflow and capture all job results.
4. If the API surface is to be claimed, start the process and record health,
   readiness, metadata, curriculum and error responses.
5. Only after those results, decide whether Stage 1 can be marked complete.
6. The owner authorized a commit on 2026-11-27; the Stage 1 changes were
   committed after the final Rust gate. No push was performed.
