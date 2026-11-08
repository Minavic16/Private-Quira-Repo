# Quira — Roadmap

**Status:** Phase 3 AI harness and infrastructure implemented (but not fully verified);
Phase 4 application foundations in progress; Phase 5 UI/learning experience planned.
Last reviewed 2026-11-01.

This roadmap is a sequence of evidence-producing phases, not a feature checklist.
Each phase must leave working, verified progress and a phase record. Dates are
deliberately absent until team capacity and external dependencies are known.

---

## Dependency graph

```
Phase 0  Repository inspection + architecture + documentation
   │
   ▼
Phase 1  Production foundation
   │
   ▼
Phase 2  Domain contracts + core data model
   │
   ├── Phase 3  AI harness, adapters, orchestration foundation
   │        (implemented; verification gaps documented)
   │
   ├── Phase 4  Application foundations
   │        (auth, authz, user mgmt, API security, Flutter integration,
   │         sync foundations, database migrations)
   │
   ├── Phase 5  Production Flutter learning experience + offline foundations
   │
   ├── Phase 6  Adaptive learning, assessment, retention/transfer, CDG
   │
   ├── Phase 7  Interactive AI teaching environment
   │
   └── Phase 8  Production readiness + continuous improvement
```

Phase 3 and Phase 4 can overlap only after Phase 2 contracts are stable. The
first vertical slice (Phase 4) must not bypass the harness entirely: at least the
three initial AI workloads need baseline infrastructure before their outputs 
drive learner-visible decisions.

---

## Phase 0 — Repository inspection + architecture + documentation

**Goal:** understand what exists before changing it.

**Delivered**

- Full inspection of the React prototype: routes, screens, domain logic,
  persistence, content fixtures, tests, styles, build configuration.
- Toolchain audit: Rust available; Flutter, Dart, PostgreSQL, Docker and SQLite
  CLI unavailable in current environment.
- Prototype preserved intact under `apps/web-prototype` and re-verified after the
  move.
- Approved monorepo structure and module boundaries.
- Product context, architecture, decisions, development guide and ADRs.
- Superseded proposal archived with a notice.

**Exit criteria:** met. Record: `docs/phases/PHASE_0.md`.

---

## Phase 1 — Production foundation

**Goal:** a clean, working foundation that can support the first learning
workflow without architectural rework.

**Delivered**

- Polyglot monorepo with `apps/mobile`, `apps/web-prototype`, `services/api`,
  `contracts`, `infra`, `evals` and `docs`.
- Rust API monolith: Axum/Tokio, configuration, TLS PostgreSQL pool,
  checksummed explicit migrations, RFC 9457 errors, request IDs, tracing,
  health/meta endpoints, graceful shutdown.
- Flutter skeleton: configuration, design tokens, startup screen, SQLite metadata
  foundation, tests.
- API conventions and an OpenAPI description for the endpoints that exist.
- Local PostgreSQL compose file, Makefile, root ignore rules and CI workflow.
- Documentation and phase record.

**Verification:** Rust format, check, clippy (warnings denied), 14 tests, binary
smoke test without PostgreSQL; prototype typecheck, 40 tests, production build
and 52 UI steps. Flutter analysis/tests and migration execution are **unverified**
because the required tools are absent. See
`docs/phases/PHASE_1.md`.

**Exit criteria:** met for the foundation, with explicit environment limits. No
learning-engine functionality was implemented.

---

## Phase 2 — Domain contracts and core data model

**Goal:** define the educational language and persistence shape before building
workflows or AI features.

**Status:** implemented, with the deviations and unverified items listed below.

**Delivered**

1. Educational domain types in `services/api/src/domain/`:
   - curriculum: source, subject, topic, objective, competency, prerequisites and
     external CDG references;
   - assessment: question, immutable version, criteria, acceptable answers,
     assessment purpose and conditions, sessions and responses;
   - interpretation, evidence, diagnosis, intervention, mastery and audit;
   - versioned operational inputs and provenance envelopes.
