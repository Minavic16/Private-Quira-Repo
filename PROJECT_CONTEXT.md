# Quira — Project Context

**Status:** living product and engineering context. Last reviewed 2026-11-27.
**Scope of this document:** why Quira exists, what it must become, and the
educational constraints that every stage must respect. This document describes
product intent, not current implementation status. The authoritative current
status is in [`README.md`](README.md); implementation detail lives in
[`ARCHITECTURE.md`](ARCHITECTURE.md); the domain model lives in
[`docs/domain/`](docs/domain/); sequencing lives in [`ROADMAP.md`](ROADMAP.md).

---

## 1. Product identity

Quira is an AI-powered adaptive learning system for learners who need to develop
genuine understanding, competence, retention and the ability to apply knowledge
in unfamiliar situations.

- **Initial market:** Nigerian students preparing for JAMB UTME.
- **Next market:** WAEC candidates and other secondary-school learners.
- **Longer term:** other examinations and educational contexts, if the evidence
  supports expansion.
- **Current position:** Stage 0 is complete; Stage 1 (reproducible engineering
  baseline) is partially verified and incomplete. The historical Phase 2 work
  produced the educational vocabulary, a PostgreSQL schema and a read-only
  curriculum API. Rust checks and tests, prototype checks, dependency audits and
  PGlite database invariants have executed; Flutter, native PostgreSQL and CI
  have not. No AI calls, learner endpoints or learning workflows exist yet.
  Quira is not an MVP.
  See [`README.md`](README.md) for the authoritative status.

Quira is **not** a conventional examination application, CBT platform, question
bank or chatbot. A question bank optimises for exposure and scores. Quira must
optimise for demonstrable learning: understanding what a learner knows, what is
uncertain, what instructional action is appropriate, and whether learning
actually occurred.

Engagement metrics (streaks, time in app, questions answered) are not learning
outcomes. They may be operational signals, but they must never be presented as
mastery.

---

## 2. The long-term teaching experience

The eventual product should feel like an interactive class taught by an AI
teacher, not a sequence of generated messages. The teacher should be able to:

1. Teach and explain concepts progressively.
2. Draw diagrams and illustrations.
3. Write and manipulate mathematical expressions.
4. Ask questions during explanations.
5. Receive and answer student questions.
6. Respond to interruptions and requests for clarification.
7. Check understanding continuously.
8. Adjust explanations based on responses.
9. Move between explanation, questioning, demonstration and assessment.
10. Maintain the context and state of an ongoing lesson.

This is a future capability beyond the current MVP stages. It is not in scope
now. The constraint it places on today's design is real: lessons, objectives,
evidence, assessment, learner profiles and interventions must be shared domain
concepts, not chat-session-specific inventions. A future teaching session must
be able to read and write the same evidence model as independent study.

---

## 3. Educational requirements

These are product requirements, not optional suggestions.

### 3.1 Evidence-based learning

Learning is evaluated through demonstrable evidence, not exposure.

- Completing a lesson does not establish understanding.
- Answering a question correctly does not establish mastery.
- Mastery is specific to a learning objective and requires sufficient,
  appropriate evidence.
- The system must be able to say “insufficient evidence” rather than infer
  knowledge from silence or a single response.

### 3.2 Multidimensional mastery

Mastery is not a single percentage. Relevant dimensions include:

- Conceptual understanding.
- Procedural competence.
- Application.
- Transfer.
- Retention.
- Reliability and independence.

Not every objective requires every dimension. Assessment criteria are derived
from the objective being evaluated, not from a universal score.

### 3.3 Competence versus performance

- **Competence:** the learner's demonstrated capacity.
- **Performance:** observable output on a particular occasion.

Performance can be affected by fatigue, anxiety, question interpretation,
unfamiliar presentation, language, time pressure, calculation or execution
errors, prerequisite knowledge and assessment conditions. One incorrect answer
must not automatically establish a lack of competence.

### 3.4 Learner knowledge representation

Maintain topic-level and global representations containing:

- Demonstrated competence.
- Identified gaps.
- Insufficient evidence.
- Misconception hypotheses.
- Reasoning patterns.
- Assessment conditions.
- Retention evidence.
- Transfer evidence.
- Uncertainty and conflicting evidence.

