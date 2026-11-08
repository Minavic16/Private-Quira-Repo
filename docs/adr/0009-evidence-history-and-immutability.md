# ADR 0009 — Evidence history and immutability

- **Status:** Accepted
- **Date:** 2026-10-30
- **Deciders:** Quira engineering

## Context

Educational decisions are cumulative. A mastery judgement, diagnosis or
intervention is only defensible if the evidence available at the time can be
reconstructed. A learner may also correct a response, or a reviewer may correct an
interpretation, without implying that the earlier record never existed.

The product does not need full event sourcing. Current state — a session status,
a current hypothesis, an active intervention — is naturally mutable.

## Decision

Use ordinary mutable tables for current state and append-only tables for the
records that justify decisions:

- `question_versions`
- `assessment_criteria`
- `responses` once submitted or voided
- `response_interpretations`
- `evidence_records`
- `mastery_evaluations`, `mastery_dimension_evaluations`, `mastery_evidence`
- `hypothesis_evidence`, `diagnostic_finding_evidence`
- `entity_status_transitions`
- `audit_events`

Corrections create a new row with `supersedes_id`. A partial unique index allows
at most one successor. PostgreSQL triggers reject `UPDATE` and `DELETE` on the
append-only tables. Server-side foreign keys use `RESTRICT`; there is no cascade.

No global event log, projection framework or replay requirement is introduced.

## Consequences

**Positive**

- Historical evidence and decisions remain inspectable.
- An evaluation can be explained using the exact evidence it cited.
- Accidental or malicious edits are blocked at the database boundary.
- Current-state queries remain simple.

**Negative**

- More rows and more explicit queries for “latest” or “active” records.
- Application code must follow supersession rules; a trigger cannot infer intent.
- Storage grows monotonically until a retention policy exists.

**Mitigations**

- Views/filters exclude superseded records from active summaries.
- Contract tests assert the presence of append-only triggers.
- Retention and deletion policy remains an explicit future decision.

## Alternatives considered

1. **Mutable rows with an audit log.** Rejected as the primary mechanism: the
   justification would live outside the evidence table and could drift.
2. **Global event sourcing.** Rejected: disproportionate complexity for Phase 2;
   most current state is naturally relational.
3. **Soft delete only.** Rejected: deletion still removes records from normal
   reads and does not express correction.
