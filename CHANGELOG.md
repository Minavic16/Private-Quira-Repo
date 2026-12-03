# Changelog

All notable changes to Quira are recorded here. The project is pre-MVP; no
version is approved for production use.

## Unreleased — 0.3.0 candidate (2026-12-03)

### Added

- Native guest-first authentication: registration, sign-in/out, session listing
  and revocation, guest-to-account conversion, password recovery/reset, Argon2id
  password hashing, SHA-256 token hashing, rate limiting and audit events.
- Authenticated learner HTTP routes for content delivery, Learning Engine
  sessions, baseline, next step, responses, step completion, pause/resume/complete
  and progress.
- Authenticated staff Content Engine workflow for ingest/validate, list/get,
  approve, release and deprecate.
- Guided Learning Engine runtime with pinned package version/content hash,
  deterministic feedback, branching, idempotency, ownership checks and
  append-only adaptation/feedback/baseline records.
- AI governance with fail-closed execution, timeouts, bounded retries, fallback,
  structured-output validation, identifier rejection, redaction and metadata.
- Flutter API client, secure session storage, guest/auth flows, delivery cache,
  lesson runtime, offline response outbox and SQLite schema v4 migration.
- Migration from the deprecated Flutter SDK Material import to official
  `material_ui` 1.12, keeping analysis clean on Flutter 3.50.1.
- OpenAPI expansion to 34 paths / 35 operations covering auth, delivery,
  learning and staff content.
- Provider-neutral deployment and systemd templates, backup/restore scripts, and
  a deployment/backup/recovery guide.
- CI contract checks for OpenAPI version equality and unique operation IDs,
  operations-file validation, and Flutter 3.50.1 pinning.

### Changed

- `orchestrate_task` accepts a `ModelAdapter + ?Sized`, and `ModelAdapter`
  delegates through `Arc`.
- `ApiError` maps learning and content failures consistently.
- The local `make api-test-db` target runs all four gated PostgreSQL suites.

### Verification

See [`docs/ENGINEERING_STATUS.md`](docs/ENGINEERING_STATUS.md) for executed
commands and results. In summary: Rust format/check/Clippy and the full test suite
pass (198 tests); native PostgreSQL 18.2 passes contract, content, auth and
learning tests; backup and restore rehearsal passes; Flutter 3.50.1 / Dart 3.14
format, analyze and tests pass (97 passed, 4 screenshot tests skipped); the React
prototype passes typecheck, 40/40 tests and build; the static UI prototype passes
32/32 tests. An Android build and GitHub Actions have not run.

### Known limitations

- No production curriculum or licensed content (D6/O-010).
- No live AI provider; execution fails closed until O-006 is resolved.
- Password-reset delivery is not configured.
- No production deployment, staging environment, provider backup/PITR,
  monitoring or incident ownership (D10/O-007).
- Android application ID, signing, store metadata and legal documents are not
  approved (D9/O-009).
- GitHub Actions has not run; an Android SDK/JDK build and device journey have
  not been verified.
- The repository changes are uncommitted and unpushed.
