# Quira — Deployment, Backup and Recovery Guide

**Status:** provider-neutral reference for the 0.3.0 codebase. **No production
deployment exists.** The deployment platform, hosting, operational ownership,
RPO/RTO and backup storage are not selected (D10/O-007). The API now implements
native authentication, the Content Engine and the Learning Engine, but
production content (D6/O-010), live AI (O-006), password-reset delivery and
Android release identity (D9/O-009) remain owner-blocked.

Current implementation status is authoritative in [`README.md`](../README.md),
stage sequencing is in [`ROADMAP.md`](../ROADMAP.md), and executed evidence is in
[`docs/ENGINEERING_STATUS.md`](ENGINEERING_STATUS.md). This guide does not claim
that staging, monitoring, high availability or disaster recovery exist.

---

## 1. Artefacts

Build release binaries on a Linux host matching the target architecture:

```bash
cd services/api
cargo build --release --locked --bins
```

Ship:

- `target/release/quira-api` — the HTTP service.
- `target/release/migrate` — the explicit migration command.
- `target/release/quira-content` — the operator CLI; not needed on every API
  instance.
- `services/api/migrations/` — forward-only SQL. The API binary does not read
  migrations; only `migrate` does.

Configuration templates live in [`deploy/`](../deploy):

- [`quira-api.env.example`](../deploy/quira-api.env.example)
- [`quira-api.service`](../deploy/quira-api.service)

The systemd unit is a reference for a single supervised instance. It is not
evidence that a host, service account, secret store or load balancer exists.

---

## 2. Required configuration

| Variable | Production requirement |
| --- | --- |
| `APP_ENV` | `production` |
| `APP_HOST` | `0.0.0.0` behind the platform proxy, or the private interface |
| `APP_PORT` | Port exposed to the proxy |
| `DATABASE_URL` | Required; TLS with `sslmode=verify-full` (or provider equivalent) |
| `DATABASE_MAX_CONNECTIONS` | Sized to the database plan and instance count; 1–100 |
| `MIGRATIONS_DIR` | Absolute path to the shipped migrations |
| `RUST_LOG` | `info`; never enable verbose SQL or body logging in production |

Secrets belong in the platform secret store, injected at runtime. Never bake them
into an image, a unit file or a committed `.env`.

`APP_ENV=production` requires `DATABASE_URL` but does **not** currently enforce
TLS options. Set `sslmode=verify-full` explicitly and add enforcement before
accepting learner data.

Authentication currently uses production Argon2id parameters and the default
session/rate-limit policy compiled into the binary. Password recovery has no
email transport wired: the API stores the hashed reset token and logs delivery
failure without revealing account existence. Recovery is therefore **not usable**
until an owner-approved delivery mechanism is configured.

---

## 3. Database

1. Provision PostgreSQL 17 or later, or a supported managed equivalent, with
   automated backups and point-in-time recovery.
2. Create a dedicated database and a least-privilege runtime role. Keep the
   migration role separate from the runtime role where the provider supports it.
3. Require TLS and verify the certificate chain and hostname.
4. Restrict network access to the API deployment and operators.
5. Confirm the provider's connection limits before setting
   `DATABASE_MAX_CONNECTIONS`. Multiple API replicas multiply the pool size.
6. Never reuse the local compose credentials from
   [`infra/compose.yaml`](../infra/compose.yaml).

The schema is created and checked by `migrate`; see
[`docs/MIGRATION_INTEGRITY.md`](MIGRATION_INTEGRITY.md) before applying it to a
database that already contains the historical foundation migration. Never edit
an applied migration or recreate an existing learner database.

---

## 4. Release sequence

```text
verify backup / restore rehearsal
  → build release binaries
  → run migrate once (advisory lock, forward-only)
  → verify exit code and migration log
  → roll out API instances
  → wait for /health/ready = 200
  → shift traffic
  → observe errors, latency and database saturation
```

Rules:

- Migrations run **before** the new API version.
- Run exactly one migration process per release, even though the advisory lock
  makes concurrent runs safe.
- A failed migration aborts the release. Do not start the API against a
  half-migrated schema.
- Rollback is a new corrective migration, not an edited file. The API can be
  rolled back independently only while the previous version remains compatible
  with the new schema; keep migrations additive.
- Never restore a backup over a live database. Restore into a fresh database,
  verify it, then switch traffic under an approved incident procedure.

---

## 5. Backup

[`scripts/backup-postgres.sh`](../scripts/backup-postgres.sh) creates a custom
format `pg_dump`, a SHA-256 sidecar and applies local retention:

```bash
export DATABASE_URL='postgres://backup_role@db.internal.example/quira?sslmode=verify-full'
scripts/backup-postgres.sh --output-dir /var/backups/quira --retention-days 14
```

Operational requirements:

- Run on a schedule from the platform scheduler or a supervised timer, not from
  an API request.
- Encrypt backups at rest and in transit; the script deliberately does not choose
  an encryption product.