The three foundational evidence classifications are **demonstrated competence**,
**identified gap** and **insufficient evidence**. Conflicting evidence triggers
further investigation, not an artificial conclusion. Do not introduce complex
numerical knowledge tracing before it is justified by the educational model and
evaluation evidence.

### 3.5 Task complexity versus experienced difficulty

- **Task complexity:** demands inherent in the task.
- **Experienced difficulty:** how challenging the task is for a particular
  learner under particular conditions.

An incorrect answer alone establishes neither a lack of competence nor that the
question was too difficult. Both must be inferred from evidence, not assumed.

### 3.6 Bloom's revised taxonomy

Remember, Understand, Apply, Analyze, Evaluate and Create characterise cognitive
processes. They are not a universal difficulty scale, a percentage-based mastery
system or a compulsory progression. Use them only where they clarify an
objective or an assessment design.

### 3.7 Progressive question design

Question design may progressively explore:

1. Recognition.
2. Direct application.
3. Information identification.
4. Single transformation.
5. Multiple transformations.
6. Reverse reasoning.
7. Unfamiliar context.
8. Independent reasoning.

This is a design pathway, not a rigid sequence every learner or objective must
follow. It informs item authoring and adaptive selection, not a score ladder.

### 3.8 Productive challenge

Introductory challenges can reveal gaps and stimulate curiosity before formal
instruction. They must be purposeful, manageable and low in unnecessary
pressure. One introductory challenge is preferred; two or three may be used when
justified, with three as the maximum for this approach. Instruction and feedback
must follow.

### 3.9 Anchoring and de-anchoring

New concepts may be connected to familiar experience. Analogies are not perfect
representations. When an analogy is used, explain:

- Which parts represent the actual principle.
- Which parts are incidental.
- Where the analogy fails.
- How the principle transfers to other contexts.

### 3.10 Retention and transfer

Keep these separate.

- **Retention:** demonstrating knowledge or skill after a delay.
- **Transfer:** applying knowledge or skill in a different but relevant context,
  representation, topic or subject.

The system should eventually support weekly assessments, cumulative assessments,
mock examinations, delayed reassessment, cross-topic application and
prerequisite-dependent application. Curriculum progression and the Curriculum
Dependency Graph inform assessment selection, but a graph relationship does not
prove that transfer occurred.

### 3.11 Interpreting poor performance

Incorrect responses are evidence to investigate, not diagnoses. Candidate
explanations include misconception, prerequisite gap, question misinterpretation,
calculation error, execution error, forgetting, unfamiliar format, assessment
conditions and other factors. Use targeted follow-up questions and reasoning
evidence. Preserve uncertainty when evidence is insufficient.

### 3.12 Assessment quality

Every assessment question should have:

- A learning objective.
- An intended evidence requirement.
- An assessment purpose.
- An identifiable relationship between the response and the learning decision.

Difficulty must serve an educational purpose. Do not introduce arbitrary
ambiguity, misleading wording or unnecessary obstacles.

### 3.13 How the historical Phase 2 work encodes these requirements

The Phase 2 record (see [`docs/phases/PHASE_2.md`](docs/phases/PHASE_2.md))
deliberately encoded the requirements as constrained types and database
relationships rather than prose alone. These are domain and schema foundations,
not a verified learner workflow:

- A response references one immutable question version; changing a question
  creates a new version and cannot rewrite historical assessment records.
- A response interpretation is separate from an evidence record, which is
  separate from a diagnostic finding.
- Evidence carries classification, direction, basis, validation, conditions,
  context label, delay and transfer context. A single observation can only be
  `insufficient_evidence`.
- Mastery criteria and evaluations are objective- and dimension-specific.
  Evaluations require at least two validated observations across two sessions.
  Conflict and insufficient evidence are first-class outcomes.
- Technical complexity and Bloom's cognitive demand are separate fields; neither
  is used as a mastery percentage.
- AI-origin conclusions carry provider, model, contract and prompt provenance and
  require human validation before they can be conclusive.
- PostgreSQL enforces the rules that can be represented relationally, and
  append-only triggers preserve interpretations, evidence and mastery decisions.

The full model is documented in [`docs/domain/`](docs/domain/). These are
foundations, not a completed learning engine.

