# ADR 0018 — Learning Engine and Guided Interactive Lesson Runtime

- **Status:** Accepted as direction 2026-11-27; implementation pending
- **Deciders:** Repository owner (consolidated product/architecture direction)

## Context

Quira's product direction is guided interactive teaching, not a chatbot and not a
question bank. The Phase 2 domain has sessions, responses, interpretations,
evidence, diagnosis and conservative mastery evaluation, but no lesson runtime,
baseline assessment, step progression, answer-responsive feedback or adaptive
next-action policy. The MVP must demonstrate breadth across multiple subjects;
a one-subject MVP has been rejected.

## Decision

1. Establish a Learning Engine as the owner of lesson session state, baseline
   assessment, step progression, response capture, evidence creation, mastery
   evaluation invocation and adaptive next-action decisions.
2. Make the learner experience Dudely-inspired guided interactive teaching
   without copying Dudely branding or content: structured steps, visuals, worked
   examples, embedded questions, answer-responsive feedback and adaptive
   progression.
3. Use a topic-level baseline of at most three pre-instruction questions. Record
   unknown when it is skipped; never infer knowledge from a skip.
4. Keep Bloom's Revised Taxonomy as a classification of cognitive process, not a
   difficulty scale or mastery percentage. Keep task complexity separate from
   experienced difficulty.
5. Preserve diagnostic uncertainty. Treat incorrect answers as evidence to
   investigate, not automatic confirmed gaps.
6. Keep retention and transfer separate. Schedule delayed retrieval at
   approximately two, three and four weeks after instruction, subject to
   evidence and policy.
7. Require assessment validity and traceability: objective, purpose, evidence
   intent, conditions and pinned question version.
8. Use the existing conservative mastery evaluator. AI cannot declare mastery.
9. Consume immutable, pinned published content from the Content Engine. Do not
   silently substitute versions mid-session.
10. Support offline lesson execution with deterministic feedback, queued
    responses and explicit pending states for AI-dependent interpretation.
11. Keep AI as a governed proposal source: it may interpret, diagnose, suggest a
    question or draft feedback, but it cannot own the state machine, publish
    content, write arbitrary learner state or declare mastery.

The detailed contract is in
[`docs/learning/LEARNING_ENGINE.md`](../learning/LEARNING_ENGINE.md).

## Consequences

**Positive**

- The product has a teachable unit, not just isolated questions.
- The same evidence model serves lessons, assessment, retention and transfer.
- Adaptive behaviour remains explainable and testable.
- Multi-subject breadth can share one runtime.

**Negative / costs**

- New lesson runtime tables, APIs, state machine and tests are required.
- Content must be authored as structured steps, not prose blobs.
- Feedback quality and adaptation policy require educational review.
- Offline sync and AI-pending states add complexity.

**Binding constraints**

- Lesson completion is not mastery.
- A single correct answer is not mastery.
- AI output is not a mastery decision.
- No learner learning endpoint is exposed before authentication and ownership
  enforcement are implemented and verified.
- Exact MVP acceptance criteria and the first subject/topic scope remain owner
  decisions.

## Alternatives considered

1. **Chatbot-only teaching.** Rejected: no stable state, weak evidence
   traceability and no reliable offline path.
2. **Question-bank practice only.** Rejected: does not teach or produce the
   intended guided lesson experience.
3. **AI decides progression and mastery.** Rejected: violates educational
   integrity and the approved AI limits.
4. **One-subject MVP.** Rejected by D-021; it hides breadth and delivery
   assumptions.

## References

- [D-023](../../DECISIONS.md) — Learning Engine decision.
- [D-024](../../DECISIONS.md) — learning and assessment principles.
- [Learning Engine specification](../learning/LEARNING_ENGINE.md).
- [Content Engine specification](../content/CONTENT_ENGINE.md).
- [Mastery model](../domain/MASTERY_MODEL.md).
- [Assessment model](../domain/ASSESSMENT_MODEL.md).
- [AI architecture](../ai/AI_ARCHITECTURE.md).
- [ROADMAP.md](../../ROADMAP.md) — implementation sequence.
