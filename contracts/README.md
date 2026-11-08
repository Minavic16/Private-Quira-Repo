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

- `GET /health/live`
- `GET /health/ready`
- `GET /api/v1/meta`
- `GET /api/v1/curriculum/subjects`
- `GET /api/v1/curriculum/subjects/{subject_id}`
- `GET /api/v1/curriculum/topics/{topic_id}`
- `GET /api/v1/curriculum/objectives/{objective_id}`
- `GET /api/v1/curriculum/competencies`
- Problem Details for 400, 404 and 503

No learner, response, evidence, diagnosis, intervention, mastery or AI endpoint
is contracted yet. Authentication is undecided (O-002).