- Ship copies off the database host to access-controlled storage.
- Keep a retention window that satisfies the owner-approved policy. The default
  is 14 days and is not an approved production policy.
- Monitor failures and alert; a backup that silently stops is worse than none.
- Take a fresh backup immediately before every migration.
- For larger databases, prefer the provider's continuous backup/PITR and keep
  this logical dump as an independent restore path.

A logical dump is not point-in-time recovery. The owner must approve the RPO/RTO
and database provider before any learner data is accepted.

---

## 6. Restore and recovery rehearsal

[`scripts/restore-postgres.sh`](../scripts/restore-postgres.sh) verifies the
checksum, refuses a non-empty target, restores in one transaction with
`--exit-on-error` and reports the migration count and latest version.

```bash
createdb quira_restore_rehearsal
DATABASE_URL='postgres://quira_app@db.internal.example/quira_restore_rehearsal?sslmode=verify-full' \
  scripts/restore-postgres.sh --backup /var/backups/quira/quira-20261203T000000Z.dump
```

Rehearsal checklist:

1. Restore the most recent backup into a fresh database.
2. Confirm the script reports the expected migration count and checksum.
3. Run read-only sanity checks against representative tables; compare row counts
   with the source where appropriate.
4. Start a non-production API instance against the restored database and confirm
   `/health/ready` returns 200.
5. Exercise a read-only learner flow and verify no answer keys are exposed.
6. Record the elapsed restore time as the current RTO evidence.
7. Delete the rehearsal database through the approved provider procedure.

The scripts were exercised against the disposable native PostgreSQL instance used
for engineering tests; see [`docs/ENGINEERING_STATUS.md`](ENGINEERING_STATUS.md).
No production backup, off-site copy, encryption key, retention approval or
provider PITR has been verified.

---

## 7. Health checks and shutdown

- Liveness: `GET /health/live` — the process can serve HTTP. Do not use it to
  judge database health.
- Readiness: `GET /health/ready` — the database ping succeeds. Remove the
  instance from traffic on 503.
- Startup probe: allow enough time for the pool to establish; the API fails
  startup if a configured database is unreachable.
- Shutdown: send `SIGTERM` and allow in-flight requests to finish. The process
  handles Ctrl+C and SIGTERM gracefully.

---

## 8. TLS and proxy

Terminate public TLS at the platform load balancer or run the API behind a
reverse proxy. Requirements:

- HTTPS only; redirect or reject plaintext.
- Preserve or generate `x-request-id`.
- Set request body limits at the proxy.
- Do not log request bodies containing learner responses.
- Keep database TLS independent of public TLS.
- CORS is not configured because no browser client consumes the API. Add an
  explicit allowlist before a web client is introduced.
- Forward the client address only from a trusted proxy; the API uses it for
  authentication rate limiting.

---

## 9. Observability

Current:

- Structured logs with request IDs (pretty locally, JSON when
  `APP_ENV=production`).
- Health endpoints.
- Database errors logged with detail, returned without it.
- Authentication audit records are stored in PostgreSQL.

Still required before production:

- Log aggregation with retention.
- Alerts on readiness failure, authentication rate-limit spikes, error rate,
  latency and backup failure.
- Metrics for request rate, errors, duration and pool saturation.
- Audit retention and review procedures for consequential educational decisions.
- An incident-response owner and on-call path.

Do not enable verbose SQL or body logging in production.

---

## 10. Security checklist

- [x] Authentication and learner ownership enforcement implemented; learner,
      delivery and progress routes require a bearer session.
- [x] Staff publishing requires the `administrator` role.
- [x] Password hashing uses Argon2id with production parameters.
- [x] Session and reset tokens are stored as SHA-256 hashes, not plaintext.
- [x] Authentication rate limiting and enumeration-resistant responses exist.
- [x] Forward-only migration checksums are enforced by the migration runner.
- [ ] `sslmode=verify-full` enforced and tested against the production provider.
- [ ] Password-reset delivery configured and tested.
- [ ] Secrets in an owner-approved secret store and rotation procedure.
- [ ] Least-privilege database roles provisioned and reviewed.
- [ ] Rate limiting and request size limits at the proxy/API edge.
- [ ] CORS allowlist if a browser client exists.
- [ ] Off-site encrypted backups and a timed restore rehearsal approved.
- [ ] Log retention and learner-data retention approved.
- [ ] Dependency and container vulnerability scanning in the release pipeline.
- [ ] Android release identity and signing approved (D9/O-009).
- [ ] Deployment platform, domains, TLS certificates and ownership approved
      (D10/O-007).

None of the unchecked production-infrastructure items are satisfied by this
repository. CI is defined but has not been executed on GitHub.

---

## 11. Deliberately absent

- Kubernetes, service mesh or autoscaling configuration.
- Infrastructure-as-code for a specific cloud.
- Container images and a registry pipeline.
- CDN or object-storage provisioning.
- Blue/green or canary automation.
- Multi-region failover.
- Production monitoring, paging or status page.

These are added only when a platform is selected and a measured need exists.
