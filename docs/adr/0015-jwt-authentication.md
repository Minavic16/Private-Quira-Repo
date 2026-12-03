# ADR 0015 — JWT-Based Authentication and Authorization

- **Status:** Proposed (2026-11-01) — **not adopted**. O-002/D3 was resolved as a
  direction by D-020/ADR 0016 on 2026-11-27.
- **Deciders:** Quira engineering (proposal only; no approval recorded)

> **Reconciliation note (2026-11-27):** This ADR is retained for history and is
> not the approved authentication design. The owner approved native Rust
> authentication with guest-first access, email/password accounts and opaque
> hashed session tokens in D-020/ADR 0016. The JWT/HS256 access-token and
> refresh-token proposal below was not adopted. Do not cite this document as an
> approved decision or implement it without a new decision.

## Context

Quira requires a secure authentication foundation to support learner-specific AI
endpoints, protected API routes, and learner data ownership. The system must
distinguish between authentication (who the user is) and authorization (what
they may access). No learner endpoints were exposed in Phase 2, and the AI
harness uses synthetic data only until authentication is resolved.

## Proposed decision

If approved, this ADR would adopt JWT (JSON Web Token) bearer token
authentication with RBAC (role-based access control), using the following
architecture. This section is a proposal, not an approved decision:

### 1. Authentication Flow

**Login:**
1. Client sends `POST /api/v1/auth/login` with `email` and `password`.
2. Server verifies credentials via Argon2id password hash.
3. On success, server issues:
   - `access_token`: JWT signed with HS256, 15 min TTL, containing `sub`, `role`, `permissions`.
   - `refresh_token`: opaque hash, 30 day TTL, stored HttpOnly in cookie or secure client storage.
4. Client receives tokens; `access_token` sent in `Authorization: Bearer <token>` header on subsequent requests.

**Token Refresh:**
1. Client sends `POST /api/v1/auth/refresh` with `refresh_token`.
2. Server validates refresh token hash; on success, issues new `access_token`.
3. On failure (revoked, expired), server revokes refresh token and client re-logs in.

**Logout:**
1. Client sends `POST /api/v1/auth/logout` with `refresh_token`.
2. Server invalidates refresh token hash; client clears secure storage.

### 2. Authorization Model

**Roles** (defined per O-002):

| Role | Description |
|---|---|
| `learner` | Can access own learner resources (responses, interpretations, diagnostics, mastery). |
| `instructor` | Can manage learners under their supervision, view assessments. |
| `content_author` | Can create/edit curriculum content, subjects, topics. |
| `administrator` | Full system access, user management, configuration. |
| `ai_agent` | Service account for AI orchestration; limited to synthetic data. |

**Permission enforcement:**

- Middleware extracts `role` from JWT.
- Each protected endpoint declares a minimum required role.
- Access granted if JWT `role` >= endpoint's required role (order: learner < instructor < content_author < administrator).
- Resource-level checks: `learner_id` from JWT must match resource's `learner_id` (or admin bypass).

### 3. Password Handling

- Argon2id via `argon2` crate.
- Never stored in plaintext.
- Minimum 8 characters with strength enforcement.
- Password recovery uses expiring single-use tokens; no email enumeration.

### 4. Token Specification

**Access token (JWT):**
- Algorithm: HS256 with shared secret.
- Claims: `sub` (EntityId string), `role` (role string), `permissions` (string array), `iat`, `exp` (15 min).
- Encoding: Standard JWT format `aaa.bbb.ccc`.

**Refresh token:**
- Opaque hash (Argon2id), stored in database.
- Never exposed to client beyond the HTTP-only cookie or secure client storage.
- 30 day validity.

### 5. Middleware

Axum extractor `AuthUser` validates JWT on each request:
- Extracts `Authorization: Bearer <token>` header.
- Verifies signature and expiry.
- Extracts `role` and `sub`.
- Makes `AuthUser` available to all downstream routes.
- Unauthenticated routes return 401 Problem Details (RFC 9457).
- Unauthorized (wrong role) return 403 Problem Details.

### 6. Public Endpoints (no auth required)

- `GET /health/live` — liveness probe.
- `GET /health/ready` — readiness probe (requires database).
- `GET /api/v1/meta` — service metadata.
- `GET /api/v1/curriculum/*` — read-only curriculum reference data.
- `POST /api/v1/auth/register` — new account registration.
- `POST /api/v1/auth/login` — authentication.
- `POST /api/v1/auth/refresh` — token refresh.
- `POST /api/v1/auth/logout` — session invalidation.
- `POST /api/v1/auth/password-recovery` — initiate password reset.
- `POST /api/v1/auth/reset-password` — set new password with reset token.

### 7. Protected Endpoints (auth required)

- All `/api/v1/users/*` endpoints.
- All AI orchestration endpoints (once O-006 resolved).
- Learner resource endpoints with `learner_id` ownership checks.
- Content authoring and admin endpoints with role checks.

### 8. Rate Limiting

- Auth endpoints (register, login, password-recovery): max 5 attempts per 15 min per IP.
- General API: configurable per-endpoint rate limits via `tower-http`.
- Failed authentication logged without revealing whether email exists.

### 9. Security Considerations

- JWT secret managed via environment variable, never in source code.
- Refresh tokens stored as hashed values in database; never in client localStorage.
- Access tokens short-lived (15 min) with refresh mechanism.
- Token revocation via database-side hash invalidation.
- Uniform error messages: authentication failures do not reveal whether email/password was wrong.
- All errors return RFC 9457 Problem Details; never expose stack traces or internal paths.

### 10. Migration Requirements

New tables/migrations needed:
- `users` table with `id`, `email`, `password_hash`, `role`, `exam_context`, `preferred_language`, `account_status`, `created_at`, `updated_at`, `archived_at`.
- `refresh_tokens` table with `id`, `user_id`, `hash`, `revoked`, `created_at`, `expires_at`.
- Index on `users.email` (unique).
- Index on `refresh_tokens.hash` for lookup.
- Trigger or application logic to hash password on insert/update.

### 11. ADR Status

**This ADR is a proposal. It has not been approved and does not resolve O-002.**
O-002/D3 was subsequently resolved as a direction by D-020/ADR 0016, which does
not adopt this JWT design. The code paths and migrations described above do not
exist in the repository, and no learner endpoint may be exposed on the basis of
this document.

Before this proposal could be accepted, it must resolve at least:

- whether HS256 with a shared secret is acceptable, or an asymmetric/managed
  identity option is required;
- whether refresh tokens are stored in an HttpOnly cookie or secure client
  storage, and how that choice works for the Android-first client;
- the role set, including whether an `ai_agent` service role belongs in the same
  authorization model as human users;
- the identity model and primary identifier for the Nigerian market;
- the relationship between the proposed registration/login endpoints and the
  currently published OpenAPI surface.

**Related ADRs:** ADR 0008 (AI contracts and provider-independent harness), ADR
0014 (UUIDv7 and idempotency), O-002 (authentication — resolved as a direction by
D-020; this proposal was not adopted), O-006 (AI data handling — to be addressed
separately), O-009 (Flutter platform scaffolding).

**References:** `services/api/src/auth/` (to be created), `services/api/src/config.rs`,
`services/api/src/error.rs`, `services/api/src/state.rs`, `argon2` crate, `jsonwebtoken`
crate.