# Quira — Release Candidate Record

**Candidate:** API and contracts `0.3.0`; Flutter `0.1.0+1`.
**Date:** 2026-12-03.
**Status:** engineering review candidate. **Not approved for production.** The
worktree is uncommitted and unpushed.

This record describes what is in the candidate, what was executed, and what still
blocks a production release. Current status is authoritative in
[`README.md`](../README.md); detailed command evidence is in
[`docs/ENGINEERING_STATUS.md`](ENGINEERING_STATUS.md).

---

## 1. Candidate contents

- Native guest-first authentication with accounts, sessions, guest conversion,
  recovery/reset, rate limiting, audit events and bearer ownership enforcement.
- Authenticated learner delivery and Learning Engine routes.
- Authenticated staff Content Engine ingest, validation, approval, release and
  deprecation.
- Guided Learning Engine runtime with pinned content, deterministic feedback,
  branching, idempotency, progress and append-only records.
- Fail-closed AI governance with mock-only execution.
- Flutter API/auth/learning integration, SQLite schema v4, offline response
  outbox and official `material_ui` 1.12 imports.
- OpenAPI `0.3.0`: 34 paths, 35 operations and 80 schemas.
- Deployment/backup/recovery documentation, environment and systemd templates,
  and tested backup/restore scripts.
- CI definition updated for Flutter 3.50.1, contract version checks and
  operations-file validation.

## 2. Version matrix

| Component | Version |
| --- | --- |
| Rust crate / API | `0.3.0` |
| OpenAPI | `0.3.0` |
| Flutter app | `0.1.0+1` |
| Flutter / Dart verified with | 3.50.1 / 3.14.0 |
| Rust toolchain | 1.100.0 |
| PostgreSQL verified with | 18.2 (disposable, native) |
| Node | 24.18.0 |

## 3. Required gates

Run from a clean checkout with real secrets supplied only through the
environment.

| Gate | Command | Status |
| --- | --- | --- |
| Rust format | `cargo fmt --all -- --check` | Passed locally |
| Rust check | `cargo check --locked --all-targets` | Passed locally |
| Rust Clippy | `cargo clippy --locked --all-targets -- -D warnings` | Passed locally |
| Rust tests | `cargo test --locked` | Passed locally: 198 tests with PostgreSQL |
| Rust dependency audit | `cargo audit` | Passed locally: 0 vulnerabilities |
| Native PostgreSQL suites | `QUIRA_REQUIRE_DATABASE_TESTS=1 cargo test --locked` with `TEST_DATABASE_URL` | Passed locally |
| OpenAPI contract surface | `cargo test --locked --test contract_surface` | Passed locally |
| Flutter resolve | `flutter pub get --enforce-lockfile` | Passed locally |
| Flutter format | `dart format --output=none --set-exit-if-changed lib test` | Passed locally |
| Flutter analyze | `flutter analyze` | Passed locally, no issues |
| Flutter tests | `flutter test` | **97 passed, 4 skipped, 0 failed** |
| Android APK | `flutter build apk --debug` | **Not run** — no Android SDK/JDK |
| Backup/restore rehearsal | `scripts/backup-postgres.sh` then `scripts/restore-postgres.sh` into a fresh database | Passed locally |
| React prototype | `npm run typecheck && npm test && npm run build` | Passed locally: 40/40 |
| Static UI prototype | `npm test` | Passed locally: 32/32 |
| GitHub Actions | workflow run | **Not run** |

## 4. Artefacts to build

```bash
cd services/api
cargo build --release --locked --bins
```

Ship `quira-api`, `migrate`, `quira-content` and the `migrations/` directory.
The API binary does not apply migrations at startup.

Flutter artefacts require an Android SDK, JDK and owner-supplied application ID
and signing configuration. A debug APK is not a release artefact.

## 5. Release sequence

1. Complete every required gate and attach the command output to the release
   record.
2. Approve the target environment, database provider, TLS, secrets, backup
   storage and incident owner (D10/O-007).
3. Approve curriculum source/licensing and seed the production content
   (D6/O-010).
4. Configure password-reset delivery and verify it with a non-learner test
   mailbox.
5. Approve Android identity, signing, store metadata and legal documents
   (D9/O-009).
6. Take and verify a fresh database backup.
7. Run one `migrate` process and verify the checksum ledger.
8. Deploy the API, wait for `/health/ready`, then shift traffic.
9. Run a smoke journey with synthetic or approved test data; never use real
   learner data in release tests.
10. Record the release, rollback point and restore evidence.

## 6. Go/no-go criteria

- [x] Auth and ownership enforcement implemented and natively tested.
- [x] Staff publishing restricted to the `administrator` role.
- [x] Learner schemas do not expose answer keys.
- [x] Migration checksums enforced and forward-only.
- [x] Local backup and restore rehearsal passed.
- [ ] Production content licensed, imported and reviewed.
- [ ] Password-reset delivery configured.
- [ ] Deployment platform, TLS, secrets, monitoring and backups provisioned.
- [ ] Off-site restore and rollback demonstrated in staging.
- [ ] Android release build, signing and device journey verified.
- [ ] GitHub Actions green on the candidate commit.
- [ ] Owner-approved MVP acceptance criteria met.
- [ ] Security/privacy review and data-retention approval recorded.

## 7. Rollback and recovery

- API rollback is safe only while the previous version remains compatible with
  the new schema. All migrations are additive and forward-only.
- Never edit an applied migration or restore over a live database.
- For data loss, restore the most recent verified dump into a fresh database
  using `scripts/restore-postgres.sh`, verify the migration ledger, then switch
  traffic under the incident procedure.
- A logical dump is not point-in-time recovery. The provider's PITR capability
  and RPO/RTO must be approved and tested before learner data is accepted.

## 8. Sign-off

| Role | Name | Decision | Date |
| --- | --- | --- | --- |
| Repository owner | _not recorded_ | Pending | — |
| Engineering reviewer | _not recorded_ | Pending | — |
| Security/privacy reviewer | _not recorded_ | Pending | — |

No approval is implied by this document. The candidate remains uncommitted until
the owner reviews the implementation report.