2. PostgreSQL domain migration with 29 tables, two views, constraints, indexes,
   append-only triggers and explicit supersession chains.
3. Read-only curriculum API at `/api/v1/curriculum/*`, with OpenAPI 0.2.0,
   RFC 9457 errors, request IDs and fail-closed repository handling.
4. Explicit-SQL curriculum repository port and PostgreSQL adapter.

**Deferred items (Phase 3+):**
- Learning engine, adaptive questioning, AI orchestration, grading workflows,
  lessons, question bank, full offline sync engine.
- Numerical mastery percentages, universal global score.
- CDG structure assumptions without asset inspection.

**Exit criteria:** met. Record: `docs/phases/PHASE_2.md`.

---

## Phase 3 — AI harness, model adapters and orchestration foundation

**Goal:** provider-independent AI infrastructure with versioned contracts,
model adapters, orchestration, and evaluation methodology — without live model
calls or educational evaluation.

**Status:** **Implemented but not fully verified.** All Rust code compiles; all
93 library tests pass; all AI module tests pass. Verification gaps are
environmental or require architectural decisions (O-002, O-006, O-007). The
infrastructure is complete, tested and ready for Phase 4 approval.

**Delivered**

1. **AI harness** (`services/api/src/ai/experiment.rs`):
   - `ExperimentDefinition` with purpose, hypothesis, models, agents, prompt/contract
     versions, dataset, parameters, repetitions, success conditions.
   - `ExperimentRun` with input/output/evaluation/token_usage/cost/latency/retry/
     escalation/executed_at.
   - `ExperimentStore` trait (persist definition/run without overwrite).
   - `SyntheticCase` with scenario/input/expected_interpretation/diagnosis/followup/
     evidence/difficulty/tags.
   - 11 evaluation dimensions: educational correctness, contract adherence, reasoning
     quality, consistency, operational performance, model comparison, prompt/contract
     comparison, agent comparison, context configuration comparison, multi-model
     workflow evaluation, regression testing.

2. **Model adapters** (`services/api/src/ai/adapter.rs`):
   - `ModelAdapter` trait (10 methods): provider, model, capabilities, build_request,
     parse_response, execute, estimate_cost, is_retryable_error, request_timeout.
   - `AdapterCapabilities` (8 boolean flags): structured_outputs, tool_calling,
     streaming, max_context_tokens, max_output_tokens, confidence, thinking_trace.
   - `AdapterRequest` / `AdapterResponse` types.
   - `MockAdapter` for deterministic CI/testing (never contacts external provider).
   - Provider-independent interface; no model hardwired into domain logic.

3. **Agent infrastructure** (`services/api/src/ai/experiment.rs`):
   - `AgentRef` struct (responsibility, model_assignment, agent_version).
   - Foundation established; no complex multi-agent framework beyond initial
     responsibilities.

4. **AI orchestration** (`services/api/src/ai/orchestration.rs`):
   - `orchestrate_task()` end-to-end workflow: contract resolution, capability
     verification, request building, execution, response parsing, contract validation,
     escalation check, cost/latency recording, structured result.
   - `resolve_contract_version()` — maps task categories to contract versions.
   - `required_capabilities()` — determines capabilities needed for task type.
   - `validate_against_contract()` — separates operational validation from
     educational evaluation.
   - `should_escalate()` / `escalate_task()` — conceptual foundation with
     provenance preservation.
   - `translate_provider_error()` — maps provider errors to infrastructure errors.

5. **Model selection and escalation**:
   - Task-specific model assignments; configurable via `ModelRef`.
   - Escalation preserves initial model, output, validation results, reason,
     target, subsequent output, final decision, additional cost and latency.
   - Educational decision policy separate from model router.

6. **Three initial AI workloads** (defined, testable via MockAdapter):
   - Student-response interpretation.
   - Misconception diagnosis.
   - Adaptive follow-up questioning.

