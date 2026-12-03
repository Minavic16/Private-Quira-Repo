# Quira Learning Engine Specification

**Status:** approved direction, specification only. The Learning Engine is **not
implemented**. Existing session, response, evidence and mastery types are a
domain foundation; there is no lesson runtime, baseline assessment, adaptive
progression or learner-facing workflow. **Approved by:** D-023 and
[ADR 0018](../adr/0018-learning-engine.md) (2026-11-27). **Last reviewed:**
2026-11-27.

Current implementation status remains authoritative in
[`README.md`](../../README.md). Exact MVP acceptance criteria remain an open
owner decision.

---

## 1. Purpose

The Learning Engine turns published content into a guided learning experience. It
must teach, check understanding, respond to the learner's answer, and decide what
to do next without pretending that activity, completion or a single correct
answer is mastery.

The experience is **Dudely-inspired guided interactive teaching**, not a copy of
Dudely's branding, content or interface. The defining features are:

- structured instructional steps rather than a chat transcript;
- visuals and worked examples where they clarify the objective;
- embedded questions during instruction;
- feedback that responds to the learner's actual answer;
- adaptive progression based on evidence and uncertainty;
- a lesson state that can pause, resume and continue offline.

The Learning Engine is separate from the Content Engine and from AI
orchestration. It consumes pinned published content and produces learner
evidence.

---

## 2. Boundaries

### 2.1 Owns

- lesson session state and step progression;
- topic-level baseline assessment;
- question/step selection within the approved lesson and evidence policy;
- response capture and deterministic feedback;
- evidence creation and mastery evaluation invocation;
- adaptive next-action decisions;
- pause/resume, completion and abandonment;
- learner-facing progress explanations grounded in evidence.

### 2.2 Does not own

- content authoring, approval or publishing;
- curriculum source or licensing;
- AI model selection or provider calls;
- account credentials or session tokens;
- arbitrary mutation of learner records;
- mastery claims by assertion.

### 2.3 Required collaborators

| Collaborator | Responsibility |
| --- | --- |
| Content Engine | Supplies immutable, pinned lesson/package/question versions |
| Identity | Supplies the authenticated learner ID and ownership checks |
| Evidence domain | Stores immutable evidence and summaries |
| Mastery domain | Applies conservative objective/dimension criteria |
| AI harness | Optional governed interpretation, diagnosis, question/intervention proposals |
| Offline sync | Queues responses and server decisions; never fakes online reasoning |

---

## 3. Guided lesson model

### 3.1 Lesson session

A lesson session is a learning session with a lesson runtime attached. It
references:

- learner ID;
- pinned package and lesson versions;
- primary objective(s);
- session kind (`study`, `practice`, `assessment`, `retention`, `transfer`);
- runtime state;
- baseline state;
- evidence produced;
- started/paused/completed timestamps.

The existing `learning_sessions` lifecycle remains the outer state machine:

```text
planned ──► active ⇄ paused ──► completed
   │                              ▲
   └──────────► abandoned ────────┘
```

The lesson runtime adds step-level state inside an active session. A completed
lesson is not a mastery claim.

Every lesson and every question is anchored to one or more published learning
objectives. The engine selects objectives and content by explicit identifiers
and evidence, not by matching subject names or generating a curriculum at
runtime. A lesson that cannot name the objective it serves is not valid content.

### 3.2 Instructional sequence

A lesson is an ordered sequence of steps. The first implementation should
support:

1. **Orient** — what the learner will be able to do and why it matters.
2. **Activate** — a short prior-knowledge check or productive challenge.
3. **Explain** — progressive explanation, one idea at a time.
4. **Visual** — diagram, representation or worked visual.
5. **Worked example** — complete solution with visible reasoning.
6. **Guided practice** — learner attempts with hints/scaffolding.
7. **Check** — embedded question with answer-responsive feedback.
8. **Independent practice** — unsupported application.
9. **Reflect** — learner explains what changed in their understanding.
10. **Retrieval** — delayed recall/application of earlier material.

