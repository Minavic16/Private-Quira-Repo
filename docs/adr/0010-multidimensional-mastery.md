# ADR 0010 — Multidimensional, evidence-linked mastery

- **Status:** Accepted
- **Date:** 2026-10-30
- **Deciders:** Quira engineering

## Context

A single mastery percentage would conflate conceptual understanding with
procedural fluency, application, transfer, retention and independence. It would
also hide whether the evidence is sufficient or conflicting. One correct answer —
even on a difficult question — is not a mastery claim.

Quira needs a representation that can say “insufficient evidence” and
“conflicting evidence” without treating either as an error.

## Decision

Evaluate mastery per learner, objective and explicit dimension:

- conceptual understanding;
- procedural competence;
- application;
- analysis/reasoning;
- transfer;
- retention;
- independence/reliability.

Criteria state required evidence count, required distinct sessions, optional
retention delay and whether transfer context is required. The evaluator:

- uses only conclusive, non-superseded evidence for the same learner and
  objective;
- counts supporting and contradicting evidence separately;
- reports conflict when both exist;
- reports insufficient evidence when the criterion is not met and no decisive
  contradiction exists;
- requires at least two supporting records across two sessions for `mastered`,
  even if a criterion asks for one.

No criteria means insufficient evidence, not mastery. No universal percentage or
global learner score is stored or displayed.

## Consequences

**Positive**

- Mastery claims are traceable to specific evidence and policy.
- One answer cannot become mastery.
- Retention and transfer cannot be inferred from general accuracy.
- Uncertainty and disagreement are visible.

**Negative**

- More complex queries and UI than a single number.
- Criteria authoring is real curriculum work.
- The conservative evaluator may report insufficient evidence for longer.

**Mitigations**

- Keep policy versions explicit and preserve every evaluation.
- Treat context-specific and numerical policies as later, evaluated work.
- Show dimension-level status, not an aggregate score.

## Alternatives considered

1. **Percentage of correct answers.** Rejected: conflates dimensions, conditions
   and evidence quality.
2. **Numerical knowledge tracing now.** Deferred: no evaluation evidence yet and
   it would obscure uncertainty.
3. **One global mastered/not-mastered flag.** Rejected: not objective- or
   dimension-specific and encourages overclaiming.
