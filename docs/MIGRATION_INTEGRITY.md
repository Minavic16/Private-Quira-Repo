# Migration Integrity and Safe Path

**Status:** current risk record and operating procedure. Last reviewed
2026-12-03.

This document records a known migration-integrity problem, the evidence for it,
and the safe procedure for any database that may have applied an earlier version
of the domain migration. It does not claim that any particular database is
corrupt, and it does not authorize resetting a database that contains learner
data.

---

## 1. What happened

The migration runner records a SHA-256 checksum for every applied migration and
refuses to run when an applied file's checksum changes:

- `services/api/src/db/mod.rs` — `run_migrations()` reads `quira_migrations`,
  compares the stored checksum with the file checksum and returns
  `MigrationError::ChecksumMismatch` on a difference (around lines 98–141).
- `services/api/src/db/mod.rs` — `load_migrations()` computes the checksum and
  rejects duplicate versions (around lines 151–212).

The domain migration was edited **in place** after it had already been committed:

| Commit | Change |
| --- | --- |
| `e36ae82` | Initial repository baseline containing `20261030000200_domain_foundation.sql` |
| `5990538` | `fix: harden domain schema and restore Stage 1 build baseline` — the same migration file changed by **328 insertions and 28 deletions** |

`git log --follow` confirms only those two commits touch the file. The edit added
the Stage 1 hardening (constraint and trigger changes) to an already-versioned
migration rather than adding a new forward migration.

Current file checksums:

```text
5b6b342ebeebde1bd9166f58d1254496aae6014bc7300d9d491aee67ba77ab46  services/api/migrations/20261030000100_foundation.sql
5a4053f46d7acb7a1df4e895148dbce303a11238994102fed9162cbaaf02c5ba  services/api/migrations/20261030000200_domain_foundation.sql
d3fbc8d285c10acfbf58411551cfdf9f5eaab136f201f4106bdf790ad65fd503  services/api/migrations/20261128000100_content_engine.sql
6afbcad63071e773226bbef2fb63bcebf70a2a3b5120839c2199c56c959a811e  services/api/migrations/20261201000100_authentication.sql
d3a052fbf09e5efba51a80ca0e1e16f56d80f4821fd4676d9499c87ce9449d08  services/api/migrations/20261202000100_learning_runtime.sql
```

These are the checksums of the **current** files. They are not evidence that any
other database has these values recorded.

---

## 2. What is and is not known

Known:

- The migration file changed after its first commit.
- The runner rejects a checksum mismatch.
- A fresh database initialized from the current tree records the current
  checksum and is internally consistent.
- On 2026-12-02/03 the full five-migration set was applied to a disposable
  native PostgreSQL 18.2 cluster; all five checksums above were recorded and the
  gated contract, content, auth and learning tests passed.
- A logical backup and empty-database restore rehearsal reproduced the same
  migration ledger and schema metrics.
- The PGlite invariant run applied the earlier three-migration set successfully.
- The repository owner reported a manual PostgreSQL check on 2026-11-27, but the
  commands, database identity and `quira_migrations` contents were not captured.

Unknown:

- Whether any persistent database was initialized from the pre-`5990538` file.
- Which checksum such a database records.
- Whether such a database contains the Stage 1 hardening constraints and
  triggers.
- Whether the owner-attested PostgreSQL check used a fresh or an older database.

A missing local PostgreSQL cluster is **not** evidence that no database ever
applied the old migration. Treat any shared, staging or long-lived development
database created before `5990538` as unverified until inspected.

---

## 3. Safe path

### 3.1 Do not do these

- Do not edit an applied migration again.
- Do not delete rows from `quira_migrations` merely to silence the checksum
  error.
- Do not reset, drop or recreate a database that contains learner data,
  curriculum data or audit history to make the migration pass.
- Do not assume that a successful PGlite run proves a native PostgreSQL
  database is consistent.
- Do not rewrite Git history to hide the in-place edit.

### 3.2 Fresh or disposable database

A database that is known to be disposable and has no data worth preserving may
be created from the current migrations. Record the resulting `quira_migrations`
checksums and the server version as evidence.

This is the preferred path for local development and CI.

### 3.3 Database created before `5990538` with data to preserve

1. **Stop writes.** Take the application out of service or put it in read-only
   mode. Take a verified backup before changing anything.
2. **Inspect the ledger.**
   ```sql
   SELECT version, checksum, applied_at
   FROM quira_migrations
   ORDER BY version;
   ```
3. **Compare the actual schema with the current migration.** In particular,
   verify the Stage 1 hardening constraints, deferred triggers and views that
   were added in `5990538`. Do not rely on the table list alone.
4. **If the schema already matches the current migration**, the database was
   initialized from the new file but the ledger records an old checksum (for
   example, after a restore). Reconcile the checksum only with explicit owner
   approval, in a transaction, and record the old and new values in the change
   log. This is a ledger repair, not a schema migration.
5. **If the schema does not match**, do not update the checksum. Extract the
   missing hardening delta from `5990538` into a **new forward migration** with a
   new version. Apply that migration, verify the schema, and only then reconcile
   the ledger checksum for the edited file if the runner still requires it.
6. **Re-run the full verification** against that database: migrations,
   `postgres_contract`, the invariant cases and the read-only curriculum routes.
7. **Record the evidence:** server version, database identity, ledger before and
   after, migration output, test output and the approver.

### 3.4 Database with an unknown history

If ownership, contents or backup status cannot be established, do not modify it.
Create a separate database from the current migrations and migrate data through
an explicit, reviewed process. A database of unknown provenance is not a safe
production source.

---

## 4. Prevention rules

- Migrations are append-only once committed. Corrections use a new versioned
  migration.
- The migration filename version is immutable.
- CI must apply migrations to a disposable native PostgreSQL instance and run
  the gated contract test.
- A checksum mismatch is an incident, not a warning to bypass.
- Schema changes are reviewed with the same rigour as application code.
- The repository must record the tool and server versions used for verification.

---

## 5. Current gate

The automated native-migration gate is **closed for the disposable test
environment**: all five migrations ran on PostgreSQL 18.2, the checksum ledger was
recorded, the gated suites passed and a backup/restore rehearsal passed.

The production portion remains **open** until:

- the owner confirms that no pre-`5990538` database with data exists, or any such
  database is inspected and either verified or brought forward through the
  documented non-destructive procedure; and
- a production or staging migration is executed with an approved backup,
  maintenance window and rollback plan.

PGlite and the owner attestation are supporting evidence only. They do not close
the production portion of this gate.

---

## 6. References

- `services/api/src/db/mod.rs` — checksum enforcement and migration runner.
- `services/api/migrations/20261030000200_domain_foundation.sql` — the edited
  migration.
- `DECISIONS.md` — D5 database hardening and the learner-write gate.
- [`ROADMAP.md`](../ROADMAP.md) — native PostgreSQL and CI gates.
- [`README.md`](../README.md) — authoritative current status.