Not every lesson needs every step. The sequence is a design vocabulary, not a
rigid script. The Content Engine manifest declares the actual sequence and each
step's purpose.

### 3.3 Baseline assessment

Before instruction on a topic, the Learning Engine may run a short baseline:

- topic-level, not an exhaustive diagnostic;
- at most **three** pre-instruction questions;
- intended to estimate a starting point and surface prior knowledge, not to
  label the learner or declare mastery;
- answer-responsive: a correct answer may shorten the explanation, an incorrect
  answer may trigger a prerequisite check or a different entry point;
- uncertainty is recorded explicitly.

If the learner skips the baseline, the engine starts with the default
instructional path and records that the baseline is unknown. It must not infer
knowledge from a skip.

### 3.4 Answer-responsive feedback

Feedback must respond to the learner's answer, not just say “correct” or
“incorrect”. It should:

- name what the answer demonstrates or misses;
- explain the relevant reasoning;
- distinguish a slip from a possible misconception where evidence allows;
- give a hint or a smaller step before revealing the answer;
- avoid dumping the full solution when a nudge is sufficient;
- preserve uncertainty when the answer is ambiguous;
- never present a correct answer as proof of mastery.

AI-generated feedback must carry provenance and validation status. If AI is
unavailable, deterministic feedback from validated content is used and the
learner is told that richer interpretation is pending.

### 3.5 Adaptive progression

The engine may adapt:

- entry point after baseline;
- amount of explanation;
- hint level;
- next practice item;
- whether to revisit a prerequisite;
- whether to move to independent practice;
- whether to schedule retrieval or transfer later.

Adaptation rules must be:

- explicit and versioned;
- grounded in the objective, evidence policy and learner history;
- conservative when evidence is insufficient;
- logged so a later reader can explain why the path changed;
- bounded so the learner is not trapped in an endless loop.

The engine must not optimise for time-on-task, streak length or question count.

### 3.6 Remediation

When evidence indicates that a prerequisite is missing or a concept was not
understood, the engine may route to remediation:

- a prerequisite lesson or objective;
- a smaller step, worked example or visual representation;
- a different explanation of the same objective;
- targeted practice with scaffolding;
- a diagnostic follow-up when the cause is uncertain.

Remediation must reference published content through the Content Engine. The
engine must not improvise an unapproved curriculum structure at runtime. The
reason for the route, the evidence used and the content version are recorded.
Remediation is not punishment and must not trap the learner in a loop; it has an
exit condition and a path back to the main objective.

### 3.7 Learner agency and prerequisites

Learners may explore available content and may demonstrate prior knowledge to
skip instruction. The engine should:

- show what is available without implying full syllabus coverage;
- warn when a learner enters content whose prerequisites are not evidenced;
- offer a short prerequisite check rather than forcing a rigid path;
- allow a learner to continue after a warning, recording that the prerequisite
  remains unverified;
- avoid presenting a skipped prerequisite as mastered.

Freedom to explore does not authorize bypassing assessment integrity. A learner
cannot mark an objective mastered, and an exploration path does not produce
summative evidence by itself.

---

## 4. Evidence and mastery

### 4.1 Response-to-evidence pipeline

```text
learner answer
   │
   ▼
response (immutable once submitted)
   │
   ▼
interpretation (deterministic and/or AI-assisted)
   │
   ▼
evidence record (classification, dimension, validation, conditions)
   │
   ▼
mastery evaluation (objective- and dimension-specific)
   │
   ▼
next-action decision
```

Each layer is separate. A response is not evidence. An interpretation is not
evidence. Evidence is not a diagnosis. A mastery evaluation is not a permanent
label.

### 4.2 Competence versus performance

Observed performance on one occasion can be affected by fatigue, anxiety,
question interpretation, language, time pressure, calculation or execution
errors, prerequisite knowledge and assessment conditions. The engine must:

- record conditions;
- avoid treating one wrong answer as a confirmed gap;
- avoid treating one right answer as competence;
- preserve conflicting evidence;
- request further evidence when the conclusion is not justified.

