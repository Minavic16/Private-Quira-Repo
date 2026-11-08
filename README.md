# Quira

Quira is an AI-powered adaptive learning system for learners preparing for
examinations such as JAMB UTME and WAEC. It is designed around evidence of
understanding, not question counts, streaks or a single mastery percentage.

This repository is at the **Phase 2 domain foundation**. It contains the
monorepo, a Rust backend with educational domain contracts and a PostgreSQL
schema, read-only curriculum endpoints, a Flutter skeleton with SQLite offline
foundations, the preserved React design prototype, documentation and contracts.
It does **not** contain the learning engine, AI integration, authentication or
offline sync.

See [`PROJECT_CONTEXT.md`](PROJECT_CONTEXT.md) for the product vision,
[`docs/domain/`](docs/domain/) for the educational model and
[`docs/phases/PHASE_2.md`](docs/phases/PHASE_2.md) for exactly what was verified.

## Repository map

```text
apps/mobile/          Flutter production application skeleton
apps/ui-prototype/    Approved static HTML design reference (onboarding + app screens)
apps/web-prototype/   Earlier React design and behaviour reference
services/api/         Rust backend monolith
contracts/            Language-neutral HTTP contracts
infra/                Local PostgreSQL compose
evals/                AI evaluation harness and datasets (Phase 3)
docs/                 ADRs, phase records and archive
```

## Quick start

### Rust API (no database required)

```bash
cd services/api
cargo run
# GET http://127.0.0.1:8080/health/live
# GET http://127.0.0.1:8080/api/v1/meta
# /health/ready returns 503 until PostgreSQL is configured
```

### PostgreSQL and migrations

Requires Docker or Podman. From the repository root:

```bash
make db-up
cd services/api
export DATABASE_URL='postgres://quira:quira@127.0.0.1:5432/quira?sslmode=prefer'
cargo run --bin migrate
cargo run
```

### Static UI prototype (current design reference)

Open `apps/ui-prototype/onboarding.html` in a browser, or serve the folder:

```bash
cd apps/ui-prototype
python3 -m http.server 8080   # http://localhost:8080/onboarding.html
node --test tests/            # onboarding rules and structure checks
```

This is a design prototype, not the production client. Its illustrative data
is not connected to the API.

### Earlier React prototype

```bash
cd apps/web-prototype
npm install
npm run dev        # http://localhost:5173
```

### Flutter

Requires Flutter 3.27+ and Android tooling:

```bash
cd apps/mobile
flutter pub get
flutter analyze
flutter test
flutter run --dart-define=QUIRA_API_BASE_URL=http://10.0.2.2:8080/api/v1
```

The Android runner has not been generated yet because Flutter is unavailable in
the current environment. See [`apps/mobile/README.md`](apps/mobile/README.md).

## Verification at Phase 2

| Check | Result |
| --- | --- |
| Rust `cargo fmt --check` | Passed |
| Rust `cargo check --all-targets` | Passed |
| Rust Clippy, warnings denied | Passed |
| Rust tests | 83 library, 6 contract, 9 educational edge-case tests passed |
| Live PostgreSQL test | **Skipped — no `TEST_DATABASE_URL`/PostgreSQL** |
| PostgreSQL migration execution | **Not run — PostgreSQL/Docker absent** |
| API smoke test without PostgreSQL | Passed: live/meta 200, ready and curriculum 503, malformed UUID 400, request IDs preserved |
| OpenAPI JSON | Parsed; version 0.2.0; 8 paths |
| Static SQLite schema | SQL executed with Python `sqlite3`; Flutter/Dart still unverified |
| Prototype typecheck / tests / build | Preserved from Phase 1; not changed in Phase 2 |
| Flutter analyze / tests | **Not run — SDK absent** |
| CI workflow | **Authored, not executed here** |

## Documentation

- [Project context](PROJECT_CONTEXT.md)
- [Architecture](ARCHITECTURE.md)
- [Roadmap](ROADMAP.md)
- [Decisions](DECISIONS.md)
- [Development guide](DEVELOPMENT.md)
- [Domain model](docs/domain/DOMAIN_MODEL.md)
- [Entity relationships](docs/domain/ENTITY_RELATIONSHIPS.md)
- [Learner evidence model](docs/domain/LEARNER_EVIDENCE_MODEL.md)
- [Assessment model](docs/domain/ASSESSMENT_MODEL.md)
- [Mastery model](docs/domain/MASTERY_MODEL.md)
- [Domain contracts](docs/domain/DOMAIN_CONTRACTS.md)
- [Deployment guide](docs/DEPLOYMENT.md)
- [ADRs](docs/adr/)
- [Phase 0 record](docs/phases/PHASE_0.md)
- [Phase 1 record](docs/phases/PHASE_1.md)
- [Phase 2 record](docs/phases/PHASE_2.md)

## Scope discipline

Do not begin Phase 3 without approval. Do not turn Quira into a conventional CBT
application, treat AI as a chatbot, or present activity as mastery. The domain
foundation exists so the learning engine can be built on explicit educational
contracts.
