# ADR 0008 — AI contracts and a provider-independent harness

- **Status:** Accepted
- **Date:** 2026-10-30
- **Deciders:** Quira engineering

## Context

AI will interpret answers, diagnose misconceptions, select follow-up questions,
assess understanding and propose interventions. These are educational decisions,
not text-generation conveniences.

A model can produce a structurally valid response that is educationally wrong.
Provider APIs, model capabilities and prices change. Prompts alone are not a
governance mechanism.

## Decision

1. Define versioned contracts for every meaningful AI responsibility. Contracts
   specify inputs, permitted context, output schema, required evidence, allowed
   classifications, uncertainty, prohibited conclusions, permitted actions,
   failure handling and educational criteria.
2. Separate operational, educational and reasoning-quality requirements.
   Enforce the first two deterministically where possible; evaluate the third
   substantively.
3. Put all provider access behind provider-independent adapters. Provider SDK
   types never cross the adapter boundary.
4. Build an independent harness in `evals/` for datasets, repeated runs, traces,
   failure analysis, cost/latency measurement, comparison and promotion decisions.
5. Evaluate routing and escalation as part of the system, not only individual
   models.
6. Persist contract version, model, prompt version, usage, latency and outcome
   for consequential calls.
7. Never let a model output become an unquestioned fact. A model proposes; the
   domain applies validated rules and records uncertainty.

## Consequences

**Positive**

- Model changes do not silently change educational behaviour.
- Quality, cost and failure modes are measurable before learner exposure.
- Escalation decisions have evidence.
- Provider switching is an adapter change.

**Negative**

- Contract authoring and evaluation are substantial work.
- Structured outputs can be valid but wrong; human review remains necessary.
- Trace storage raises privacy and retention obligations.
- More upfront design before the first AI feature.

**Rules**

- No AI call in the production request path without a contract version.
- No real learner data in evaluation datasets without consent and redaction.
- Failure and “insufficient evidence” are valid outcomes, not errors to hide.
- Offline mode never simulates an AI result.

## Alternatives considered

1. **Direct provider calls with prompts only.** Rejected: no governance,
   comparability or failure handling.
2. **One provider SDK throughout the domain.** Rejected: lock-in and provider
   types leaking into educational logic.
3. **Schema validation alone.** Rejected: cannot establish educational quality.