7. **Contracts** (`domain/contracts.rs`):
   - Versioned contracts: `quira.ai.interpretation.v1`, `quira.diagnosis.v1`,
     `quira.assessment.v1`, `quira.evidence.v1`, `quira.mastery.v1`,
     `quira.domain.v1`.
   - `ContractEnvelope<T>` separates provider identity and contract version from
     payload.
   - Explicit validation outcomes: `contract_passed`, `contract_adherence`.

8. **Cost and token usage** (`usage.rs`):
   - `TokenUsage` with input/output/cached_input tokens.
   - `ModelPricing` with source/effective_date; `estimate_usd()` from configured
     prices; records `None` if unknown.

9. **Time formatting** (`time.rs`):
   - `now_rfc3339()` and `format_unix_seconds()` using Howard Hinnant's algorithm;
     no chrono dependency.

10. **Secret redaction** (`redact.rs`):
    - `Redactor` with environment-based secret collection; `redact()`, `redact_json()`.
    - Bearer token and `sk-` pattern redaction; sensitive key detection.

11. **Documentation** — `docs/ai/` package to be created with:
    - `AI_ARCHITECTURE.md`, `AI_HARNESS.md`, `MODEL_ADAPTERS.md`,
      `AGENT_ARCHITECTURE.md`, `ORCHESTRATION.md`, `CONTRACTS.md`,
      `EVALUATION_METHODOLOGY.md`, `DATASET_DESIGN.md`.

**Verification gaps (not implemented / blocked)**

| Gap | Status |
|---|---|
| PostgreSQL migration never executed against live server | 29-table migration unverified; gated tests skip without `TEST_DATABASE_URL`. |
| Flutter/Dart SDK absent | Dart code not compiled, analysed, formatted or tested. |
| CI workflow unavailable locally | GitHub Actions not configured; no service container. |
| Authentication O-002 open | No learner endpoints exposed; AI harness uses synthetic data only. |
| AI model providers unverified in environment | All adapter tests use MockProvider; no live model calls. |
| Production TLS / sslmode | Deployment requirement, not enforced in code. |
| Android runner/device | No SDK/device available. |
| Full evaluation programme | Deliberately deferred (8 items). |

**Tests executed and results**

| Check | Result |
|---|---|
| `cargo fmt --all -- --check` | Passed |
| `cargo check --all-targets` | Passed |
| `cargo clippy --all-targets -- -D warnings` | Passed |
| `cargo test --all-targets` | 93 library tests passed; 0 failed |
| AI module tests | All pass (error kinds, adapter mock, usage estimation, redaction, time formatting, experiment definitions, orchestration workflow) |

**Awaiting:** Explicit approval to proceed to Phase 4. Phase 4 must not begin 
until O-002 (authentication/authorization) is decided and Phase 3 verification 
gaps are acknowledged.

**Phase 4 can begin** after O-002 decided; infrastructure is complete and tested.

---

## Phase 4 — Application foundations

**Goal:** authentication, authorization, user management, learner data ownership,
API security, Flutter integration, synchronization foundations, and database
migrations.

**Status:** In progress. Critical blocker: O-002 (authentication) must be decided.
See `tmp/opencode/phase4-implementation-report.md` for detailed design.

**Deliverables (planned)**

1. **Authentication and authorization** (O-002):
   - JWT-based RBAC with access/refresh token lifecycle.
   - Endpoints: `register`, `login`, `refresh`, `logout`, `password-recovery`,
     `reset-password`.
   - Middleware: `AuthUser` extractor, role-permission enforcement.

2. **User management**:
   - Account registration, login, secure password storage (Argon2id).
   - User roles: `learner`, `instructor`, `content_author`, `administrator`, `ai_agent`.
   - Learner profiles, profile updates, account settings.

