# Quira — Development Guide

**Status:** development guide for the current foundation. Last reviewed
2026-11-27 during a partial Stage 1 pass. Current implementation status is
authoritative in [`README.md`](README.md); executed evidence is recorded in
[`docs/ENGINEERING_STATUS.md`](docs/ENGINEERING_STATUS.md). Commands marked
“executed” in this guide ran on the current host; everything else is intended
usage, not a recorded result.

This guide covers local setup, commands and conventions. Architecture is in
[`ARCHITECTURE.md`](ARCHITECTURE.md); product requirements are in
[`PROJECT_CONTEXT.md`](PROJECT_CONTEXT.md); the domain model is in
[`docs/domain/`](docs/domain/).

---

## 1. Toolchain

| Tool | Version | Current environment |
| --- | --- | --- |
| Rust | 1.100.0 (pinned) | **Installed**; format/check/Clippy/tests executed |
| Crate MSRV | 1.87 declared in `Cargo.toml` | Satisfied by Rust 1.100.0 |
| Cargo | 1.100.0 | **Installed** |
| rustfmt | 1.100.0 component | **Installed** |
| Clippy | 1.100.0 component | **Installed** |
| Node.js | 24.18.0 (pinned in `.nvmrc`) | **Installed at `/tmp/opencode/node`**; prototype tests executed |
| npm | Bundled with Node 24.18.0 | **Installed** |
| Make | 4.3 | Available |
| Flutter | 3.44.0 (manifest, lockfile and CI) | **Not installed** |
| Dart | 3.13.0+ (manifest and lockfile) | **Not installed** |
| PostgreSQL | 17 in CI; 18.7 via PGlite locally | **Native server unavailable**; PGlite executed migrations |
| Docker / Podman | Any recent | **Not installed** |
| `sqlite3` CLI | Optional | **Not installed** |
| Python | 3.13.13 | Available |
| cargo-audit | 0.23.0 | Available as a prebuilt aarch64 binary; Rust audit executed |
| Git | 2.43.0 | Available |

Do not report Flutter, Android, native PostgreSQL, container, CI or deployment
checks as passed unless the tools are actually present and the commands were
executed. The Rust and Node results above are recorded in
[`docs/ENGINEERING_STATUS.md`](docs/ENGINEERING_STATUS.md); the rest are not.

The repository pins Rust in `services/api/rust-toolchain.toml` and Node in
`.nvmrc`. CI also pins Flutter 3.44.0.

---

## 2. First setup

```bash
git clone <repository>
cd quira

# API environment template
cp services/api/.env.example services/api/.env
$EDITOR services/api/.env

# Prototype dependencies
cd apps/web-prototype && npm install && cd ../..

# Flutter dependencies (requires Flutter SDK)
cd apps/mobile && flutter pub get && cd ../..
```

The API reads process environment variables only; it does not load `.env`
automatically. Either export them in your shell or use a runner that loads the
file:

```bash
set -a
. services/api/.env
set +a
```

A `.env` file is ignored by Git. Do not commit secrets.

---

## 3. API

### Configuration

| Variable | Default | Notes |
| --- | --- | --- |
| `APP_ENV` | `development` | `development`, `test` or `production` |
| `APP_HOST` | `127.0.0.1` | IP address to bind |
| `APP_PORT` | `8080` | TCP port |
| `DATABASE_URL` | unset | `postgres://` or `postgresql://`; required in production |
| `DATABASE_MAX_CONNECTIONS` | `10` | 1–100 |
| `MIGRATIONS_DIR` | `./migrations` | Directory for the `migrate` binary |
| `RUST_LOG` | `info,quira_api=debug` | `tracing-subscriber` filter |

Configuration is validated at startup. Invalid values fail the process. Debug
output redacts the database URL.

### Start without PostgreSQL

Useful for checking the HTTP layer and liveness probe:

```bash
cd services/api
cargo run
# GET /health/live is 200
# GET /health/ready is 503 with application/problem+json
# GET /api/v1/meta is 200
```

This smoke path was executed on 2026-11-24 and re-executed on 2026-11-26: live/meta 200, ready and curriculum
503, malformed UUID 400, unknown path 404, and a supplied request ID was
preserved.

