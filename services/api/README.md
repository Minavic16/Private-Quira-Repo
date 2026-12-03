# Quira API

The Rust backend monolith. Axum and Tokio provide HTTP; PostgreSQL is the system
of record; AI providers will sit behind adapters in later stages.

**Current scope (synthetic production candidate):** the educational domain, a
56-table PostgreSQL schema with five forward migrations, curriculum reads, native
authentication, learner content delivery, the guided Learning Engine and the
staff Content Engine workflow. Format, check, Clippy, the full test suite and the
gated PostgreSQL suites passed locally on 2026-12-03. Production content, live AI,
password-reset delivery and deployment remain blocked. Current status is
authoritative in the repository [`README.md`](../../README.md).

## Endpoints

| Method | Path | Result |
| --- | --- | --- |
| GET | `/health/live` | `200 application/json` liveness |
| GET | `/health/ready` | `200` when the database responds; otherwise `503 application/problem+json` |
| GET | `/api/v1/meta` | `200 application/json` service and API version |
| GET | `/api/v1/curriculum/subjects` | Current subjects |
| GET | `/api/v1/curriculum/subjects/{subject_id}` | Subject and topics |
| GET | `/api/v1/curriculum/topics/{topic_id}` | Topic and objectives |
| GET | `/api/v1/curriculum/objectives/{objective_id}` | Objective, prerequisites, mastery criteria and external mappings |
| GET | `/api/v1/curriculum/competencies` | Competencies |
| POST | `/api/v1/auth/guest` | Create an opaque guest bearer session |
| POST | `/api/v1/auth/register` | Register an account (generic accepted response) |
| POST | `/api/v1/auth/sign-in` | Sign in and create a bearer session |
| POST | `/api/v1/auth/sign-out` | Revoke the current session |
| GET | `/api/v1/auth/session` | Current session and learner identity |
| GET | `/api/v1/auth/sessions` | List the account's active sessions |
| DELETE | `/api/v1/auth/sessions/{session_id}` | Revoke another session |
| POST | `/api/v1/auth/guest/convert` | Convert the current guest to an account |
| POST | `/api/v1/auth/password/forgot` | Request password recovery (generic) |
| POST | `/api/v1/auth/password/reset` | Reset the password with a one-time token |
| GET | `/api/v1/content/delivery` | Pinned published content for the learner |
| POST | `/api/v1/learning/sessions` | Start a guided lesson session |
| GET | `/api/v1/learning/sessions/{session_id}` | Session state |
| POST | `/api/v1/learning/sessions/{session_id}/baseline` | Record the bounded baseline |
| GET | `/api/v1/learning/sessions/{session_id}/next` | Next instructional step |
| POST | `/api/v1/learning/sessions/{session_id}/responses` | Submit a response idempotently |
| POST | `/api/v1/learning/sessions/{session_id}/steps/{step_id}/complete` | Complete an instructional step |
| POST | `/api/v1/learning/sessions/{session_id}/pause` | Pause |
| POST | `/api/v1/learning/sessions/{session_id}/resume` | Resume |
| POST | `/api/v1/learning/sessions/{session_id}/complete` | Complete the session |
| GET | `/api/v1/learning/progress` | Evidence-based progress summary |
| GET | `/api/v1/staff/content/packages` | List staff content packages |
| POST | `/api/v1/staff/content/packages` | Ingest and validate a package |
| GET | `/api/v1/staff/content/packages/{package_id}/versions/{version}` | Package detail |
| POST | `/api/v1/staff/content/packages/{package_id}/versions/{version}/approve` | Approve |
| POST | `/api/v1/staff/content/packages/{package_id}/versions/{version}/release` | Release |
| POST | `/api/v1/staff/content/packages/{package_id}/versions/{version}/deprecate` | Deprecate |
| any | unknown | `404 application/problem+json` |

Curriculum routes fail closed with `503 service_unavailable` when no repository
is configured. They contain no learner data. All learner and staff routes require
`Authorization: Bearer <session token>`; the learner ID is derived from the
session. Staff publishing currently requires the `administrator` role. Learner
schemas omit answer keys. The complete OpenAPI surface is
[`contracts/openapi/quira.v1.json`](../../contracts/openapi/quira.v1.json).

```text
GET /health/live   200  {"status":"ok","service":"quira-api","version":"0.3.0"}
GET /health/ready  503  {"type":"about:blank","title":"Service unavailable",...,"code":"service_unavailable"}
GET /api/v1/meta   200  {"service":"quira-api","version":"0.3.0","api_version":"v1"}
GET /api/v1/nope   404  {"type":"about:blank","title":"Not found",...,"code":"not_found"}
```

The runtime version comes from `Cargo.toml` (`0.3.0`). The OpenAPI document is
also `0.3.0`, and a contract test asserts equality.

Every response carries `x-request-id`. A caller-supplied ID is preserved;
otherwise a UUID is generated. The ID is also used in logs and traces.

## Configuration

Copy `.env.example` and export the values; the API does not load `.env` itself.

| Variable | Default | Notes |
| --- | --- | --- |
| `APP_ENV` | `development` | `development`, `test`, `production` |
| `APP_HOST` | `127.0.0.1` | IP address |
| `APP_PORT` | `8080` | TCP port |
| `DATABASE_URL` | unset | Required in production; `postgres://` or `postgresql://` |
| `DATABASE_MAX_CONNECTIONS` | `10` | 1–100 |
| `MIGRATIONS_DIR` | `./migrations` | Used by the migrate binary |
| `RUST_LOG` | `info,quira_api=debug` | Log filter |

