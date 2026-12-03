# Quira Authentication and Identity Specification

**Status:** approved direction, specification only. Authentication is **not
implemented**. No auth module, table, route or OpenAPI security scheme exists.
**Approved by:** D-020 and [ADR 0016](../adr/0016-native-authentication.md)
(2026-11-27). **Supersedes as direction:** the JWT proposal in
[ADR 0015](../adr/0015-jwt-authentication.md), which remains **Proposed** and is
not adopted. **Last reviewed:** 2026-11-27.

This specification defines the authentication and identity contract that the
Rust backend must implement before any learner endpoint is exposed. It does not
claim that the implementation exists. Current implementation status remains
authoritative in [`README.md`](../../README.md).

---

## 1. Purpose and boundaries

Quira must let a learner start learning before creating an account, then convert
that guest learner into a registered account without losing learning history.
Authentication establishes **who** is making a request. Authorization decides
**what** that identity may access. Neither is an educational decision.

The identity subsystem owns:

- canonical learner IDs;
- guest learners;
- registered accounts and credentials;
- external/provider identity mappings;
- sessions and session revocation;
- password recovery;
- authentication audit events.

It does **not** own:

- evidence, mastery, diagnosis or assessment policy;
- content authoring or publishing;
- AI prompts, model calls or AI conclusions;
- learner progress calculations.

The Learning Engine and Content Engine consume the authenticated learner ID.
They must never trust a client-supplied `learner_id`.

---

## 2. Identity model

### 2.1 Canonical learner identity

Every learner, guest or registered, has a Quira-owned UUIDv7 `learner_id` stored
in `learner_profiles`. This ID is the stable key for sessions, responses,
evidence, mastery and progress.

The canonical ID is:

- generated server-side;
- opaque at the API boundary;
- never derived from an email address, phone number or provider subject;
- preserved across guest-to-account conversion and future provider linking.

### 2.2 Accounts

A registered account is a credential and recovery record linked one-to-one with
a learner profile. The account does not replace the learner ID.

Minimum account fields:

| Field | Rule |
| --- | --- |
| `id` | UUIDv7 |
| `learner_id` | Unique, references `learner_profiles(id)` |
| `email_normalized` | Unique, lower-cased and trimmed; the sign-in identifier |
| `email_display` | Original form for display, not lookup |
| `password_hash` | Argon2id PHC string; never a plaintext or reversible value |
| `status` | `active`, `suspended` or `closed` |
| `email_verified_at` | Optional timestamp; verification policy is separate |
| `created_at`, `updated_at` | UTC timestamps |
| `last_signed_in_at` | Optional UTC timestamp |

Email ownership verification is recorded but is not assumed to be a
registration precondition. Whether unverified accounts are restricted is a
product/security policy decision; the API must not silently imply verification.

### 2.3 External identity mapping

Future provider identities (for example a school identity provider or an OAuth
provider) are linked through an explicit mapping table:

| Field | Rule |
| --- | --- |
| `id` | UUIDv7 |
| `learner_id` | References the canonical learner |
| `provider` | Stable provider key, not a display name |
| `provider_subject` | Provider's stable subject identifier |
| `email_at_provider` | Optional, recorded for reconciliation only |
| `created_at`, `last_seen_at` | UTC timestamps |

Constraints:

- unique `(provider, provider_subject)`;
- at most one mapping per `(learner_id, provider)`;
- a provider mapping never creates a second learner ID silently;
- linking requires an authenticated session and an explicit confirmation step;
- provider email changes do not rewrite the Quira email or learner identity.

No managed authentication provider is required. The boundary exists so a
provider can be added later without changing the learner record. Provider-specific
verification and callback handling live behind an authentication-provider port;
the Learning Engine and learner records must not import provider SDK types or
depend on a provider subject as a primary key.

---

## 3. Guest-first flow

### 3.1 Guest creation

`POST /api/v1/auth/guest` creates:

1. a `learner_profiles` row with a new UUIDv7 learner ID;
2. an authenticated guest session;
3. an audit event.