The API intentionally fails startup if `DATABASE_URL` is set but unreachable. It
only starts without a database when the variable is absent in a non-production
environment.

### Start with PostgreSQL

```bash
# Terminal 1 — requires Docker/Podman
make db-up

# Terminal 2
cd services/api
export DATABASE_URL='postgres://quira:quira@127.0.0.1:5432/quira?sslmode=prefer'
cargo run --bin migrate
cargo run
```

Wait for the compose health check before migrating. The migration binary applies
all pending files and exits.

Production database URLs should use `sslmode=verify-full` (or the provider's
documented equivalent) and a least-privilege role. Local development may rely on
`prefer` because the compose database does not terminate TLS. The application
validates the URL scheme but **does not yet enforce** `sslmode`; this remains an
open pre-production requirement.

### Endpoints

```bash
curl -sS http://127.0.0.1:8080/health/live
curl -sS http://127.0.0.1:8080/health/ready
curl -sS http://127.0.0.1:8080/api/v1/meta
curl -sS http://127.0.0.1:8080/api/v1/curriculum/subjects
```

Curriculum endpoints contain no learner data. Without a configured repository
they return `503 service_unavailable` rather than an empty list. There are no
learner, response, evidence or mastery endpoints. The authentication direction
is approved (D-020), but native auth and ownership enforcement are not
implemented; no learner route may be added until they are.

### Tests and static checks

```bash
cd services/api
cargo fmt --all -- --check
CARGO_BUILD_JOBS=1 cargo check --locked --all-targets
CARGO_BUILD_JOBS=1 cargo clippy --locked --all-targets -- -D warnings
CARGO_BUILD_JOBS=1 cargo test --locked
cargo audit
```

These commands passed on 2026-11-24 and were re-run on 2026-11-26 after the
`ctutils` security update, with the same 126 non-database tests. The test run
reported 109 library tests, 8 contract-surface tests and 9 educational
edge-case tests; the gated PostgreSQL test returned early because
`TEST_DATABASE_URL` was unset. A skip is not database verification.

`cargo audit` 0.23.0 initially found RUSTSEC-2026-0385 in `ctutils 0.4.2`;
`ctutils` was updated to 0.4.4 and the declared MSRV raised to 1.87. The
follow-up scan covered 167 dependencies and reported 0 vulnerabilities. This is
a local audit, not a substitute for the CI RustSec action.

`CARGO_BUILD_JOBS=1` is recommended on the current constrained host. It is not a
requirement on a normal developer machine.

The suite includes domain unit tests, educational edge-case tests, static
migration/OpenAPI contract tests, mock-only AI harness tests and one gated
PostgreSQL test. The database test runs only when `TEST_DATABASE_URL` points at a
**disposable** database:

```bash
export TEST_DATABASE_URL='postgres://quira:quira@127.0.0.1:5432/quira_test?sslmode=prefer'
QUIRA_REQUIRE_DATABASE_TESTS=1 cargo test --locked --test postgres_contract
```

It applies migrations and inserts fixtures. Never point it at development,
staging or production data. With `QUIRA_REQUIRE_DATABASE_TESTS=1`, an unset
`TEST_DATABASE_URL` fails the test instead of skipping it. CI sets both
variables.

---

## 4. Migrations

Migration files live in `services/api/migrations/` and are named:

```text
YYYYMMDDHHMMSS_short_description.sql
```

Rules:

1. Forward-only. Never edit a migration that has been applied anywhere shared.
2. Correct with a new migration.
3. Test from an empty database **and** from the previous schema.
4. Keep each migration transactional where PostgreSQL allows it.
5. Migrations currently run inside one transaction; statements that cannot run in
   a transaction (for example `CREATE INDEX CONCURRENTLY`) require a deliberate
   runner change.
6. Do not put secrets or environment-specific values in SQL.
7. Run the migration binary as a release step before starting the API.
8. The runner stores SHA-256 checksums in `quira_migrations`; a changed applied
   file aborts the run.

The API does not auto-migrate. This is deliberate: a failed API rollout must not
silently rewrite the schema.