### 4.3 Bloom's taxonomy and complexity

- Bloom's Revised Taxonomy (`remember`, `understand`, `apply`, `analyze`,
  `evaluate`, `create`) classifies the cognitive process an objective or item
  targets.
- It is **not** a difficulty scale, a percentage or a compulsory progression.
- Task complexity is a separate property of the task.
- Experienced difficulty is the learner's experience under particular
  conditions; it is not the same as task complexity.
- None of these fields is a mastery score.

### 4.4 Diagnostic uncertainty

An incorrect answer is evidence to investigate. Candidate explanations include:

- misconception;
- prerequisite gap;
- question misinterpretation;
- calculation or execution error;
- forgetting;
- unfamiliar format or representation;
- assessment conditions;
- insufficient evidence.

The engine should use targeted follow-up questions and reasoning evidence rather
than assigning a permanent label. Hypotheses and findings remain separate.
Confirmed findings require multiple usable evidence records and validation.

### 4.5 Retention and transfer

Retention and transfer are separate evidence dimensions.

- **Retention:** demonstrating knowledge or skill after a delay.
- **Transfer:** applying knowledge or skill in a different but relevant context,
  representation, topic or subject.

The engine should schedule delayed retrieval at approximately **two, three and
four weeks** after instruction, subject to the learner's schedule and evidence
policy. Exact scheduling is configurable and must be evaluated; the intervals are
not a guarantee that retention occurred.

A retention item requires a measured delay. A transfer item requires a different
context. A curriculum graph edge or a similar-looking question is not proof of
transfer.

### 4.6 Mastery evaluation

The existing conservative evaluator remains authoritative:

- mastery is per learner, objective and dimension;
- a mastery claim requires at least two validated observations across at least
  two sessions;
- conflict and insufficient evidence are first-class outcomes;
- a single observation can only be `insufficient_evidence`;
- AI cannot declare mastery;
- no universal mastery percentage or global score.

The Learning Engine may request an evaluation; it does not invent the result.
The persisted categorical outcomes are the existing `MasteryStatus` values:
`mastered`, `not_mastered`, `insufficient_evidence` and
`conflicting_evidence`. The engine must not translate these into a global
percentage or a permanent learner label.

### 4.7 Learner-state distinctions

The following are separate records or concepts and must not be collapsed into a
single score:

| Concept | Meaning |
| --- | --- |
| Observed response | What the learner submitted, with conditions |
| Assessment result | The outcome of a defined assessment event |
| Evidence record | A validated interpretation tied to an objective and dimension |
| Diagnostic hypothesis | A possible explanation that is not yet confirmed |
| Mastery estimate | The categorical evaluation over usable evidence |
| Confidence / uncertainty | How much the evidence supports the estimate |
| Intervention decision | What the engine decided to do next, and why |

Historical evidence is never overwritten when an estimate or diagnosis changes.
A recalculation creates a new evaluation that references the evidence it used;
the earlier record remains auditable.

---

## 5. Anchoring and de-anchoring

New concepts may be connected to familiar experience. When an analogy is used,
the lesson must state:

- which parts represent the actual principle;
- which parts are incidental;
- where the analogy fails;
- how the principle transfers to another context.

The engine should explicitly de-anchor later: ask the learner to compare the
analogy with the formal principle, or apply the principle in a context where the
analogy would mislead. An analogy is a teaching aid, not evidence of
understanding.

---

## 6. Assessment validity and traceability

Every question or check must have:

- a learning objective;
- an assessment purpose (`diagnostic`, `formative`, `summative`, `retention`,
  `transfer`);
- an intended evidence requirement;
- an identifiable relationship between the response and the learning decision;
- recorded conditions;
- a pinned question version.

The engine must reject or flag:

- questions with no objective;
- questions whose purpose is unclear;
- questions that cannot produce the evidence they claim;
- retention questions without a delay;
- transfer questions without a context;
- questions whose difficulty is arbitrary or misleading;
- content that has been deprecated for new sessions.