The response returns the learner ID, an opaque session token, its expiry and a
`guest: true` marker. No email, password, phone number or device identifier is
required.

Guests can use the same learning, response, evidence and progress workflows as
registered learners, subject to authorization and content availability. Guest
data is learner data and must be protected even though the account is temporary.

### 3.2 Guest-to-account conversion

`POST /api/v1/auth/guest/convert` converts the current guest in place:

- the existing `learner_id` is preserved;
- an account row is created with email and password;
- the current session remains valid, or is rotated;
- all existing responses, evidence and progress remain attached;
- the operation is idempotent for the same authenticated guest and idempotency
  key;
- the request requires a valid guest session, not a client-supplied learner ID.

If the email already belongs to an account, the API must **not** silently merge
two learners. It returns a conflict that requires the learner to sign in to the
existing account. Merging a guest into an existing account is a separate,
explicit workflow with its own conflict policy; it is not part of the first
implementation.

Guest data retention and deletion must be documented before production. A guest
must be warned that an unclaimed learner record may expire. The exact retention
period is a deployment/product policy, not an implicit consequence of the
session expiry.

---

## 4. Registration, sign-in and recovery

### 4.1 Registration

`POST /api/v1/auth/register` accepts email and password. It:

- normalizes the email for lookup;
- applies the password policy;
- hashes the password with Argon2id;
- creates the learner profile and account in one transaction;
- returns a session or requires a subsequent sign-in according to product policy;
- returns a generic response that does not disclose whether an email already
  exists.

If the email is already registered, the endpoint must not reveal that fact to an
unauthenticated caller. The response is the same shape as a successful
registration request; the account owner is notified through the recovery/email
channel instead.

### 4.2 Sign-in

`POST /api/v1/auth/sign-in` accepts email and password. On failure it returns one
generic invalid-credentials response for unknown email, wrong password and
disabled account. Unknown emails still perform a dummy Argon2id verification so
timing does not trivially reveal account existence.

On success it creates a new session and records an audit event. A successful
sign-in does not automatically revoke other sessions unless the account security
policy requires it.

### 4.3 Sign-out and revocation

`POST /api/v1/auth/sign-out` revokes the current session. A learner may revoke
other sessions through an authenticated session-management endpoint. Revocation
takes effect on the next request; the token hash is marked revoked and cannot be
reused.

### 4.4 Password recovery

`POST /api/v1/auth/password/forgot` accepts an email and always returns a
generic accepted response. If the account exists, it creates a single-use,
high-entropy reset token, stores only its hash, and delivers the token through
the configured email channel.

`POST /api/v1/auth/password/reset` accepts the reset token and a new password.
It:

- validates the token hash, expiry and unused state;
- applies the password policy and Argon2id hashing;
- marks the token used in the same transaction;
- revokes all existing sessions for the account;
- records an audit event.

Reset tokens are single-use and short-lived. They are never logged, returned in
an API response or stored in plaintext.

---

## 5. Session and token model

### 5.1 Opaque session tokens

Quira uses opaque session tokens, not JWT access tokens. The token:

- is generated from at least 256 bits of cryptographically secure randomness;
- is sent as `Authorization: Bearer <token>`;
- is stored server-side only as a hash (SHA-256 or an equivalent keyed hash);
- is never written to logs, analytics, error details or audit summaries;
- expires and can be revoked.

A token hash lookup is sufficient because the token itself has full entropy.
Argon2id is for low-entropy passwords, not for random session tokens.

### 5.2 Expiry and rotation

Defaults, configurable by deployment policy:

| Property | Default |
| --- | --- |
| Idle expiry | 30 days |
| Absolute expiry | 90 days |
| Rotation | On refresh or privilege change |
| Guest idle expiry | 30 days |

An expired or revoked token returns `401 unauthenticated`. A token that is valid
but lacks permission returns `403 forbidden`. The API does not distinguish
“unknown token” from “expired token” in the response body.

### 5.3 Transport and storage

- TLS is required in production.
- The Flutter client stores tokens in platform secure storage, never in
  `SharedPreferences` or a plain file.
