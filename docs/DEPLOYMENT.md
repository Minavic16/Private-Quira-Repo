# Quira — Deployment Guide

**Status:** historical Phase 2 reference for deploying the current foundation. No
production deployment has been performed. The platform is not selected (O-007).
The Phase 2 domain migration has been executed under PGlite PostgreSQL 18.7 but
not against a native PostgreSQL server. Current implementation status is
authoritative in [`README.md`](../README.md); stage sequencing is in
[`ROADMAP.md`](../ROADMAP.md).

This guide describes the minimum honest deployment path for the current API. It
does not claim that backups, monitoring, autoscaling or disaster recovery exist.

---

## 1. Artefacts

Build release binaries on a Linux host matching the target architecture:

```bash
cd services/api
cargo build --release --bins
```

Artefacts:

- `target/release/quira-api` — the HTTP service.
- `target/release/migrate` — the explicit migration command.

Migrations are read from `MIGRATIONS_DIR` at runtime by the `migrate` binary.
Ship the `migrations/` directory with the release artefact, or bake it into the
image at a known path. The API binary does not read migrations.

There is no container image in Phase 2. A minimal image can be introduced later;
the build environment currently lacks Docker.

---

## 2. Required configuration

| Variable | Production requirement |
| --- | --- |
| `APP_ENV` | `production` |
| `APP_HOST` | `0.0.0.0` behind the platform proxy, or the private interface |
| `APP_PORT` | Port exposed to the proxy |
| `DATABASE_URL` | Required; TLS with `sslmode=verify-full` (or provider equivalent) |
| `DATABASE_MAX_CONNECTIONS` | Sized to the database plan and instance count |
| `MIGRATIONS_DIR` | Absolute path to the shipped migrations |
| `RUST_LOG` | `info` (avoid debug logging of student content in production) |

Secrets belong in the platform secret store, injected at runtime. Never bake them
into an image or commit a `.env` file.

`APP_ENV=production` currently requires a `DATABASE_URL`, but does not enforce
TLS options. This is a known gap; set `sslmode=verify-full` explicitly and add
enforcement before accepting student data.

---

## 3. Database

1. Provision PostgreSQL 17 (or a supported managed equivalent) with automated
   backups and point-in-time recovery.
2. Create a dedicated database and a least-privilege application role. The
   migration role may differ from the runtime role.
3. Require TLS. Verify the certificate chain and hostname.
4. Restrict network access to the API deployment and operators.
5. Confirm the provider's connection limits before setting
   `DATABASE_MAX_CONNECTIONS`. Multiple API replicas multiply the pool size.

Do not reuse the local compose credentials.

---

## 4. Release sequence

```text
build binaries
  → run migration binary (one instance, advisory lock)
  → verify exit code and migration log
  → roll out API instances
  → wait for /health/ready = 200
  → shift traffic
```

Rules:

- Migrations run **before** the new API version.
- Run exactly one migration process per release, even though the advisory lock
  makes concurrent runs safe.
- A failed migration aborts the release. Do not start the API against a
  half-migrated schema.
- Migrations are forward-only. A rollback is a new corrective migration, not an
  edited file.
- The API can be rolled back independently only if the previous version remains
  compatible with the new schema. Design additive migrations accordingly.

---

## 5. Health checks and shutdown

- Liveness: `GET /health/live` — process can serve HTTP. Do not use it to judge
  database health.
- Readiness: `GET /health/ready` — database ping succeeds. Remove the instance
  from traffic on 503.
- Startup probe: allow enough time for the pool to establish; the API currently
  fails startup if a configured database is unreachable.
- Shutdown: send `SIGTERM` and allow in-flight requests to finish. The process
  handles Ctrl+C and SIGTERM gracefully.

---

## 6. TLS and proxy

Terminate public TLS at the platform load balancer or run the API behind a
reverse proxy. Requirements:

- HTTPS only; redirect or reject plaintext.
- Preserve or generate `x-request-id`.
- Set request body limits at the proxy.
- Do not log request bodies containing learner responses.
- Keep database TLS independent of public TLS.

CORS is not configured because no browser client consumes the API. Add an
explicit allowlist before a web client is introduced.

---

## 7. Observability

Current:

- Structured logs with request IDs (pretty locally, JSON when
  `APP_ENV=production`).
- Health endpoints.
- Database errors logged with detail, returned without it.

Minimum production wiring still required:

- Log aggregation with retention.
- Alerts on readiness failure, error rate and latency.
- Metrics for request rate, errors, duration, pool saturation, AI cost/latency
  (when AI exists).
- Audit storage for consequential educational decisions (append-only schema
  exists from Phase 2; the workflow is Stage 3+).

Do not enable verbose SQL or body logging in production.

---

## 8. Security checklist before any public deployment

- [ ] Authentication and authorization implemented; no learner endpoint public.
- [ ] `sslmode=verify-full` enforced and tested.
- [ ] Secrets in a secret store, rotated.
- [ ] Least-privilege database roles.
- [ ] Rate limiting and request size limits at the proxy/API.
- [ ] CORS allowlist if a browser client exists.
- [ ] Backups and a restore rehearsal completed.
- [ ] Log retention and student-data retention approved.
- [ ] Dependency and container vulnerability scanning.
- [ ] Incident response and rollback procedure documented.

Phase 2 satisfies none of the unchecked items that require production
infrastructure; they are future work. The Phase 2 migration adds the domain
schema but has not been run in this environment.

---

## 9. What is deliberately absent

- Kubernetes, service mesh or autoscaling configuration.
- Infrastructure-as-code for a specific cloud.
- Container images and registry pipeline.
- CDN or object-storage provisioning.
- Blue/green or canary automation.
- Multi-region failover.

These are added only when a platform is selected and a measured need exists.
