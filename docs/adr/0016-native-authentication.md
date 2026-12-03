# ADR 0016 — Native Authentication and Guest-First Identity

- **Status:** Accepted as direction 2026-11-27; implementation pending
- **Deciders:** Repository owner (consolidated product/architecture direction)
- **Supersedes as direction:** the JWT proposal in ADR 0015, which remains
  **Proposed** and is not adopted

## Context

Quira needs learner accounts before it can expose learner data, but registration
must not be a prerequisite for trying the product. The initial market is
Android-first with unreliable connectivity, and the existing architecture is a
Rust modular monolith with PostgreSQL. The earlier ADR 0015 proposed JWT access
tokens and refresh tokens; it was never approved and left several identity
questions unresolved.

The owner has now approved a native Rust authentication direction: guest access,
email/password registration and recovery, Quira-owned learner IDs, provider
identity mapping, no managed auth provider requirement, Argon2id passwords,
hashed session tokens, revocable/expiring sessions, rate limiting, enumeration
protection, single-use reset tokens, CSRF protection and audit events.

## Decision

1. Implement authentication in the Rust backend, not through a managed identity
   provider.
2. Allow guests to start learning without registration. A guest receives a
   canonical Quira learner ID and an opaque session.
3. Support email/password registration, sign-in and recovery for registered
   accounts.
4. Keep the Quira learner ID canonical. External/provider identities are linked
   through an explicit mapping boundary; they do not create a second learner.
5. Hash passwords with Argon2id. Store session and reset tokens only as hashes.
6. Use opaque, high-entropy session tokens with expiry, rotation and revocation.
   JWT is not required and is not the selected default.
7. Protect authentication endpoints with rate limiting, enumeration-resistant
   responses and generic failure messages.
8. Make password reset tokens single-use and short-lived; revoke sessions after a
   successful reset.
9. Protect state-changing browser requests with CSRF controls if cookie-backed
   sessions are introduced. Bearer-token mobile clients must not rely on ambient
   cookies.
10. Audit authentication and account-security events without logging secrets.
11. Support guest-to-account conversion in place, preserving the learner ID and
    all educational records. Do not silently merge two learners when the email is
    already registered.

The detailed contract is in
[`docs/identity/AUTHENTICATION.md`](../identity/AUTHENTICATION.md).

## Consequences

**Positive**

- Learners can start without friction.
- Identity remains inside the existing deployable and data model.
- Quira-owned IDs survive future provider changes.
- The security model is explicit before learner endpoints exist.

**Negative / costs**

- Password storage, recovery and session management are now Quira's operational
  responsibility.
- A native auth module, tables, routes, middleware, rate limiting and tests must
  be built.
- Email delivery is required for recovery.
- Guest retention and conversion conflict policy need operational decisions.

**Binding constraints**

- No learner endpoint may be exposed until the implementation and its tests
  exist and the auth migration passes the native PostgreSQL gate.
- ADR 0015 remains Proposed and must not be cited as the approved design.
- AI/service identities are separate from human roles.
- No password, raw session token or reset token may appear in logs or audit
  details.

## Alternatives considered

1. **Managed identity provider.** Rejected for the MVP because it adds a provider
   dependency and does not remove the need for Quira-owned learner records.
2. **JWT access tokens as proposed in ADR 0015.** Not adopted. Opaque hashed
   sessions are simpler to revoke and do not require a separate JWT key and claim
   model for the first implementation.
3. **Phone-first identity.** Not selected; email/password is the approved MVP
   path. Phone/SMS may be added later with a new decision.
4. **Registration required before use.** Rejected; it conflicts with guest-first
   and local-first product direction.

## References

- [D-020](../../DECISIONS.md) — authentication decision.
- [ADR 0015](0015-jwt-authentication.md) — proposed JWT model, not adopted.
- [Authentication specification](../identity/AUTHENTICATION.md).
- [ARCHITECTURE.md](../../ARCHITECTURE.md) — identity module boundary.
- [ROADMAP.md](../../ROADMAP.md) — implementation sequence.