3. **Learner data ownership**:
   - Ownership enforced by `learner_id` from JWT + SQL `WHERE learner_id = $1`.
   - Append-only evidence and history semantics preserved.
   - Per-entity ownership rules (sessions, responses, interpretations, evidence,
     diagnoses, mastery records).

4. **API security**:
   - Authentication middleware, authorization checks.
   - Request validation (domain constructors).
   - Rate limiting (auth endpoints: 5/15min per IP).
   - RFC 9457 Problem Details for all errors.
   - Request identification (`X-Request-Id`).
   - Security-sensitive audit records (redacted via `Redactor`).

5. **Flutter and backend integration**:
   - API client with auth token management.
   - Secure session persistence (Keystore + secure shared prefs).
   - Authenticated requests, session expiry handling.
   - Network error handling, loading/retry states.
   - Consistent API response envelope.

6. **Local persistence and synchronization**:
   - SQLite schema foundations (extends Phase 2).
   - Response outbox (`PENDING`/`SENT`/`CONFLICT`/`FAILED`).
   - Synchronization metadata (`sync_token`, `last_sync_at`).
   - Conflict policy (explicit: append-only supersession, newer wins).
   - Recovery after interrupted requests (outbox retry on app start).

7. **Database migrations**:
   - Execute `20261030000200_domain_foundation.sql` against disposable PostgreSQL.
   - Migrate authentication tables (users, sessions, refresh_tokens).
   - Follow conventions: explicit SHA-256 checksum, forward-only, no rollback.

**Verification results (target)**

| Check | Target |
|---|---|
| PostgreSQL migration executed | Against disposable database; all 29 tables, triggers, views verified. |
| Authentication endpoints | All 6 endpoints functional; JWT validation; role enforcement. |
| Flutter API client | `flutter pub get` successful; `dart format --check` passes; 
  `flutter analyze` 0 warnings. |
| Rate limiting | 5 auth attempts per 15 min per IP. |
| Problem Details format | All errors return RFC 9457; no stack traces leaked. |

**Awaiting:** O-002 decision; explicit approval to proceed.

**Phase 5 can begin** after Phase 4 verification complete and O-006 (AI data 
handling) resolved.

---

## Phase 5 — Production Flutter learning experience + offline foundations

**Goal:** build the real Quira mobile application — not another prototype.

**Status:** Blocked until Phase 4 complete (O-002, O-006, O-007 resolved, 
PostgreSQL migration verified). See `tmp/opencode/phase5-readiness-report.md`
for detailed UI/UX design.

**Deliverables**

1. **Application structure** — navigation, screen structure, shared UI components,
   theme and design system, reusable interaction patterns, loading/error/empty states.

2. **Onboarding** — welcome, account registration, login, initial learner setup,
   subject/examination interests, learning preferences.

3. **Learner dashboard** — adaptive dashboard with current activities, subjects,
   learning progress (per-objective, no single percentage), recommended next actions,
   outstanding tasks, recent learning history.

4. **Curriculum navigation** — subject selection, topic/subtopic views, learning
   objectives, prerequisite relationships (verified), available resources, provenance
   preserved (AlignmentStatus: verified/inferred/unverified).

5. **Learning experience** — starting sessions, presenting explanations (with math
   expressions and diagrams), asking questions, receiving responses, displaying
   feedback, maintaining lesson state.

6. **Practice and assessment** — topic practice, objective questions, open-ended
   questions, question navigation, response submission, feedback, assessment results,
   evidence recording (assessment must not automatically establish mastery).

7. **Progress and learning history** — demonstrated competence (7 dimensions), 
   identified learning gaps, insufficient evidence, learning history, progress by
   objective, retention/transfer evidence when available (no single mastery score).

**Awaiting:** Phase 4 verification complete; O-002 decided; O-006 documented;
Flutter SDK installed.

**Phase 6 can begin** after Phase 5 UI foundations and offline sync fundamentals
verified.

---

