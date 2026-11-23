# Quira API

The Rust backend monolith. Axum and Tokio provide HTTP; PostgreSQL is the system
of record; AI providers will sit behind adapters in later stages.

**Current scope (Phase 2 baseline):** the educational domain, a 29-table
PostgreSQL schema, a read-only curriculum API and an explicit curriculum
repository. No learner, response, evidence, diagnosis, intervention or mastery
endpoints exist yet. The service was not built or run in Stage 0; current status
is authoritative in the repository [`README.md`](../../README.md).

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
still `0.2.0`; the version mismatch is recorded in the repository README and must
be reconciled in Stage 1.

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
foundation: 29 tables, two views, constraints, indexes and append-only triggers.
Neither migration has been executed in the current environment because
PostgreSQL and Docker are unavailable.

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

Application workflows and a real AI adapter path are not implemented. The
existing AI modules are a deferred, undeclared design spike; see Stage 5.
Do not create empty module trees in advance.

## Verification

Results reported on 2026-10-30. They were **not re-executed in Stage 0** (no
Rust, PostgreSQL or Flutter toolchain was installed).

| Check | Historical result |
| --- | --- |
| `cargo fmt --all -- --check` | Reported passed |
| `cargo check --all-targets` | Reported passed |
| `cargo clippy --all-targets -- -D warnings` | Reported passed |
| `cargo test --all-targets` | Reported: 83 library, 6 contract, 9 edge-case tests passed |
| Live PostgreSQL test | **Skipped** (`TEST_DATABASE_URL` unset) |
| Migration against live PostgreSQL | **Not run** |
| Flutter/Dart checks | **Not run** (SDK absent) |

The historical test counts are not currently verified; other documents have
stated 93 library tests, and static inspection counts 94 test attributes in
declared modules.

## Limitations

- No database integration test has executed against a live server.
- No authentication, authorization, CORS or rate limiting.
- No learner, response, evidence, diagnosis, intervention or mastery HTTP
  endpoints; learner data is blocked on the authentication decision.
- No integrated AI path: `adapter.rs`, `experiment.rs` and `orchestration.rs`
  are an undeclared design spike; there is no live provider, harness run or trace
  store. AI is deferred to Stage 5.
- No response/evidence mastery persistence adapter; curriculum reads only.
- The readiness failure is logged by `tower-http` as an error even though it is
  an expected state during local startup; observability tuning is deferred.
- TLS is compiled in, but a verified production connection has not been tested.
- Production TLS is a deployment requirement, not yet enforced by
  `DATABASE_URL` validation: the application checks the URL scheme but not the
  `sslmode` value.
