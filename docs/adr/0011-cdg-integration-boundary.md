# ADR 0011 — CDG integration boundary

- **Status:** Accepted
- **Date:** 2026-10-30
- **Deciders:** Quira engineering

## Context

GLM Academy's Curriculum Dependency Graph is an external, unfinished asset. Quira
needs prerequisite and curriculum relationships, but it must not fabricate missing
structure or couple its domain to an unstable storage format.

The historical Phase 2 record states that the Mathematics export at
`examples/math_cdg_v2.json` was inspected before the schema was frozen. That file
is **absent from the repository and Git history**, so the inspection is not
reproducible from this checkout. The record reported 450 entities (103 knowledge
components, 99 task models, 162 methods, 82 items, 3 subjects and 1
misconception), 725 reified claims, 359 evidence records and 86 sources. It
reported no `CurriculumFramework` or `CurriculumItem` rows and therefore no
usable topic hierarchy for Quira's model.

## Decision

Quira owns its curriculum model: source, subject, topic, objective, competency and
objective prerequisite. External CDG records are referenced through
`curriculum_external_refs` with:

- one source row;
- external entity type and ID;
- exactly one local target;
- mapping status `verified`, `inferred` or `unverified`;
- confidence (required for `verified`);
- JSON provenance.

The export is not copied wholesale. Missing rows remain missing. No topic
hierarchy is synthesized from absent framework/item records. Biology CDG work is
not started without explicit authorization.

## Consequences

**Positive**

- Quira can evolve its curriculum schema without importing the CDG storage model.
- Mappings are explicit about verification and uncertainty.
- Missing external structure cannot silently become a false curriculum claim.
- A future importer can be added behind the existing boundary.

**Negative**

- Some CDG content is not directly queryable through Quira tables.
- Mapping is manual or adapter-driven work rather than a bulk clone.
- The external source's incompleteness limits what Phase 2 can populate.

**Mitigations**

- Keep source version/hash and provenance on every import.
- Add importer tests with real, versioned fixtures when authorised.
- Do not claim official exam alignment without documentary evidence.

## Alternatives considered

1. **Adopt the CDG tables directly.** Rejected: unfinished, external and shaped
   around a different model.
2. **Generate a topic hierarchy from the export.** Rejected: the data does not
   contain the required framework/item rows.
3. **Hard-code a Mathematics curriculum now.** Rejected: would fabricate
   alignment and bypass provenance.
