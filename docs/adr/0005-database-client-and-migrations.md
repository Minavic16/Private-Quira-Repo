# ADR 0005 — Database client and migration strategy

- **Status:** Accepted
- **Date:** 2026-10-30
- **Deciders:** Quira engineering

## Context

Phase 1 needed a PostgreSQL client that builds within a constrained host
environment (roughly 1 GB free disk, ARM64 Linux). The first attempt used SQLx
with compile-time macros; dependency compilation exhausted the filesystem before
the project built.

The system also needs predictable schema evolution: migrations must not run
implicitly when an API process starts, and edited history must be detectable.

## Decision

### Client

Use:

- `tokio-postgres` for explicit, parameterised SQL.
- `deadpool-postgres` for pooling.
- `tokio-postgres-rustls` with rustls, ring and webpki roots for TLS.
- No ORM and no compile-time query macros in Phase 1.

The API fails startup if a configured database is unreachable. Readiness probes
the pool per request.

### Migrations

- Ordered `.sql` files in `services/api/migrations/`.
- A separate `migrate` binary applies them; the API never auto-migrates.
- The runner takes a PostgreSQL advisory lock for the duration of the run.
- Applied versions and SHA-256 checksums are stored in `quira_migrations`.
- An applied file whose checksum changes aborts the run.
- Migrations are forward-only and immutable after application.
- Deployment order: migrate, then roll out the API.

## Consequences

**Positive**

- Build stays within host limits and is faster than the macro-heavy path.
- SQL is explicit and inspectable.
- Schema changes are deliberate operational steps.
- Concurrent migration runners serialise safely.
- Edited history is caught.

**Negative**

- No compile-time SQL type checking. Repository integration tests against real
  PostgreSQL are mandatory from Phase 2.
- Manual row mapping is required.
- The custom runner is less feature-rich than a mature migration framework.

**Mitigations**

- Keep SQL small, parameterised and covered by integration tests.
- Add typed mapping helpers only where they reduce repetition.
- Treat the migration runner as production code with tests and review.

## Alternatives considered

1. **SQLx (compile-time checked).** Deferred because of the Phase 1 build
   failure and disk constraint. Could be reconsidered on a normal host, but
   switching would require a deliberate migration of the tooling.
2. **Diesel/SeaORM.** Rejected: ORM complexity and less transparent SQL.
3. **Auto-migrate on API startup.** Rejected: rollout failures could leave the
   schema in an unexpected state and concurrent instances could race.
4. **External migration tool (Flyway, Atlas).** Rejected for now: another runtime
   and operational dependency for a small, well-understood migration set.
