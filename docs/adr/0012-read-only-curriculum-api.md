# ADR 0012 — Read-only curriculum API in Phase 2

- **Status:** Accepted
- **Date:** 2026-10-30
- **Deciders:** Quira engineering

## Context

Phase 2 needed a real HTTP contract and repository integration without exposing
learner data. Authentication and authorization remain undecided. D-010 prohibits
public learner endpoints until that decision is made.

Curriculum reference data contains no learner information and is useful for
contract tests and future client development.

## Decision

Expose only read-only curriculum endpoints under `/api/v1/curriculum`:

- list subjects;
- subject detail with topics;
- topic detail with objectives;
- objective detail with prerequisites, mastery criteria and external mappings;
- list competencies.

Each endpoint returns `snake_case` JSON, uses RFC 9457 Problem Details with stable
codes, and fails closed with `503 service_unavailable` when no repository is
configured. Malformed UUIDs return `400 invalid_request`; missing resources return
resource-specific 404 codes.

Do not expose learner, session, response, evidence, diagnosis, intervention or
mastery endpoints. Their domain contracts may exist, but there is no HTTP adapter
until authentication is approved.

## Consequences

**Positive**

- A real transport and repository path is tested end to end with a fake adapter.
- No learner data is exposed without identity and authorization.
- The OpenAPI surface remains small and honest.
- The API can run without PostgreSQL, failing closed rather than returning empty
  data.

**Negative**

- The Phase 2 API does not yet demonstrate a learner workflow.
- Repository coverage is limited to curriculum reads.
- Authentication remains a blocker for the next useful surface.

**Mitigations**

- Keep learner workflows in the domain, ready for an authenticated application
  layer.
- Record the auth decision explicitly in O-002.
- Add integration tests when PostgreSQL and CI are available.

## Alternatives considered

1. **Expose learner endpoints without auth.** Rejected: security and privacy
   precedent; contradicts D-010.
2. **Expose nothing in Phase 2.** Rejected: leaves the HTTP/repository boundary
   untested and delays contract feedback.
3. **Add a temporary API key.** Rejected: a security mechanism without an owner,
   rotation or authorization model is worse than no endpoint.
