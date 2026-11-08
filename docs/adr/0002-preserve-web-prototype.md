# ADR 0002 — Preserve the React prototype as a reference

- **Status:** Accepted
- **Date:** 2026-10-30
- **Deciders:** Quira engineering

## Context

The repository contained a working React/Vite prototype with tested learner-state
behaviour: dynamic continuation, deterministic evaluation, progress persistence,
study setup, session resumption, review recommendations and a distinctive visual
language. It also had 40 unit tests and a 52-step Playwright journey.

The prototype is not the production stack, but discarding it would lose validated
product decisions and design evidence.

## Decision

Move the prototype intact to `apps/web-prototype` and keep it runnable. Use it as:

- A visual and interaction reference for Flutter.
- A behavioural specification for continuation and learner-state rules.
- A regression baseline where its tests remain relevant.

Do not extend it with production features, authentication, sync or AI.

## Consequences

**Positive**

- Tested behaviour is preserved and inspectable.
- Design decisions survive the stack change.
- The prototype can be demonstrated without a backend.

**Negative**

- The repository carries a second JavaScript toolchain and dependency tree.
- Behaviour must be reimplemented, not merely copied; React state management does
  not transfer directly to Flutter.
- Prototype tests can drift from production semantics if not curated.

**Rules**

- Changes to the prototype require its typecheck, tests and build.
- Production behaviour is owned by Flutter/Rust, not by the prototype.
- Do not treat prototype fixtures as official curriculum content.

## Alternatives considered

1. **Delete the prototype.** Rejected: loses tested product evidence.
2. **Promote it to production.** Rejected: Flutter is the required mobile stack
   and a web wrapper is not a genuine mobile application.
3. **Keep it at the repository root.** Rejected: it obscures the production
   structure and mixes toolchains.