- Tokens are not placed in URLs, query strings or referrer-visible locations.
- Server logs redact `Authorization`, `Cookie`, password fields and reset tokens.

### 5.4 CSRF protection

The primary client is Flutter/Android and uses bearer tokens, so classic
cookie-based CSRF does not apply. The API must still be safe if a browser client
is added:

- do not authenticate state-changing browser requests solely through an ambient
  cookie;
- if cookie-backed sessions are introduced, use `SameSite` cookies plus a
  server-validated CSRF token on every state-changing request;
- reject state-changing requests that carry cookie credentials without a valid
  CSRF token;
- enforce an explicit allowed-origin policy for browser clients.

---

## 6. Authorization

### 6.1 Roles

| Role | Scope |
| --- | --- |
| `learner` | Own learner profile, sessions, responses, evidence and progress |
| `content_author` | Authoring and draft content operations |
| `reviewer` | Review and approval of content; may not publish unless separately authorized |
| `administrator` | Account administration and operational configuration |

Roles are explicit grants. There is no implicit “role hierarchy” in which a
higher role automatically inherits every lower-role resource permission.
Resource ownership is checked separately from role.

AI and internal automation are **not** human roles. They use separate service
identities with least-privilege scopes. An AI service identity cannot authenticate
as a learner or administrator.

### 6.2 Ownership enforcement

- Every learner resource query is scoped by the authenticated `learner_id`.
- A path or body `learner_id` is never trusted for authorization.
- Staff access requires an explicit permission and is audited.
- Cross-learner access returns `404` where revealing existence would leak data,
  or `403` where the resource is already known to the caller. The choice must be
  consistent per endpoint and documented in the contract.

---

## 7. Security controls

### 7.1 Password policy

- Minimum 12 characters; maximum at least 128.
- No composition rules that encourage predictable substitutions.
- Reject known-breached or common passwords when a local blocklist is available.
- Argon2id with parameters meeting current OWASP guidance. A starting point is
  64 MiB memory, 3 iterations and 1 lane; benchmark on target hardware and record
  the chosen parameters.
- Store the algorithm and parameters in the PHC string so they can be upgraded
  without invalidating old hashes.
- Rehash on successful sign-in when the stored parameters are below policy.

### 7.2 Enumeration protection

- Registration, sign-in and password recovery return generic responses.
- Unknown-email sign-in performs a dummy password verification.
- Response timing should not trivially distinguish known from unknown accounts.
- Recovery emails are sent only when an account exists; the API response does
  not vary.
- Error codes are stable but do not include “email not found”.

### 7.3 Rate limiting and abuse control

Apply limits at both IP and account/email scope:

| Endpoint class | Suggested baseline |
| --- | --- |
| Guest creation | 10 per hour per IP |
| Registration | 5 per hour per IP |
| Sign-in | 10 per 15 minutes per IP and per account |
| Password recovery | 5 per hour per IP and per email |
| Password reset | 5 per hour per IP and per token |

Limits are configurable and must return `429 too_many_requests` with
`Retry-After`. Rate limiting must not create an account-enumeration oracle.

### 7.4 Audit events

Write authentication events to the existing append-only `audit_events` table or a
dedicated auth audit table with equivalent guarantees. Record:

- guest created;
- account registered;
- sign-in succeeded/failed;
- sign-out;
- session revoked;
- guest converted;
- password recovery requested/completed;
- role or account-status changed;
- suspicious rate-limit or CSRF rejection.

Never record passwords, raw tokens, token hashes, reset tokens or full
`Authorization` headers. Include request ID and a coarse client context where
useful.

### 7.5 Secrets and configuration

- Signing/pepper secrets, if used, come from the environment or a secret store.
- No secret is committed to the repository.
- Configuration validation fails closed when a required secret is missing in
  production.
- Key rotation is documented before production.

---

## 8. API surface

The following paths are the proposed contract. They are **not implemented** and
are not in `contracts/openapi/quira.v1.json`.

