# ADR 0017 — Governed Content Engine

- **Status:** Accepted as direction 2026-11-27; synthetic internal implementation 2026-11-29; production content, staff API, session pinning and native PostgreSQL verification pending
- **Deciders:** Repository owner (consolidated product/architecture direction)

## Context

The Phase 2 schema has curriculum entities and a question/version lifecycle, but
no lesson model, content package, publishing workflow, delivery manifest or
rollback mechanism. A learner cannot learn from an empty curriculum, and a
question bank is not a teaching product. Content edits must not change what a
learner already saw or what their evidence means.

The owner has approved a Content Engine as a first-class subsystem with
structured packages, mandatory provenance, a controlled lifecycle, immutable
published versions, session version pinning, scope-aware delivery, rollback,
dependency management, content CI/CD and Git-backed authoring.

## Decision

1. Treat the Content Engine as a governed subsystem separate from the Learning
   Engine and AI orchestration.
2. Make the structured content package the unit of authoring, validation,
   approval, publishing, delivery and rollback.
3. Require provenance and licensing metadata on every package, including source,
   author, reviewer, AI assistance and external mappings.
4. Enforce the lifecycle `draft → validated → approved → published → deprecated`.
5. Make published versions immutable. Corrections create a new version.
6. Pin package, lesson, question and asset versions to each learning session.
7. Deliver content by explicit scope (curriculum, learner/cohort, locale,
   platform, release channel) with a dependency-complete manifest.
8. Roll back by publishing a prior immutable version; never delete the faulty
   version.
9. Validate dependencies, references, answer keys, provenance, licensing and
   accessibility in a reproducible content pipeline.
10. Use Git or a Git-backed store as the authoring source of truth, with the
    database as the operational publishing record.
11. Prohibit AI from approving, publishing or mutating published content.

The detailed contract is in
[`docs/content/CONTENT_ENGINE.md`](../content/CONTENT_ENGINE.md).

## Consequences

**Positive**

- Content becomes traceable, reviewable and reproducible.
- Learners keep a stable version of a lesson even after a correction.
- Rollback is a controlled operation rather than a database restore.
- Multi-subject breadth can be packaged and delivered without inventing
  curriculum structure.

**Negative / costs**

- New tables, APIs, storage and a publishing pipeline are required.
- Authors and reviewers need tooling and clear roles.
- Immutable published artifacts increase storage and operational discipline.
- Curriculum source and licensing remain a separate open decision (D6/O-010).

**Binding constraints**

- No production content may be published until validation, approval, immutable
  storage and session pinning are implemented and tested.
- A published package cannot be edited in place.
- A package cannot claim coverage or official alignment it cannot evidence.
- Existing question/version tables are a foundation, not the complete engine.

## Alternatives considered

1. **Ad hoc content rows edited in production.** Rejected: no provenance,
   review, rollback or session stability.
2. **AI-generated content published directly.** Rejected: violates educational
   integrity and the approved AI limits.
3. **A separate CMS product.** Rejected for the MVP: adds an external system and
   integration surface before the content contract is stable.
4. **One giant subject bundle.** Rejected as the only model: packages need
   composable scope and dependency closure.

## References

- [D-022](../../DECISIONS.md) — Content Engine decision.
- [Content Engine specification](../content/CONTENT_ENGINE.md).
- [Learning Engine specification](../learning/LEARNING_ENGINE.md).
- [Assessment model](../domain/ASSESSMENT_MODEL.md).
- [D-017](../../DECISIONS.md) — CDG boundary and provenance.
- [ROADMAP.md](../../ROADMAP.md) — implementation sequence.
