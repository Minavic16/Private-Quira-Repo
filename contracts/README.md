# Contracts

Language-neutral contracts shared by the Flutter app, Rust API, evaluation
harness and future clients. Contracts are the source of truth; runtime DTOs are
implementations of them.

## Categories

| Category | Examples | Enforcement |
| --- | --- | --- |
| Operational | JSON schemas, required fields, permissions, allowed actions, state transitions, error shapes | Deterministic validation |
| Educational | Objective alignment, evidence requirements, assessment criteria, allowed diagnosis classes, intervention boundaries, mastery dimensions | Deterministic where representable; reviewed otherwise |
| Reasoning quality | Interpretation correctness, diagnostic reliability, usefulness, consistency, appropriate uncertainty | Substantive evaluation and human review |

Validation proves shape, not educational soundness. A response can satisfy every
schema and still be wrong.

## Layout

```text
contracts/
├── openapi/
│   └── quira.v1.json       HTTP contract for implemented endpoints
└── README.md
```

Only `openapi/quira.v1.json` exists. AI responsibility contracts and shared JSON
Schemas remain deferred; do not create empty contract directories or files before
their educational criteria are defined.

## Versioning

- HTTP major version is in the path (`/api/v1`). Breaking changes require a new
  major path.
- Contract documents carry their own semantic version in `info.version` or a
  `contract_version` field.
- Additive, optional fields are allowed within a major version.
- Removing or changing the meaning of a field is breaking.
- AI contracts, prompts and model identifiers are versioned independently. A
  model change must not silently change an educational contract.
- Every production AI trace records the contract, prompt and model versions used.

## Naming

- JSON members use `snake_case`.
- Timestamps are RFC 3339 UTC with `Z`.
- IDs are opaque strings.
- Errors use RFC 9457 `application/problem+json` with a stable `code`.
- Enumerations are lower `snake_case` unless an established external standard
  says otherwise.

## Validation

```bash
make check-openapi
python3 -m json.tool contracts/openapi/quira.v1.json > /dev/null
```

This checks JSON syntax only. Static contract tests check the declared paths,
`snake_case` properties and migration surface, but full OpenAPI semantic linting
and JSON Schema validation remain deferred. Do not claim the document has been
validated as a complete OpenAPI description.

## Current HTTP coverage

Operational and curriculum:

- `GET /health/live`
- `GET /health/ready`
- `GET /api/v1/meta`
- `GET /api/v1/curriculum/subjects`
- `GET /api/v1/curriculum/subjects/{subject_id}`
- `GET /api/v1/curriculum/topics/{topic_id}`
- `GET /api/v1/curriculum/objectives/{objective_id}`
- `GET /api/v1/curriculum/competencies`

Authentication:

- `POST /api/v1/auth/guest`
- `POST /api/v1/auth/register`
- `POST /api/v1/auth/sign-in`
- `POST /api/v1/auth/sign-out`
- `GET /api/v1/auth/session`
- `GET /api/v1/auth/sessions`
- `DELETE /api/v1/auth/sessions/{session_id}`
- `POST /api/v1/auth/guest/convert`
- `POST /api/v1/auth/password/forgot`
- `POST /api/v1/auth/password/reset`

Learner delivery and Learning Engine:

- `GET /api/v1/content/delivery`
- `POST /api/v1/learning/sessions`
- `GET /api/v1/learning/sessions/{session_id}`
- `POST /api/v1/learning/sessions/{session_id}/baseline`
- `GET /api/v1/learning/sessions/{session_id}/next`
- `POST /api/v1/learning/sessions/{session_id}/responses`
- `POST /api/v1/learning/sessions/{session_id}/steps/{step_id}/complete`
- `POST /api/v1/learning/sessions/{session_id}/pause`
- `POST /api/v1/learning/sessions/{session_id}/resume`
- `POST /api/v1/learning/sessions/{session_id}/complete`
- `GET /api/v1/learning/progress`

Staff content workflow:

- `GET /api/v1/staff/content/packages`
- `POST /api/v1/staff/content/packages`
- `GET /api/v1/staff/content/packages/{package_id}/versions/{version}`
- `POST /api/v1/staff/content/packages/{package_id}/versions/{version}/approve`
- `POST /api/v1/staff/content/packages/{package_id}/versions/{version}/release`
- `POST /api/v1/staff/content/packages/{package_id}/versions/{version}/deprecate`

All learner and staff routes declare `bearerAuth`. The learner id is derived
from the session, never from the request. Staff publishing currently requires
the `administrator` account role; no separate publisher role is provisioned.
Learner schemas omit answer keys and acceptable-answer lists, and a single
response is classified as `insufficient_evidence` rather than mastery.

Problem Details cover 400, 401, 403, 404, 409, 422, 429 and 503. Live AI
execution remains disabled pending O-006 and is not part of this contract.