Debug output redacts the database URL. Invalid values fail startup.

## Run

```bash
# HTTP only; readiness stays 503
cargo run

# With PostgreSQL
export DATABASE_URL='postgres://quira:quira@127.0.0.1:5432/quira?sslmode=prefer'
cargo run --bin migrate
cargo run
```

Production database connections must use TLS verification. Local compose does
not terminate TLS, so `sslmode=prefer` is appropriate only for development.

## Migrations

```bash
cargo run --bin migrate
```

- Ordered SQL in `migrations/`.
- Applied in one transaction under a PostgreSQL advisory lock.
- SHA-256 checksums recorded in `quira_migrations`.
- An edited applied migration aborts the run.
- The API never auto-migrates.

Five forward migrations create the foundation, domain schema, Content Engine,
authentication and Learning Engine runtime. The current schema has 56 base
tables and 2 views, with 271 `CHECK` constraints, 114 foreign keys, 40 unique
constraints, 58 non-internal triggers and 157 indexes. All five were applied to
a disposable native PostgreSQL 18.2 cluster on 2026-12-02/03, and the gated
`postgres_contract`, `content_postgres`, `auth_postgres` and `learning_postgres`
suites passed. A backup and empty-database restore rehearsal also passed.

## Structure

```text
src/
  bin/migrate.rs       explicit migration command
  bin/quira-content.rs operator Content Engine CLI
  config.rs            environment parsing and redaction
  db/mod.rs            TLS pool, ping, checksummed migration runner
  auth/                sessions, passwords, recovery, rate limits, repositories
  content/             package contract, validation, lifecycle and memory adapter
  learning/            guided runtime, feedback, baseline and progress
  ai/governance.rs     fail-closed execution policy and redaction
  domain/              educational types, invariants and contracts
    assessment.rs      questions, versions, criteria, sessions
    audit.rs           audit events and status transitions
    contracts.rs       versioned inputs and provenance envelopes
    curriculum.rs      subjects, topics, objectives, competencies, CDG refs
    diagnosis.rs       hypotheses and findings
    dimension.rs       shared mastery-dimension vocabulary
    evidence.rs        evidence records, classifications and summaries
    ids.rs             UUIDv7 IDs and idempotency keys
    interpretation.rs  immutable response interpretations
    intervention.rs    intervention lifecycle
    learning.rs        learning-session lifecycle
    mastery.rs         criteria and conservative evaluator
    provenance.rs      origin, validation and confidence
    response.rs        response lifecycle
    time.rs            RFC 3339 UTC validation
  error.rs             RFC 9457 Problem Details
  http/health.rs       liveness and readiness
  http/meta.rs         service metadata
  http/curriculum.rs   read-only curriculum handlers
  http/auth.rs         guest, account, session and recovery routes
  http/learning.rs     bearer-authenticated delivery and lesson routes
  http/staff.rs        bearer + administrator content workflow
  http/router.rs       router, middleware and endpoint tests
  repository/          curriculum, content, auth and learning PostgreSQL adapters
  state.rs             shared application state
  telemetry.rs         tracing setup
  lib.rs               library surface for tests and future consumers
  main.rs              process startup and graceful shutdown
```

Authentication, learner writes, staff publishing and the guided lesson workflow
are implemented. The AI modules remain a deferred design spike: governance fails
closed and only mock/synthetic execution is allowed while O-006 is open; there is
no HTTP AI path, durable experiment store or live provider. See Stage 5.

## Verification

Executed on 2026-12-03 with Rust 1.100.0 and native PostgreSQL 18.2:

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo check --locked --all-targets` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed |
| `cargo test --locked` | 160 library + 38 integration tests passed; 0 failed |
| Gated PostgreSQL suites | `postgres_contract`, `content_postgres`, `auth_postgres`, `learning_postgres` passed with `QUIRA_REQUIRE_DATABASE_TESTS=1` |
| Backup / restore rehearsal | Passed: 5 migrations, 56 tables, 2 views reproduced |
| `cargo audit` | 0 vulnerabilities across 167 dependencies after updating `ctutils` 0.4.2 → 0.4.4 (RUSTSEC-2026-0385) |
| API process smoke test | Passed without a database: live/meta 200, ready/curriculum 503, malformed UUID 400, unknown 404, request ID preserved |

## Limitations

- No production database has been migrated; the native evidence is from a
  disposable cluster.
- Password-reset email delivery is not configured; recovery stores a hashed
  token but fails closed on delivery.
- CORS is not configured because no browser client consumes the API.
- No live AI path: governance fails closed; there is no provider, harness run or
  durable trace store. AI is deferred to Stage 5.
- The full mastery-evaluation workflow and licensed production content are not
  implemented.
- The readiness failure is logged by `tower-http` as an error even though it is
  an expected state during local startup; observability tuning is deferred.
- TLS is compiled in, but a verified production connection has not been tested.
- Production TLS is a deployment requirement, not yet enforced by
  `DATABASE_URL` validation: the application checks the URL scheme but not the
  `sslmode` value.
