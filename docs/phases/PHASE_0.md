# Phase 0 — Repository Inspection and Architectural Establishment

**Date:** 2026-10-30
**Status:** Complete.

---

## 1. Objective

Understand the existing repository before changing it: the prototype's
frameworks, screens, domain behaviour, tests, persistence, content and
documentation; identify reusable work; and establish the production architecture
and documentation baseline.

---

## 2. Repository before Phase 0/1

The repository contained:

- A React 19 + Vite 8 + TypeScript prototype at the root.
- A single-page application with hash routing and localStorage persistence.
- 40 Node unit tests and a Playwright UI verification script.
- A production architecture proposal describing separate production systems.
- No backend, mobile application, database schema, contracts, CI or monorepo
  structure.
- No commits; branch `main` was empty.

---

## 3. What was inspected

### Application and UI

- App shell, bottom navigation, hash router and route transitions.
- Today/dashboard, study setup, Learn index, subject page, lesson, practice,
  feedback, summary, progress, About and not-found screens.
- Shared UI primitives, icons, focus management, skip link and responsive rules.
- Design tokens: warm paper, ink green, clay, amber, serif display type, hairline
  rules, one-primary-action discipline.

### Domain behaviour

- Deterministic choice evaluation with an explicit `source: "deterministic"`
  boundary and no pretence of AI grading.
- Continuation rules: setup prompt, session resumption, review only for a
  first-try miss or unreached question, practice recommendation only for
  unresolved questions or a read lesson without practice, and no recommendation
  for an untouched topic.
- Progress state: study goals, active goal, selected subjects, attempts,
  completed lessons, active/completed sessions, first-try correctness, retry
  outcomes, reset.
- Storage adapter boundary and defensive parsing of versioned localStorage
  snapshots.

### Content and configuration

- Three sample subjects, one topic each, three single-choice questions per topic.
- Sample exam goals (JAMB UTME, WAEC) mapping to the same fixtures; not official
  syllabus content.
- Vite/TypeScript/Node scripts, Playwright verification, package lock and build
  constraints on this ARM64 host.

### Documentation

- The existing production proposal: Flutter, Rust, PostgreSQL, SQLite, offline
  requirements and a separate-repository assumption.

---

## 4. Findings

- The prototype is a coherent, tested design and behaviour reference. It should
  not be discarded or promoted to production.
- Its deterministic evaluation, continuation rules and progress semantics are
  reusable as product evidence, not as code to copy blindly into Flutter/Rust.
- LocalStorage is suitable for a prototype, not for production learner evidence.
- The proposal's separate-repository structure would slow contract and client
  coordination at this stage.
- Flutter, Dart, PostgreSQL, Docker and `sqlite3` were absent; Rust, Node, npm and
  Make were available.
- The host had limited disk and memory; SQLx macro compilation later exhausted
  the filesystem, which informed the database-client decision.

---

## 5. Actions taken

1. Moved the prototype intact to `apps/web-prototype` and re-verified it there.
2. Archived the old proposal with a superseded notice.
3. Selected the polyglot monorepo structure (ADR 0001).
4. Established the product, architecture, roadmap, decision and development
   documents plus ADRs.
5. Began Phase 1 without altering prototype behaviour.

Re-verification after the move:

- `npm run typecheck` — passed.
- `npm test` — 40 passed.
- `npm run build` — passed.
- `npm run verify:ui` — 52 steps passed, 30 screenshots.

---

## 6. Reusable versus non-reusable work

| Reusable | Not production |
| --- | --- |
| Visual tokens and editorial hierarchy | React/Vite implementation |
| Screen journeys and focus/accessibility decisions | Hash router |
| Continuation and progress rules as behaviour specifications | localStorage persistence |
| Explicit deterministic evaluator boundary | Sample content as curriculum |
| One-action-at-a-time interaction discipline | Prototype-only disclaimers |

---

## 7. Exit criteria

- Repository fully inspected: met.
- Prototype preserved and re-verified: met.
- Production architecture and module boundaries documented: met.
- Monorepo structure selected and explained: met.
- Initial conventions and roadmap established: met.
- Unresolved decisions recorded: met.

Phase 1 followed in the same work session; see
[`PHASE_1.md`](PHASE_1.md).
