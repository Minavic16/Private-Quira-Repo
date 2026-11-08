# ADR 0004 — PostgreSQL server-side, SQLite on device

- **Status:** Accepted
- **Date:** 2026-10-30
- **Deciders:** Quira engineering

## Context

Quira must preserve learner evidence, assessment decisions, content versions and
AI traces with relational integrity, while supporting study on inexpensive
Android devices with unreliable connectivity.

A single database technology cannot serve both needs well. Server data requires
concurrent access, constraints, backups and operational tooling. Device data
requires an embedded, transactional store with no network dependency.

## Decision

- **Server:** PostgreSQL is the system of record for identity, curriculum,
  content metadata, sessions, responses, evidence, diagnoses, assessment,
  interventions, mastery, traces and sync state.
- **Device:** `sqflite` provides the local SQLite store for downloaded content,
  sessions, queued responses, local progress and sync cursors.
- **Object storage:** large media lives behind a provider-independent port; the
  database stores keys and metadata.

Local data is not automatically authoritative. Server validation and evidence
identity govern synchronisation.

## Consequences

**Positive**

- PostgreSQL provides transactions, constraints and mature backup/restore.
- SQLite supports real offline study and resumable sessions.
- The device can queue AI-dependent work and show an honest pending state.

**Negative**

- Two schemas and migration paths must be maintained.
- Sync, idempotency and conflict handling are required earlier than in an
  online-only product.
- Local schema evolution must handle old installed versions.

**Rules**

- Both stores use explicit, versioned migrations.
- No AI reasoning is simulated offline.
- Evidence uses append-only identity where possible; mutable preferences may use
  explicit conflict rules.
- Do not expose permanent public object URLs.

## Alternatives considered

1. **SQLite on the server.** Rejected: poor fit for concurrent production data
   and operational requirements.
2. **PostgreSQL only, with an HTTP cache on device.** Rejected: cannot support
   reliable offline sessions or queued evidence.
3. **A document database.** Rejected: evidence and curriculum relationships are
   relational and benefit from constraints.
