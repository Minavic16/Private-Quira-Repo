# ADR 0013 — SQLite schema v2 as an offline foundation

- **Status:** Accepted
- **Date:** 2026-10-30
- **Deciders:** Quira engineering

## Context

Quira is local-first for study. A learner may answer questions without
connectivity, and a response must survive an app restart and retry. The device
must not decide competence, evidence classification or mastery.

Phase 1 created only a metadata table. Phase 2 needed a defensible local shape
without building the full synchronisation engine.

## Decision

Add SQLite schema version 2 with:

- disposable cached subjects, topics, objectives and mastery criteria;
- a `response_outbox` with client mutation ID, question version, contract
  version, explicit state (`pending`, `in_flight`, `synced`, `rejected`,
  `conflict`), retry count, next attempt time, error fields and server response
  ID;
- `sync_state` cursors.

The server remains authoritative for evidence, diagnosis and mastery. The local
cache is replaceable; cached curriculum uses local cascades. The outbox is not
automatically reconciled. Unknown schema upgrades fail loudly.

Do not implement the sync engine, conflict resolution or local mastery in Phase 2.

## Consequences

**Positive**

- Offline answers can be captured durably with idempotency.
- Cache loss is harmless; unsynchronised responses are not cache.
- Explicit outbox states leave room for a real sync policy.
- The device cannot silently become the authority on mastery.

**Negative**

- Two schemas and two migration paths must be maintained.
- The outbox can accumulate conflicts until Stage 3/4 implements resolution.
- The Dart code is unverified in this environment.

**Mitigations**

- Keep the cache read-only from the learner's perspective.
- Treat the outbox as append-only history plus explicit state transitions.
- Run Flutter analysis and FFI database tests before claiming verification.

## Alternatives considered

1. **Store responses only in memory until online.** Rejected: loses work and
   defeats offline study.
2. **Mirror the full server schema locally.** Rejected: duplicates authority and
   creates drift before sync exists.
3. **Use a document store on device.** Rejected: relational constraints and
   transactions are useful for the outbox and cache.