| Method | Path | Auth | Purpose |
| --- | --- | --- | --- |
| POST | `/api/v1/auth/guest` | None | Create a guest learner and session |
| POST | `/api/v1/auth/register` | None | Register an email/password account |
| POST | `/api/v1/auth/sign-in` | None | Authenticate and create a session |
| POST | `/api/v1/auth/sign-out` | Bearer | Revoke the current session |
| GET | `/api/v1/auth/session` | Bearer | Return the current identity and expiry |
| GET | `/api/v1/auth/sessions` | Bearer | List the learner's active sessions |
| DELETE | `/api/v1/auth/sessions/{session_id}` | Bearer | Revoke one session |
| POST | `/api/v1/auth/guest/convert` | Bearer (guest) | Convert the current guest in place |
| POST | `/api/v1/auth/password/forgot` | None | Request a reset token |
| POST | `/api/v1/auth/password/reset` | None | Set a new password with a reset token |

Common responses:

- `201` for guest/account creation where a resource is created;
- `200` for sign-in/sign-out/identity reads;
- `400 invalid_request` for malformed input;
- `401 unauthenticated` for missing/expired/revoked credentials;
- `403 forbidden` for authenticated but unauthorized access;
- `409 conflict` for an email already linked to another learner during
  conversion;
- `422 validation_failed` for password-policy or domain validation failures;
- `429 too_many_requests` with `Retry-After`;
- `503 service_unavailable` when the identity store is unavailable.

All errors use RFC 9457 Problem Details and a stable `code`.

---

## 9. Data model and migration plan

The implementation requires a new forward migration. Do **not** edit the
already-applied domain migration in place. Candidate tables:

- `accounts`;
- `external_identities`;
- `auth_sessions`;
- `password_reset_tokens`;
- optional `auth_attempts` or rate-limit state if not kept in the deployment
  edge.

`learner_profiles` remains the canonical learner table. `audit_events` remains
the audit record unless a dedicated auth audit table is justified.

Required constraints:

- unique normalized email on active accounts;
- unique session token hash;
- unique reset token hash;
- `expires_at > created_at`;
- revoked/used timestamps are nullable and set once;
- foreign keys restrict deletion rather than cascading learner history;
- no plaintext credential, token or reset secret column.

The migration must be applied to a disposable native PostgreSQL instance and
covered by the gated contract test before learner endpoints are exposed.

---

## 10. Guest conversion semantics

The conversion is an identity operation, not a new learner creation.

1. Authenticate the guest session.
2. Validate the email and password.
3. Confirm the email is not already attached to another learner.
4. Create the account linked to the existing `learner_id`.
5. Keep the existing learner profile and all educational records.
6. Rotate or retain the session according to policy.
7. Record an audit event.

If the email already exists, do not merge automatically. Return `409` and direct
the learner to sign in to the existing account. A future merge workflow must
define how conflicting evidence, sessions and progress are reconciled; silent
merging would corrupt the learner record.

Guest conversion must be idempotent. A retry with the same idempotency key and
the same guest must not create a second account or a second learner profile.

The account creation, learner linkage and session update occur in one database
transaction. A partial failure must roll back the account and leave the guest
session usable. If the response is lost after commit, the retry returns the
already-converted account rather than a duplicate. The API must distinguish:

- a safe retry of a completed conversion;
- a conflicting email that belongs to another learner (`409`);
- an expired or invalid guest session (`401`);
- a validation failure (`422`).

No failure path may create an orphan account, detach existing evidence or
silently merge two learner records.

---

## 11. Offline and mobile considerations

- Guest creation requires connectivity because the canonical learner ID is
  server-owned. The app may offer a local-only trial, but it must not claim that
  a server-backed learner exists until creation succeeds.
- A cached session may allow limited offline access to already-downloaded
  content, but the server remains authoritative for identity and evidence.
- Offline responses are queued with the learner ID and client idempotency key.
  When connectivity returns, the server validates the session and ownership
  before accepting them.
- If a session expires while offline, queued work must not be silently
  reassigned to another learner. The app must re-authenticate the same learner
  or preserve the queue for later recovery.
- Tokens are never included in outbox payloads or logs.

---