---

## 4. Curriculum Dependency Graph

The Curriculum Dependency Graph (CDG) from GLM Academy provides structured
relationships between educational entities: subjects, topics, subtopics,
learning objectives, competencies, prerequisites, questions, misconceptions,
instructional resources, assessment evidence, and retention/transfer
relationships.

The CDG should eventually help Quira:

- Understand prerequisite relationships.
- Construct learning paths.
- Retrieve relevant instructional context.
- Select diagnostic questions.
- Identify potentially relevant knowledge gaps.
- Support assessment selection.
- Connect objectives across topics and subjects.

### Inspected state — historical claim, not reproducible from this checkout

The Phase 2 record states that, before freezing the schema, the GLM Academy
Mathematics export at `examples/math_cdg_v2.json` was inspected. That file is
**absent from the repository and from Git history**, so the inspection claim
cannot be reproduced from the current checkout. The counts below are retained as
the historical record, not as independently verified facts.

The record says the export contained 450 entities: 103 knowledge components, 99
task models, 162 methods, 82 items, 3 subjects and 1 misconception. It also
contained 725 reified claims, 359 evidence records and 86 sources. It did **not**
contain `CurriculumFramework` or `CurriculumItem` rows.

Quira therefore retains its own subject/topic/objective/competency model and
records external references with provenance. It does not invent a topic hierarchy
that the export does not contain. Biology CDG work is on hold pending explicit
authorization. No curriculum seed or importer exists, so a fresh database has no
usable content. Content source, licensing and seed strategy remain open (D6).

Constraints:

- A graph relationship does **not** prove mastery or transfer.
- Incomplete curriculum mappings are not complete.
- Preserve provenance and source traceability.
- Distinguish verified curriculum relationships from inferred ones.
- Do not claim official JAMB or WAEC alignment without supporting evidence.
- The existing CDG is unfinished. Do not fabricate its completion or rebuild it
  blindly. Integrate it behind a boundary once its actual structure has been
  inspected.

---

## 5. AI responsibilities and limits

AI is central, not an optional chatbot feature. It participates in five
educational responsibilities:

1. **Interpretation** — open-ended explanations, alternative valid answers,
   incomplete responses, imperfect language, mathematical reasoning and
   unconventional representations.
2. **Diagnosis** — investigate why a response occurred; distinguish misconception,
   prerequisite gap, execution error, forgetting, interpretation difficulty and
   insufficient evidence.
3. **Adaptive questioning** — choose the next most informative question given the
   response, existing evidence and the learning objective.
4. **Assessment** — assess conceptual understanding, reasoning, application,
   independent problem-solving, retention and transfer, grounded in predefined
   objectives and criteria.
5. **Intervention** — explanations, hints, remediation, alternative explanations,
   targeted practice, additional diagnostics, adaptive sequencing and prerequisite
   revisits.

AI does not have unrestricted authority over educational decisions. Its outputs
are governed by educational and operational contracts. A structurally valid
output may still be educationally wrong; both contract validation and substantive
evaluation are required.

---

## 6. Contracts

Every meaningful AI responsibility should have a versioned contract covering:

- Required inputs.
- Permitted context.
- Output schemas.
- Required evidence.
- Allowed classifications.
- Confidence and uncertainty representation.
- Prohibited conclusions.
- Permitted actions.
- Failure handling.
- Validation requirements.
- Educational criteria.

Three categories:

| Category | Nature | Enforcement |
| --- | --- | --- |
| Operational | Schemas, required fields, permissions, allowed actions, state transitions, output validation, error handling | Deterministic wherever possible |
| Educational | Objective alignment, evidence requirements, assessment criteria, diagnosis classifications, intervention boundaries, mastery dimensions | Deterministic where representable; otherwise evaluated |
| Reasoning quality | Correct interpretation, diagnostic reliability, educational usefulness, reasoning consistency, appropriate uncertainty, instructional quality | Substantive evaluation; cannot be guaranteed by validation |

Contracts are versioned independently of model providers. Prompts and
instructions are versioned too. Changing a provider must not silently change an
educational contract.

---

## 7. Model experimentation and harness

