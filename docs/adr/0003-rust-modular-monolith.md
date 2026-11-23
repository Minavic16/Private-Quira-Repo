# ADR 0003 — Build a Rust modular monolith

- **Status:** Accepted
- **Date:** 2026-10-30
- **Deciders:** Quira engineering

## Context

Quira needs a backend that owns identity, curriculum, learning sessions,
evidence, assessment, AI orchestration and synchronisation. The initial user
base and team do not justify independent services. The domain is highly
interconnected: evidence depends on responses, objectives, assessment conditions
and interventions.

A premature service split would add network failure modes, deployment
coordination and data consistency problems before any scaling evidence exists.

## Decision

Build one Rust backend process using Axum and Tokio, organised into explicit
logical modules with inward dependencies:

```text
HTTP transport → application workflows → domain rules
                         │
                         └─ ports implemented by adapters
                            (PostgreSQL, AI providers, object storage)
```

Module boundaries follow domain responsibilities, not database tables or HTTP
routes. Domain modules do not import Axum, SQL clients or provider SDKs.

Extract a module into a service only for a documented reason: independent
scaling, independent deployment, resource isolation, security boundary or
reliability requirement.

## Consequences

**Positive**

- One deployment, one database, one migration stream.
- Transactions can span related domain changes.
- Local development and testing are simple.
- Refactoring boundaries is cheap while the domain is still being discovered.

**Negative**

- The process is a single failure domain until scaled.
- Module discipline must be enforced by review and dependency direction.
- A future extraction requires untangling in-process calls.

**Constraints**

- No Kubernetes, service mesh, event bus or message broker without evidence.
- No circular module dependencies.
- Do not create empty modules for future stages; add them with real behaviour.

## Alternatives considered

1. **Microservices per domain.** Rejected: no scaling or deployment evidence.
2. **Serverless functions.** Rejected: poor fit for long-running learning
   workflows, transactions and AI orchestration.
3. **Node/TypeScript backend.** Rejected by the approved stack; Rust is the
   primary backend.