Phase 2 adds `20261030000200_domain_foundation.sql`: 30 tables, two views,
constraints, indexes, append-only triggers and explicit supersession chains. It
builds on the Phase 1 `app_metadata` migration. Under PGlite PostgreSQL 18.7 it
produced 166 `CHECK` constraints, 78 foreign keys, 29 unique constraints, 29
non-internal triggers and 100 indexes; all 19 invariant cases and both derived
views passed.

It has **not** been applied to a native PostgreSQL server in this environment:
`initdb` fails under PRoot with `shmget(...) Input/output error`. The repository
owner reported manually verifying the PostgreSQL database on 2026-11-27, but the
commands and outputs were not captured here. Run the gated test against native
PostgreSQL before treating the schema as production-ready.

When changing a migration before it has been applied anywhere shared, review the
SQL and rerun the gated test against a disposable database. Once applied, edit
history is forbidden; write a new migration.

Local reset (destructive):

```bash
docker compose -f infra/compose.yaml down -v
make db-up
```

---

## 5. Prototype

```bash
cd apps/web-prototype
npm ci
npm run typecheck
npm test
npm run build
npm run dev        # http://localhost:5173
```

On 2026-11-24 typecheck, 40/40 tests and the build passed. The static UI
prototype separately passed 32/32 tests:

```bash
cd apps/ui-prototype
npm ci
npm test
```

UI verification requires a preview server and Playwright Chromium:

```bash
npm run build
npm run preview    # terminal 1, port 4173
npm run verify:ui  # terminal 2
```

The browser cache was removed after the Phase 1 verification to free disk. Running
`verify:ui` again may require `npx playwright install chromium`. The prototype is
a reference; do not add production features to it.

---

## 6. Flutter

The manifest, lockfile and CI now agree on Flutter 3.44+ / Dart 3.13+. The
Flutter SDK and Android SDK are **not installed** in this environment, so none of
the commands below has been executed against the current sources.

```bash
cd apps/mobile
flutter pub get --enforce-lockfile
flutter analyze
flutter test
dart format --output=none --set-exit-if-changed lib test
flutter run --dart-define=QUIRA_API_BASE_URL=http://10.0.2.2:8080/api/v1
```

The Android runner is included under `apps/mobile/android/`; it does not need to
be regenerated. It has not been built. The application ID is the provisional
`com.quira.quira_mobile`, and release builds use debug signing
(`O-009`/D9 in [`DECISIONS.md`](DECISIONS.md)). Do not ship with that
configuration.

`10.0.2.2` is the Android emulator's host loopback. A physical device needs the
host's LAN address or a deployed API. Production builds require an HTTPS URL;
`AppConfig` rejects HTTP when `QUIRA_ENV=production`.

Local database tests use `sqflite_common_ffi`; no emulator is required for them,
but the host must provide `libsqlite3`.

Schema version 2 added cached curriculum and mastery criteria, a response outbox
with explicit states and sync cursors; version 3 added onboarding persistence;
version 4 adds cached delivery manifests, cached lesson states and
`response_outbox.step_id`. The cache is disposable; the outbox is durable. The
Flutter repository drains pending responses with the stored learner ID and
idempotency key and retains rejected/conflicting rows for explicit handling.
Format, analyze and tests pass under Flutter 3.50.1; an Android build and device
journey remain unverified.

---

## 7. Root commands

```bash
make help          # list targets
make verify        # Rust checks + prototype checks + OpenAPI JSON
make verify-all    # verify + Flutter checks; fails if Flutter is unavailable
make api-run
make api-migrate
make api-test-db   # gated native PostgreSQL contract test
make db-up
make db-down
make web-dev
make web-test
make ui-test
make mobile-test
```

If a required tool is absent, the target fails with a clear command error. Do not
weaken targets to make them pass silently.

---

## 8. Conventions

### Rust

- `rustfmt` formatting and Clippy with `-D warnings`.
- Explicit error enums; no `unwrap`/`expect` on request paths or configuration.
- Domain modules do not depend on Axum, SQL or provider SDKs.
- Constructors validate invariants; do not create invalid domain values through
  public field construction where a constructor exists.
- JSON member names are `snake_case`.
- Log with structured fields (`tracing::info!(learner_id, ...)`), never by
  concatenating sensitive values.
- SQL is parameterised. Never interpolate user input.
- Do not log full student responses, prompt bodies or credentials.
- Add an invariant test when adding an educational rule. If the rule can be
  expressed as a database constraint, add it there too.