Quira will maintain provider-independent evaluation infrastructure. “Experiment”
has a broader meaning: Quira itself is an ongoing experiment, and the harness is
infrastructure for controlled AI evaluations within that continuous-improvement
approach.

The harness is **not operational**. Existing AI code is a design and
implementation spike preserved for Stage 5. Its modules are declared and compile,
and mock-only tests pass, but it is not integrated into an HTTP path, has no
durable store, dataset or provider call, and does not touch learner data. See
[`README.md`](README.md) and [`docs/ai/AI_ARCHITECTURE.md`](docs/ai/AI_ARCHITECTURE.md).

The harness must support:

- Model adapters.
- Experiment definitions.
- Versioned contracts.
- Versioned prompts and instructions.
- Evaluation datasets.
- Context and retrieval configurations.
- Repeated model execution.
- Structured traces.
- Failure analysis.
- Cost and latency measurement.
- Quality evaluation.
- Comparison reports.
- Model and configuration promotion decisions.

Initial educational workloads: student-answer interpretation, misconception
diagnosis and adaptive follow-up questioning. The harness must eventually cover
all five AI responsibilities. It must evaluate routing and escalation, not only
individual models.

### 7.1 Model candidates — provisional

| Role | Candidate | Status |
| --- | --- | --- |
| Primary | DeepSeek V4.1-Flash | Provisional; identifiers, availability, licensing, pricing and capabilities must be verified from current official documentation before integration |
| Escalation | Anthropic Claude Opus 5.5 | Provisional; same verification requirement |
| Future | Google Gemini 4 Carbon | Subject to actual developer availability |

These are not permanent commitments. Do not invent capabilities or assume a
previously discussed model version is still available.

### 7.2 Escalation

A cheaper primary model handles routine work. A more capable model may handle
tasks beyond validated primary-model capability. Escalation is not always
correct: sometimes the system should request more evidence from the learner
instead.

Record why escalation occurred, which models handled initial and escalated work,
contract versions, evidence and context, cost, latency, and whether escalation
improved the result.

---

## 8. Architecture constraints

### 8.1 Monolith first

Quira is one cohesive system with clearly separated internal modules. Do not
introduce microservices, Kubernetes or a service mesh without a demonstrated
technical reason such as independent scaling, deployment, resource isolation,
security boundary or operational requirement.

### 8.2 Production stack

| Layer | Technology | Responsibility |
| --- | --- | --- |
| Mobile | Flutter + Dart | Android-first production application, accessibility, offline session state |
| Backend | Rust | API, domain logic, persistence, learning workflows, AI orchestration |
| Server data | PostgreSQL | Accounts, curriculum, content metadata, evidence, assessment, sync state |
| Device data | SQLite (`sqflite`) | Downloaded content, local sessions, response queue, progress |
| Media | Object storage behind an abstraction | Large learning assets; provider may change |
| AI | Provider-independent adapters | Commercial APIs and hosted/self-hosted open-weight models |

Python may be introduced for specialised ML workloads or model serving where
technically justified. It must not become a competing primary backend.

### 8.3 Logical backend modules

Identity and access; learner profiles; curriculum and CDG integration; content
management; learning engine; question and assessment engine; learner evidence;
diagnosis; adaptive questioning; intervention; mastery and progress; AI
orchestration; model adapters; model harness and evaluation; escalation and
routing; offline synchronisation; analytics and audit.

These are module boundaries, not services. Interfaces are explicit and circular
dependencies are prohibited.

### 8.4 Data

Persistence must be designed around learner identity, study configuration,
curriculum structures, learning objectives, content and questions, sessions,
responses, evidence, diagnoses and supporting evidence, assessment decisions,
interventions, mastery records, model traces, contract/prompt versions, and
experiment results. Implement only what each stage needs.

### 8.5 Offline first

The initial market uses inexpensive Android devices, unreliable connectivity and
limited data budgets. Offline operation is a core requirement:

- Downloaded lessons and questions.
- Offline study sessions and local response recording.
- Local progress persistence and session resumption.
- Queued, conflict-aware synchronisation and efficient content updates.
- Deterministic evaluation may work offline when validated content and rules are
  present.

Never pretend online AI reasoning occurred while offline. Communicate the
limitation and preserve the response for later processing. Consider battery,
storage, bandwidth, slow devices, startup time and memory.