Assessment is not a score generator. A percentage may be displayed only as a
descriptive summary of a defined set of items, never as mastery.

---

## 7. Lesson runtime state

Logical records (physical schema to be added by a forward migration):

### 7.1 Lesson session

| Field | Meaning |
| --- | --- |
| `learning_session_id` | Outer session |
| `package_id`, `package_version` | Pinned content package |
| `lesson_id`, `lesson_version` | Pinned lesson |
| `runtime_status` | `not_started`, `in_progress`, `paused`, `completed`, `abandoned` |
| `current_step_id` | Resume point |
| `baseline_status` | `not_started`, `in_progress`, `completed`, `skipped`, `unknown` |
| `started_at`, `paused_at`, `completed_at` | UTC timestamps |
| `policy_version` | Adaptation/evidence policy |

### 7.2 Step state

| Field | Meaning |
| --- | --- |
| `lesson_session_id` | Parent |
| `step_id` | Pinned step |
| `status` | `pending`, `active`, `completed`, `skipped` |
| `attempt_count` | Bounded |
| `hint_level` | Current scaffold level |
| `last_feedback_id` | Feedback shown |
| `completed_at` | UTC timestamp |

### 7.3 Baseline record

| Field | Meaning |
| --- | --- |
| `lesson_session_id` | Parent |
| `objective_ids` | Scope |
| `question_version_ids` | At most three |
| `result` | `estimated_start`, `insufficient_evidence`, `skipped` |
| `rationale` | Why the entry point was chosen |
| `created_at` | UTC timestamp |

### 7.4 Adaptation decision

| Field | Meaning |
| --- | --- |
| `lesson_session_id` | Parent |
| `from_step_id`, `to_step_id` | Transition |
| `reason_code` | Stable code |
| `evidence_ids` | Evidence used |
| `policy_version` | Rule version |
| `created_at` | UTC timestamp |

Adaptation decisions are append-only so a learner or reviewer can understand why
the path changed.

---

## 8. Offline and low-connectivity behaviour

The initial market uses inexpensive Android devices and unreliable connectivity.
The Learning Engine must:

- download published packages and validated deterministic rules;
- run lessons and capture responses locally;
- persist session state and resume after restart;
- queue responses with client idempotency keys;
- provide deterministic feedback when the content supports it;
- mark AI-dependent interpretation as pending, never simulate it;
- sync when connectivity returns;
- preserve the learner ID and session ownership across retries;
- surface conflicts explicitly rather than last-write-wins.

Offline operation must not:

- claim that a live AI teacher responded;
- declare mastery without server-authoritative evaluation;
- silently reassign queued responses to another learner;
- lose a submitted response because a sync failed.

The SQLite outbox and cache are foundations; the sync engine and conflict policy
remain to be implemented.

---

## 9. AI role and limits

AI may:

- interpret open-ended responses;
- propose a misconception hypothesis;
- suggest the next informative question;
- propose a hint, explanation or intervention;
- draft feedback for validation;
- help diagnose why a response occurred.

AI may not:

- publish or mutate published content;
- approve content;
- write arbitrary learner state;
- create confirmed evidence without the required validation;
- declare mastery;
- override the lesson state machine;
- hide uncertainty or present a structural schema pass as educational truth;
- receive learner data without an approved data-handling decision (O-006).

Every AI-influenced record carries provider, model, contract, prompt (where
applicable), validation status and trace. AI output is an input to a decision,
never the decision itself.

---

## 10. Progress and learner-facing explanation

Progress must be explainable in terms of evidence:

- what the learner has demonstrated;
- what is uncertain;
- what is conflicting;
- what has been retained or transferred;
- what the next step is and why.

Do not show:

- a single global mastery percentage;
- streaks or answer counts as learning;
- “mastered” from lesson completion;
- a diagnosis as a permanent label;
- an AI assertion without provenance.

A descriptive score for a defined assessment is allowed if its scope and
limitations are stated. It is not a mastery claim.

---