- Never edit an applied migration; write a new one.

### Flutter/Dart

- `flutter_lints` plus the stricter rules in `analysis_options.yaml`.
- Feature-first folders; widgets do not contain educational policy.
- DTOs map `snake_case` JSON to Dart fields at the boundary.
- All user-facing strings are English for now; do not bake in a translation
  system before the first real workflow.
- Prefer platform widgets and measured performance over decorative animation.

### Prototype

- Keep changes small and reference-focused.
- Run `npm run typecheck && npm test && npm run build` after changes.
- UI verification needs a preview server.

### Documentation

- Architecture changes update `ARCHITECTURE.md` and add/amend an ADR.
- Decisions update `DECISIONS.md`; open items stay visibly open.
- Each completed stage writes an evidence record with actual commands and
  results; historical phase records remain under `docs/phases/`.
- Never claim a check ran when it did not.

### Git

The Phase 1 record predates the repository's first commit; the repository now
has commit history. Suggested message shape:
`area: imperative summary` (for example `api: add readiness probe`). Keep
migrations, contract changes and their consumers in one commit.

---

## 9. CI

`.github/workflows/ci.yml` defines:

| Job | Checks |
| --- | --- |
| `rust` | pinned Rust 1.100.0; fmt, check, Clippy, migrations against PostgreSQL 17, tests with `QUIRA_REQUIRE_DATABASE_TESTS=1`, RustSec audit |
| `prototype` | `npm ci`, typecheck, tests, production build, `npm audit` |
| `ui-prototype` | `npm ci`, static UI tests, `npm audit` |
| `flutter` | pinned Flutter 3.50.1; lockfile fetch, format check, analyze, test, debug APK build |
| `contracts` | JSON validation, OpenAPI/Cargo version agreement, unique operation IDs |
| `operations` | shell syntax, ordered forward-only migration set, no destructive database statements |

CI is authored but was **not executed** in this environment. The PostgreSQL
service configuration and the `QUIRA_REQUIRE_DATABASE_TESTS=1` guard are present,
but no workflow run has passed. The Flutter job has been run locally but not on
GitHub. Stage 1 remains incomplete until CI runs and its results are recorded.

---

## 10. Definition of done for a stage

A stage (or historical phase record) is complete only when:

- Its deliverables are implemented, not only documented.
- Relevant checks have run and their actual results are recorded.
- New decisions are recorded; unresolved items remain unresolved.
- Limitations and environment gaps are stated.
- The next phase is not started without approval.
- Existing tested behaviour (including the prototype) has not regressed without
  an explicit decision.

---

## 11. Troubleshooting

| Symptom | Likely cause | Action |
| --- | --- | --- |
| `cargo` build runs out of disk | Heavy dependency graph | Use `CARGO_BUILD_JOBS=1`, remove `target/` when safe, avoid reintroducing SQLx macros |
| API exits asking for `DATABASE_URL` | `APP_ENV=production` without a URL | Set `DATABASE_URL` or use development |
| API exits on database connection | PostgreSQL not running or URL wrong | `make db-up`; check the health check and credentials |
| `/health/ready` returns 503 | No database configured or unreachable | Expected when running without PostgreSQL |
| Migration checksum mismatch | An applied migration file was edited | Restore the original; write a new corrective migration |
| Live PostgreSQL test says “ok” but did nothing | `TEST_DATABASE_URL` is unset | Set it to a disposable database; set `QUIRA_REQUIRE_DATABASE_TESTS=1` to turn the skip into a failure |
| Native `initdb` fails with `shmget ... Input/output error` | PRoot does not provide the required SysV shared memory | Use a normal host/container or CI PostgreSQL service; PGlite execution is not a substitute for the native gate |
| Flutter command not found | SDK absent or not on `PATH` | Install Flutter and add `flutter/bin` to `PATH` |
| Android cannot reach local API | Wrong host | Use `10.0.2.2` from the emulator; LAN IP from a device |
| Prototype UI check cannot launch Chromium | Browser cache removed | `npx playwright install chromium` |
| Port already in use | Another dev server | Change `APP_PORT`/preview port; do not kill unknown processes |
