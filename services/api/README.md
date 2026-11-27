# Quira API

The Rust backend monolith. Axum and Tokio provide HTTP; PostgreSQL is the system
of record; AI providers will sit behind adapters in later stages.

**Current scope (Stage 1 partial baseline):** the educational domain, a 30-table
PostgreSQL schema, a read-only curriculum API and an explicit curriculum
repository. No learner, response, evidence, diagnosis, intervention or mastery
endpoints exist yet. Format, check, Clippy, tests, `cargo audit` and a
no-database HTTP smoke test passed locally on 2026-11-24 to 2026-11-26. Current
status is authoritative in the repository [`README.md`](../../README.md).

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
| any | unknown | `404 application/problem+json` |

Curriculum routes fail closed with `503 service_unavailable` when no repository
is configured. They contain no learner data.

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

The initial migration creates only `app_metadata`. Phase 2 adds the domain
foundation: 30 tables, two views, constraints, indexes and append-only triggers.
Both migrations were applied under PGlite PostgreSQL 18.7 on 2026-11-24 (166
checks, 78 foreign keys, 29 triggers, 100 indexes, 2 views). They have **not**
been applied to a native PostgreSQL server in the current environment, so the
gated `postgres_contract` test remains unexecuted.

## Structure

```text
src/
  bin/migrate.rs       explicit migration command
  config.rs            environment parsing and redaction
  db/mod.rs            TLS pool, ping, checksummed migration runner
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
  http/router.rs       router, middleware and endpoint tests
  repository/          curriculum port and PostgreSQL adapter
  state.rs             shared application state
  telemetry.rs         tracing setup
  lib.rs               library surface for tests and future consumers
  main.rs              process startup and graceful shutdown
```

Application workflows and a real AI adapter path are not implemented. The AI
modules are a deferred design spike that now compiles and passes mock-only tests;
there is no HTTP path, durable store or provider. See Stage 5. Do not create empty
module trees in advance.

## Verification

Executed on 2026-11-24 and re-verified on 2026-11-26 with Rust 1.100.0:

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo check --locked --all-targets` | Passed |
| `cargo clippy --locked --all-targets -- -D warnings` | Passed |
| `cargo test --locked` | 109 library + 8 contract-surface + 9 edge-case tests passed |
| `cargo audit` | 0 vulnerabilities across 167 dependencies after updating `ctutils` 0.4.2 → 0.4.4 (RUSTSEC-2026-0385) |
| Live PostgreSQL test | **Returned early** (`TEST_DATABASE_URL` unset); not verification |
| Database-skip guard | With `QUIRA_REQUIRE_DATABASE_TESTS=1` and no URL, the test failed as intended |
| Migration against native PostgreSQL | **Automated run not executed**; PGlite execution only. Owner reported a manual PostgreSQL check on 2026-11-27; commands/outputs not captured |
| Flutter/Dart checks | **Not run** (SDK absent) |
| API process smoke test | **Passed without a database:** live/meta 200, ready/curriculum 503, malformed UUID 400, unknown 404, request ID preserved |

## Limitations

- No automated database integration test has executed against a native
  PostgreSQL server. The owner reported a manual check on 2026-11-27; its exact
  commands and outputs are not captured in the repository.
- No authentication, authorization, CORS or rate limiting.
- No learner, response, evidence, diagnosis, intervention or mastery HTTP
  endpoints; learner data is blocked on the authentication decision.
- No integrated AI path: `adapter.rs`, `experiment.rs` and `orchestration.rs`
  compile and are mock-tested, but there is no live provider, harness run or
  durable trace store. AI is deferred to Stage 5.
- No response/evidence mastery persistence adapter; curriculum reads only.
- The readiness failure is logged by `tower-http` as an error even though it is
  an expected state during local startup; observability tuning is deferred.
- TLS is compiled in, but a verified production connection has not been tested.
- Production TLS is a deployment requirement, not yet enforced by
  `DATABASE_URL` validation: the application checks the URL scheme but not the
  `sslmode` value.