## 12. Failure modes

| Failure | Required behaviour |
| --- | --- |
| Unknown email at sign-in | Generic invalid-credentials response; dummy hash verification |
| Wrong password | Same generic response; rate-limit accounting |
| Expired session | `401`; client re-authenticates or creates/claims a guest |
| Revoked session | `401`; no reuse |
| Duplicate registration email | Generic accepted response; no account enumeration |
| Reset token reused/expired | Generic invalid-token response; no account details |
| Guest conversion email conflict | `409`; require sign-in to existing account |
| Auth store unavailable | `503`; fail closed |
| CSRF token missing on cookie request | `403`; no state change |
| Rate limit exceeded | `429` with `Retry-After` |
| Cross-learner resource request | Deny and audit; do not trust client learner ID |

---

## 13. Security tests

The implementation is not complete until these are automated and run against a
native PostgreSQL instance:

| Area | Required tests |
| --- | --- |
| Password hashing | Argon2id PHC string, no plaintext, rehash-on-sign-in below policy, policy rejection |
| Session tokens | 256-bit randomness, only hash stored, no token in logs/audit, expiry and idle expiry, revocation on next request |
| Sign-in | Correct credentials succeed; wrong password, unknown email and disabled account return the same generic response; dummy verification runs for unknown email |
| Enumeration | Registration, sign-in and recovery response shape/timing do not disclose account existence |
| Registration | Duplicate email does not reveal existence; normalization and uniqueness hold under concurrency |
| Recovery | Single-use token, expiry, hash-only storage, session revocation after reset, generic responses |
| Guest | Guest creation, guest ownership enforcement, conversion preserves learner ID and evidence |
| Guest conversion | Idempotent retry, duplicate email conflict, rollback on partial failure, no silent merge |
| Authorization | Cross-learner access denied, client-supplied learner ID ignored, staff access audited |
| Rate limiting | Limits applied per IP and per account, `429` with `Retry-After`, no enumeration oracle |
| CSRF/cookies | Cookie-backed state-changing request without a valid CSRF token is rejected; bearer clients unaffected |
| Audit | Auth events recorded without passwords, raw tokens, token hashes or reset tokens |
| Migration | Forward migration applies cleanly; constraints and uniqueness are enforced on native PostgreSQL |

A unit test with a mock store is not sufficient evidence for session, rate-limit
or migration behaviour. Those require the real database path.

---

## 14. Implementation status and gates

| Capability | Status |
| --- | --- |
| Auth direction and this specification | Approved 2026-11-27 |
| Auth module, routes, middleware | Not implemented |
| Account/session/reset tables | Not implemented |
| Argon2id password hashing | Not implemented |
| Guest creation and conversion | Not implemented |
| Session revocation and expiry | Not implemented |
| Rate limiting, enumeration protection, CSRF | Not implemented |
| Auth audit events | Not implemented |
| OpenAPI auth contract | Not implemented |
| Native PostgreSQL migration/test | Not executed for auth tables |

**Gate:** no learner endpoint may be exposed until the auth implementation is
complete, the migration is applied to native PostgreSQL, the auth contract tests
pass, and the security controls above are exercised. A design document is not
evidence that authentication works.

---

## 15. Non-goals for the first implementation

- Managed authentication provider integration.
- Social/OAuth sign-in (the mapping boundary is reserved, not implemented).
- Phone/SMS sign-in.
- Passwordless magic links.
- Cross-account learner-record merging.
- Biometric authentication as a server-side identity mechanism.
- JWT access tokens as the default session format.

These may be added later only with an explicit decision. They must not be
silently implied by the provider-mapping table.

---

## 16. References

- [D-020](../../DECISIONS.md) — native authentication decision.
- [ADR 0016](../adr/0016-native-authentication.md) — accepted direction.
- [ADR 0015](../adr/0015-jwt-authentication.md) — proposed JWT model, not
  adopted.
- [ARCHITECTURE.md](../../ARCHITECTURE.md) — identity module boundary.
- [ROADMAP.md](../../ROADMAP.md) — implementation sequence.
