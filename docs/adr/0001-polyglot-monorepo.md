# ADR 0001 — Use a polyglot monorepo

- **Status:** Accepted
- **Date:** 2026-10-30
- **Deciders:** Quira engineering
- **Supersedes:** the separate-repository assumption in the archived proposal

## Context

Quira combines a Flutter client, a Rust backend, language-neutral API contracts,
AI evaluation assets and shared documentation. These components change together
far more often than independently. The project is at its foundation and has one
small team.

Separate repositories would require coordinated pull requests, duplicated
contract definitions and a release process before there is anything to release.

## Decision

Use one repository with this top-level structure:

- `apps/mobile` — Flutter production application.
- `apps/web-prototype` — preserved React reference.
- `services/api` — the single Rust backend deployable.
- `contracts` — language-neutral HTTP and AI contracts.
- `infra` — local and deployment infrastructure.
- `evals` — evaluation harness, datasets and reports.
- `docs` — architecture, ADRs, phase records and archive.

Root tooling provides one Makefile, one CI workflow and one ignore file. Each
component keeps its own dependency manifest and test command.

## Consequences

**Positive**

- Contract, client and server changes land atomically.
- One CI surface and one review history.
- Shared documentation is easy to keep current.
- The harness can reuse contracts and adapters without publishing packages.

**Negative**

- CI must install several toolchains.
- Repository-wide changes can affect unrelated components.
- Access control is repository-level unless paths are protected separately.

**Constraints**

- Do not create a shared package until a second real consumer exists.
- Do not create a Cargo workspace until shared adapter code is needed.
- The monorepo does not justify a distributed runtime; `services/api` remains one
  deployable backend.

## Alternatives considered

1. **Separate mobile, backend and harness repositories.** Rejected for the
   current stage: coordination cost outweighs independent release benefits.
2. **One JavaScript/TypeScript monorepo.** Rejected: Flutter and Rust are
   explicit production requirements.
3. **Monorepo with a service per domain.** Rejected: premature distributed
   complexity.
