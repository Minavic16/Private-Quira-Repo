# ADR 0006 — REST/JSON API conventions

- **Status:** Accepted
- **Date:** 2026-10-30
- **Deciders:** Quira engineering

## Context

The Flutter client and future clients need a stable, inspectable API. The first
workflows are resource-oriented (learners, sessions, responses, evidence), while
A future real-time teaching stage, beyond the current Stage 0–6 sequence, will
add real-time teaching interaction.

A convention is needed now so early endpoints do not establish accidental
patterns that later contracts must preserve.

## Decision

- **Transport:** HTTPS, JSON UTF-8.
- **Base path:** `/api/v1`; a breaking change requires a new major path.
- **Naming:** `snake_case` JSON members, matching Rust and PostgreSQL. Flutter
  maps to Dart fields at its boundary.
- **Errors:** RFC 9457 `application/problem+json` with `type`, `title`, `status`,
  `detail` and a stable `code`. Internal detail is logged, not returned.
- **Correlation:** accept or generate `x-request-id`; propagate and log it.
- **Time:** RFC 3339 UTC with `Z`.
- **IDs:** opaque strings; clients must not parse them.
- **Health:** unversioned `/health/live` and `/health/ready`; readiness fails
  closed.
- **Pagination:** cursor-based collection objects (`items`, `next_cursor`) when a
  collection can grow. Small fixed lists may be arrays.
- **Mutations:** idempotency keys for retryable/offline operations.
- **Auth:** bearer tokens over TLS; no learner endpoint is public before auth.
- **Deprecation:** documented in the contract, with an overlap window.

REST is not replaced by a real-time transport in that future stage. Streaming
complements it; durable state remains addressable through resources.

## Consequences

**Positive**

- Predictable client behaviour and generated contracts.
- Standard error handling and trace correlation.
- Avoids GraphQL or RPC complexity before the domain is stable.

**Negative**

- Chat-like streaming will need a second transport.
- Cursor pagination and idempotency add design work.
- `snake_case` may require mapping in some client tooling.

**Rules**

- Contract changes are reviewed with their consumers.
- OpenAPI is the HTTP source of truth once an endpoint is exposed.
- No internal error strings in responses.

## Alternatives considered

1. **GraphQL.** Rejected for now: extra schema/runtime complexity and weaker fit
   for workflow endpoints.
2. **gRPC.** Rejected: Flutter/web tooling and operational overhead outweigh
   benefits at this scale.
3. **Unversioned API.** Rejected: mobile clients update slowly, so breaking
   changes need a stable escape hatch.