### 8.6 Interface principles

Clear, functional, elegant, graceful, distinctive, soothing, lightweight,
responsive and easy to understand. Avoid generic AI dashboards, unnecessary
cards, excessive explanatory copy, gratuitous gradients, decorative elements
without purpose, repetitive structures and overloaded screens.

Mobile Android performance and usability take priority over decorative
sophistication. The final logo is not ready; use a temporary wordmark and do not
delay development for branding. Preserve the prototype's tested design decisions
and learner-state behaviour without treating its React stack as production.

---

## 9. Delivery stages

The approved sequence is Stage 0–6. Detail and exit evidence are in
[`ROADMAP.md`](ROADMAP.md); current status is in [`README.md`](README.md).
Historical Phase 0–2 records remain in `docs/phases/` as evidence of what was
reported at the time. The former Phase 3–8 plan is superseded for planning
purposes.

| Stage | Focus | Status |
| --- | --- | --- |
| 0 | Documentation truth reset and authoritative status | Complete; committed as `e1bf338` |
| 1 | Reproducible engineering baseline (toolchains, builds, tests, migrations, CI) | In progress; Rust, prototypes, PGlite invariants and no-database API smoke verified; Flutter, native PostgreSQL and CI blocked |
| 2 | Product and architecture decisions (MVP, auth, content, deployment, Android) | Not started; D3, D6, D9 and D10 remain open |
| 3 | Production MVP vertical slice (content, auth, writes, hardening, Flutter integration) | Not started; blocked by D3 and D6; hardening awaits native PostgreSQL verification |
| 4 | Flutter product completion and device release candidate | Not started |
| 5 | AI harness revival after the MVP | Deferred by D4; modules compile and mock tests pass |
| 6 | Production readiness and operations | Not started; blocked by D10 |

See [`ROADMAP.md`](ROADMAP.md) for dependencies and exit criteria. Stage 0 is
complete; Stage 1 is in progress and not complete; no later stage has started.

---

## 10. Engineering standards

- Clear module boundaries; explicit interfaces; no unnecessary abstraction.
- Educational rules separate from provider-specific model code.
- Domain logic separate from presentation.
- Strongly typed models and validated input; explicit failure handling; no silent
  fallbacks that conceal errors.
- No duplicated business logic.
- Tests at the appropriate level: unit, integration, contract, database, API,
  mobile, end-to-end, offline sync and AI evaluation. Compilation is not proof of
  correctness.
- Documentation: architecture, modules, API conventions, contracts, database
  design, development, deployment, ADRs, phase records, known limitations and
  unresolved decisions.
- Security: authentication, authorization, validation, secret management, data
  isolation, student privacy, API protection, auditability, secure provider
  integration. No secrets in source.
- Observability: learning workflow execution, AI calls, routing, escalations,
  failures, latency, costs, synchronisation and assessment decisions. Collect no
  unnecessary student data.

---

## 11. Non-goals and anti-patterns

- Do not build a conventional CBT product and add AI later.
- Do not equate completion, streaks or answer counts with mastery.
- Do not treat a model's conclusion as an unquestioned fact.
- Do not implement the full classroom or learning engine in the foundation phase.
- Do not introduce microservices, Kubernetes or distributed infrastructure
  without demonstrated need.
- Do not rebuild the prototype unnecessarily or discard its tested behaviour.
- Do not claim official curriculum alignment, AI capability or verification that
  has not been established.
- Do not overengineer for distant capabilities at the expense of the current
  phase.

---

## 12. Where to go next

- Current implementation status: [`README.md`](README.md)
- System design and module boundaries: [`ARCHITECTURE.md`](ARCHITECTURE.md)
- Sequence and exit criteria: [`ROADMAP.md`](ROADMAP.md)
- Approved, provisional and open decisions: [`DECISIONS.md`](DECISIONS.md)
- Local setup and conventions: [`DEVELOPMENT.md`](DEVELOPMENT.md)
- Deployment reference: [`docs/DEPLOYMENT.md`](docs/DEPLOYMENT.md)
- Historical Phase 1 evidence and limitations: [`docs/phases/PHASE_1.md`](docs/phases/PHASE_1.md)
