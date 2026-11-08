# Quira production architecture — proposal

> **Superseded — 2026-10-30.** This document records the early proposal that
> predated the repository inspection. It is kept for historical context only.
> The approved production architecture, monorepo structure and module boundaries
> are in [`/ARCHITECTURE.md`](../../ARCHITECTURE.md); current decisions are in
> [`/DECISIONS.md`](../../DECISIONS.md). Where this proposal and those documents
> disagree, the newer documents govern.

**Status at the time of writing: proposed direction, not implemented.** The
React prototype was a design experiment, not a commitment to the production
technology stack, and none of the production services described here existed at
the time.

## Boundaries

| Layer | Proposed technology | Responsibility |
| --- | --- | --- |
| Mobile client | Flutter + Dart | One Android-first codebase, custom interface, accessibility, offline session state |
| Backend | Rust | API, authentication, synchronisation, assessment services, leaderboard processing, business logic |
| Server data | PostgreSQL | Accounts, learning records, content metadata, subscriptions, synchronised progress |
| On-device data | SQLite + controlled content cache | Downloaded lessons and question sets, session checkpoints, queued progress |

Flutter is proposed so a distinctive interface can share one implementation
across Android and iOS. If Quira supports Android exclusively for a substantial
period and needs deeper operating-system integration, native Kotlin should be
evaluated. The decision should be driven by device performance, offline
behaviour, accessibility and maintenance cost — not language preference.

Rust is a backend choice, not a requirement that every part of the system be
written in Rust. SQLite on the phone is the practical store for local study when
there is no network.

## Offline-first requirements

Offline capability has to shape the architecture from the beginning rather than
be added after the online product is finished.

- Lessons and selected question sets can be downloaded for offline study.
- A student can resume an interrupted session without losing answers.
- Progress is written locally first and synchronised when connectivity returns.
- Downloaded content has clear storage controls, including removing a subject.
- Content updates are incremental where practical; the whole library should not
  be downloaded again for a small change.
- Leaderboards and cross-device sync may require connectivity. Studying must
  not.
- Background activity, notifications and network use should be kept deliberate
  and battery-aware.

Offline capability is not the same as an offline guarantee. Conflict resolution,
account migration, interrupted synchronisation and storage pressure need
explicit implementation and testing before any guarantee is made.

## Retention and profitability hypotheses

Leaderboards and WhatsApp sharing are hypotheses to test, not proven retention
levers. They should be built around meaningful progress rather than raw question
volume.

- A student can share a milestone without exposing private answers or learning
  records.
- Leaderboards need a policy for fairness, spam, cheating and learners who
  prefer not to participate.
- Paid tiers should be tested only after identifying the learning outcomes
  students value enough to return for.
- Free and paid content tiers, premium mock exams and additional tools can be
  tested later.
- Core usability, honest progress reporting and already-downloaded lessons
  should not become unreliable because a learner has not paid.

## Delivery sequence

1. Finish the focused UI refinement in the React prototype and use it as the
   visual reference.
2. Validate the layout and interaction model on low-end Android devices and
   interrupted sessions.
3. Establish the Flutter client and Rust backend as separate production
   projects with their own repositories and release paths.
4. Implement local SQLite study, content packaging, incremental updates and
   progress synchronisation before adding accounts or paid features.
5. Add leaderboards, sharing and paid tiers only after the learning loop and
   offline behaviour are dependable.