## 11. API and workflow surface

Candidate contract, **not implemented** and not in
`contracts/openapi/quira.v1.json`:

| Method | Path | Purpose |
| --- | --- | --- |
| POST | `/api/v1/learning/sessions` | Start a lesson session with a pinned package/lesson |
| GET | `/api/v1/learning/sessions/{id}` | Session state and current step |
| POST | `/api/v1/learning/sessions/{id}/baseline` | Submit baseline answers |
| GET | `/api/v1/learning/sessions/{id}/next` | Next step/question and reason |
| POST | `/api/v1/learning/sessions/{id}/responses` | Submit a response idempotently |
| POST | `/api/v1/learning/sessions/{id}/pause` | Pause |
| POST | `/api/v1/learning/sessions/{id}/resume` | Resume |
| POST | `/api/v1/learning/sessions/{id}/complete` | Complete |
| GET | `/api/v1/learning/progress` | Evidence-based progress summary |

These routes require authentication and ownership enforcement. They must not be
exposed before the auth implementation and native database gate are complete.

---

## 12. Failure modes

| Failure | Required behaviour |
| --- | --- |
| No published content for scope | Report unavailable; do not invent content |
| Pinned version unavailable | Pause/fail explicitly; no silent substitution |
| Baseline skipped | Record unknown; use default path |
| Ambiguous answer | Preserve uncertainty; request follow-up |
| AI unavailable | Use deterministic feedback; mark richer interpretation pending |
| Offline | Continue with downloaded content; queue responses |
| Sync conflict | Surface conflict; no last-write-wins on evidence |
| Insufficient evidence | Return `insufficient_evidence`; do not guess mastery |
| Conflicting evidence | Preserve conflict; investigate |
| Content deprecated mid-session | Existing pinned session continues; new sessions resolve replacement |

---

## 13. Implementation status

| Capability | Status |
| --- | --- |
| Learning Engine direction and this specification | Approved 2026-11-27 |
| Session lifecycle types | Implemented foundation |
| Response/evidence/mastery domain types | Implemented foundation |
| Guided lesson runtime | Not implemented |
| Baseline assessment | Not implemented |
| Step progression and adaptation | Not implemented |
| Answer-responsive feedback | Not implemented |
| Lesson session/step tables | Not implemented |
| Learner learning API | Not implemented |
| Offline lesson execution and sync | Not implemented |
| AI-assisted interpretation | Deferred; no provider or learner data path |

**Gate:** the MVP is not complete because a lesson type or a session table exists.
It is complete only when a learner can run a real guided lesson against published
content, receive answer-responsive feedback, produce evidence, and see an
evidence-based next step backed by the real database.

---

## 14. Open items

- Exact MVP acceptance criteria and the first subject/topic scope (D-021, D-006).
- Curriculum source, licence and seed content (D6/O-010).
- AI data handling and provider terms (O-006).
- Exact retention schedule and evidence thresholds; the 2/3/4-week intervals are
  a starting point, not a validated policy.
- Adaptation policy details and guardrails.
- Feedback authoring and review workflow.
- Accessibility requirements for lesson interaction.
- How much lesson state is cached offline and for how long.

These are not approved by this specification. They must be decided before the
relevant implementation work.

---

## 15. References

- [D-023](../../DECISIONS.md) — Learning Engine decision.
- [D-024](../../DECISIONS.md) — learning and assessment principles.
- [ADR 0018](../adr/0018-learning-engine.md) — accepted direction.
- [Content Engine specification](../content/CONTENT_ENGINE.md) — pinned content
  source.
- [Learner evidence model](../domain/LEARNER_EVIDENCE_MODEL.md) — evidence
  semantics.
- [Mastery model](../domain/MASTERY_MODEL.md) — conservative evaluation.
- [Assessment model](../domain/ASSESSMENT_MODEL.md) — question/version rules.
- [AI architecture](../ai/AI_ARCHITECTURE.md) — AI boundaries.
- [ROADMAP.md](../../ROADMAP.md) — implementation sequence.
