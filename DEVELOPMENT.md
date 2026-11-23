# Quira — Development Guide

**Status:** development guide for the current foundation. Last reviewed
2026-11-19. Current implementation status is authoritative in
[`README.md`](README.md). Commands in this guide describe intended usage; Stage 0
did not execute them.

This guide covers local setup, commands and conventions. Architecture is in
[`ARCHITECTURE.md`](ARCHITECTURE.md); product requirements are in
[`PROJECT_CONTEXT.md`](PROJECT_CONTEXT.md); the domain model is in
[`docs/domain/`](docs/domain/).

---

## 1. Toolchain

| Tool | Version recorded in Phase 2 | Current Stage 0 environment |
| --- | --- | --- |
| Rust | 1.99.0 | **Not installed** |
| Cargo | 1.99.0 | **Not installed** |
| rustfmt | 1.10.0 | **Not installed** |
| Clippy | 0.1.99 | **Not installed** |
| Node.js | 24.18.0 | **Not installed** |
| npm | 11.20.0 | **Not installed** |
| Make | 4.3 | Available |
| Flutter | 3.27+ declared; lockfile requires 3.44+ | **Not installed** |
| Dart | 3.6+ declared; lockfile requires 3.13+ | **Not installed** |
| PostgreSQL | 17 recommended | **Not installed** |
| Docker / Podman | Any recent | **Not installed** |
| `sqlite3` CLI | Optional | **Not installed** |
| Python | 3.13.13 | Available |
| Git | 2.43.0 | Available |

Do not report Flutter, database, container, Rust or Node checks as passed unless
the tools are actually present. The Phase 2 record lists what was reported at the
time; Stage 0 re-ran none of it.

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
learner, response, evidence or mastery endpoints until authentication is
approved.

### Tests and static checks

```bash
cd services/api
cargo fmt --all -- --check
CARGO_BUILD_JOBS=1 cargo check --all-targets
CARGO_BUILD_JOBS=1 cargo clippy --all-targets -- -D warnings
CARGO_BUILD_JOBS=1 cargo test --all-targets
```

`CARGO_BUILD_JOBS=1` is recommended on the current constrained host. It is not a
requirement on a normal developer machine.

The suite includes domain unit tests, educational edge-case tests, static
migration/OpenAPI contract tests and one gated PostgreSQL test. The database test
runs only when `TEST_DATABASE_URL` points at a **disposable** database:

```bash
export TEST_DATABASE_URL='postgres://quira:quira@127.0.0.1:5432/quira_test?sslmode=prefer'
cargo test --test postgres_contract
```

It applies migrations and inserts fixtures. Never point it at development,
staging or production data. Without the variable it reports pass by skipping; that
is not evidence that the SQL executed.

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

Phase 2 adds `20261030000200_domain_foundation.sql`: 29 tables, two views,
constraints, indexes, append-only triggers and explicit supersession chains. It
builds on the Phase 1 `app_metadata` migration. It has **not been executed**
against PostgreSQL in this environment.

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
npm run typecheck
npm test
npm run build
npm run dev        # http://localhost:5173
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

The manifest declares Flutter 3.27+ / Dart 3.6+, but `pubspec.lock` currently
requires Flutter 3.44+ / Dart 3.13+. Align them in Stage 1 before treating this
as a supported setup. The Android SDK is also required.

```bash
cd apps/mobile
flutter pub get
flutter analyze
flutter test
dart format --output=none --set-exit-if-changed lib test
flutter run --dart-define=QUIRA_API_BASE_URL=http://10.0.2.2:8080/api/v1
```

The Android runner is included under `apps/mobile/android/`; it does not need to
be regenerated. It has not been built in Stage 0. The application ID is the
provisional `com.quira.quira_mobile`, and release builds use debug signing
(`O-009`/D9 in [`DECISIONS.md`](DECISIONS.md)). Do not ship with that
configuration.

`10.0.2.2` is the Android emulator's host loopback. A physical device needs the
host's LAN address or a deployed API. Production builds require an HTTPS URL;
`AppConfig` rejects HTTP when `QUIRA_ENV=production`.

Local database tests use `sqflite_common_ffi`; no emulator is required for them,
but the host must provide `libsqlite3`.

Schema version 2 added cached curriculum and mastery criteria, a response outbox
with explicit states and sync cursors; schema version 3 adds onboarding
persistence. The cache is disposable; the outbox is durable. There is no sync
engine. The Dart schema and tests are authored but **unverified** because the
Flutter SDK is absent.

---

## 7. Root commands

```bash
make help          # list targets
make verify        # Rust checks + prototype checks (Flutter not included)
make verify-all    # verify + Flutter checks; fails if Flutter is unavailable
make api-run
make api-migrate
make db-up
make db-down
make web-dev
make web-test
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
| `rust` | `cargo fmt --check`, `cargo check`, `cargo clippy -D warnings`, `cargo test` |
| `prototype` | `npm ci`, typecheck, tests, production build |
| `flutter` | `flutter pub get`, analyze, test, format check |
| `contracts` | JSON validation of `contracts/openapi/quira.v1.json` |

CI is authored but was **not executed** in this environment. The Flutter job is
unverified: it may fail on formatting or analysis until the SDK has run against
these sources. The Android runner is not needed for widget/unit tests, but it is
required for an installable app. The gated PostgreSQL test needs a service
container and `TEST_DATABASE_URL`; that CI configuration, a static UI prototype
job and dependency/security scanning are not yet added (O-008/D7). They are
Stage 1 work.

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
| Live PostgreSQL test says “ok” but did nothing | `TEST_DATABASE_URL` is unset | Set it to a disposable database; check the test output announces the skip |
| Flutter command not found | SDK absent or not on `PATH` | Install Flutter and add `flutter/bin` to `PATH` |
| Android cannot reach local API | Wrong host | Use `10.0.2.2` from the emulator; LAN IP from a device |
| Prototype UI check cannot launch Chromium | Browser cache removed | `npx playwright install chromium` |
| Port already in use | Another dev server | Change `APP_PORT`/preview port; do not kill unknown processes |