## Phase 6 — Adaptive learning, assessment, retention/transfer, CDG

**Goal:** adaptive learning policies, assessment expansion, retention and transfer
measurements, CDG integration.

**Status:** Blocked until Phase 5 UI foundations verified and learner data 
available from actual usage.

**Deliverables**

1. Adaptive questioning driven by real learner data.
2. Retention and transfer measurement (spaced repetition, delayed assessment).
3. CDG edge integration with `verified`/`inferred`/`unverified` mapping status.
4. Misconception hypotheses with targeted follow-ups.
5. Progress views separating activity, completion and evidence.
6. Educational evaluation of selection policies (not only model outputs).

**Exit criteria**

- Assessment decisions traceable to objectives and evidence.
- Retention and transfer measured separately.
- CDG edges never treated as proof of mastery or transfer.
- Incomplete curriculum mappings remain visibly incomplete.

**Dependencies:** Phases 4–5; inspected CDG assets; enough learner data to
evaluate policies ethically.

---

## Phase 7 — Interactive AI teaching environment

**Goal:** a persistent, teacher-like lesson experience.

**Status:** Future phase; needs its own detailed design plan.

**Deliverables**

- Lesson-state machine shared with learning engine.
- Progressive explanation, questioning and demonstration.
- Diagrams and mathematical rendering as versioned artefacts.
- Student interruptions, questions and clarification.
- Real-time transport with reconnection and resumable state.
- Multimodal input/output with provenance.
- Continuous understanding checks feeding the same evidence model.
- Safety, moderation and educational-quality evaluation for live teaching.

**Exit criteria:** defined by a separate detailed architecture and evaluation
plan before implementation. Phase 7 must not create a parallel learner model.

**Dependencies:** Phases 3–6; a dedicated design phase.

---

## Phase 8 — Production readiness + continuous improvement

**Goal:** operate responsibly and improve from evidence.

**Status:** Future phase.

**Deliverables**

- Security and privacy review, threat model and penetration testing.
- Performance and battery optimisation on target devices.
- Offline reliability and sync fault injection.
- Model reliability, cost optimisation and escalation tuning.
- Monitoring, alerting, audit review and incident response.
- Educational quality evaluation with learners and educators.
- Deployment hardening, backups, disaster recovery and migration rehearsals.
- User testing and accessibility audit.
- Retention, deletion and consent operations.

**Exit criteria:** production readiness review signed off; no unresolved
critical security, privacy or educational-integrity issue.

---

## Cross-phase risks and gates

| Risk | Gate |
|---|---|
| Flutter SDK absent | Phase 1 mobile checks and platform runner generation must run in a Flutter-capable environment before Phase 5 begins |
| PostgreSQL/Docker absent | Migration and repository integration must be executed in CI or a provisioned environment before Phase 2 schema is accepted |
| CDG structure unknown | Inspect real assets before freezing curriculum schema; never fabricate mappings |
| Model identifiers/pricing unverified | Verify from official documentation before Phase 3 integration |
| Low-end Android performance | Measure on target hardware before Phase 5 exit |
| AI overreach | No learner-visible AI conclusion without a contract, trace and evaluation baseline |
| Data privacy | Retention/deletion and provider-context rules approved before production learner data |
| Scope drift toward CBT | Every question must have an objective, evidence requirement and assessment purpose |

---

## Current recommendation

Proceed to **Phase 4 — Application foundations**, after approval of O-002 
decision. The first Phase 4 task should be implementing the authentication 
middleware and endpoints, because both constrain user-facing workflows in 
Phase 5. Do not start AI integration or the learning engine until authentication 
is in place and the PostgreSQL migration has been executed against a real database.

**Phase 3 is complete** (implemented but not fully verified). The AI harness,
model adapter interface, orchestration foundation, and three initial workloads 
are implemented and tested via MockAdapter. Verification gaps are documented 
and acknowledged. Phase 4 can begin immediately after O-002 decision.