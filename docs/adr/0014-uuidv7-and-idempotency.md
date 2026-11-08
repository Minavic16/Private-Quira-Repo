# ADR 0014 — UUIDv7 identifiers and client idempotency keys

- **Status:** Accepted
- **Date:** 2026-10-30
- **Deciders:** Quira engineering

## Context

Phase 2 needed a server identifier strategy before persisting entities. Offline
clients also need to retry mutations without creating duplicates. Using a
client-generated value as the canonical entity ID would leak client clocks and
make the server dependent on untrusted input.

## Decision

- Canonical entity IDs are UUIDv7 generated server-side.
- IDs are serialized as opaque strings. Clients must not parse, sort or infer
  creation time from them.
- Offline mutations carry a separate `client_mutation_id`, unique per learner for
  responses. The same key may be retried safely; it is never used as the entity
  ID.
- PostgreSQL stores UUID columns and the Rust adapter casts parameters
  explicitly (`$1::uuid`, `id::text`) rather than relying on a UUID feature layer.

## Consequences

**Positive**

- IDs are globally unique and index reasonably well.
- No central sequence or round trip is required to create an entity.
- Offline retries are idempotent without trusting client time.
- The API boundary does not expose internal ordering.

**Negative**

- UUIDs are larger than integer keys.
- Client and server must keep two concepts distinct: entity ID and mutation key.
- Each offline mutation type must define its idempotency scope.

**Mitigations**

- Document the distinction in contracts and tests.
- Enforce `UNIQUE (learner_id, client_mutation_id)` on responses.
- Keep IDs opaque in DTOs and logs.

## Alternatives considered

1. **Auto-increment integers.** Rejected: leaks volume and complicates offline
   creation/merge.
2. **Client-generated UUIDs as canonical IDs.** Rejected: untrusted input becomes
   the primary key and clock behaviour leaks into identity.
3. **ULIDs or custom sortable strings.** Rejected: UUIDv7 provides the ordering
   benefit with standard tooling.
