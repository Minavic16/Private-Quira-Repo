# Evaluation harness and datasets

**Status:** empty evaluation workspace, deferred to Stage 5. No evaluation
harness runner, datasets or reports exist, and no evaluations have been run. The
deferred in-crate AI spike compiles and passes mock-only tests, but it is not an
evaluation programme and must not be presented as one. Nothing here is a claim
about model quality.

This directory will hold Quira's provider-independent AI evaluation
infrastructure. It is separate from the production request path and must never be
imported by `services/api` runtime code.

## Planned layout

```text
evals/
├── harness/                 Stage 5 runner (language decision P-002)
├── datasets/
│   └── <workload>/
│       └── <version>.jsonl  Versioned, provenance-tracked examples
├── prompts/                 Versioned instructions
├── reports/                 Generated comparison reports (not hand-written)
└── README.md
```

Do not create empty workload folders before the first real dataset is curated.

## Initial workloads

1. Student-answer interpretation.
2. Misconception diagnosis.
3. Adaptive follow-up questioning.

The harness must eventually cover assessment and intervention as well.

## Principles

- **Provider independent.** The same dataset and contract run against different
  models and configurations.
- **Contract governed.** Every run records contract, prompt and model versions.
- **Repeated execution.** Single samples are anecdotes; report distributions and
  failure modes.
- **Quality, not just validity.** Schema validity is necessary and insufficient.
  Educational soundness requires rubrics, expert review and agreement analysis.
- **Routing is evaluated.** Compare the whole primary/escalation policy,
  including the option to request more learner evidence instead.
- **Cost and latency are first-class.** A marginal quality gain may not justify
  the cost.
- **No fabricated results.** Reports are generated from actual runs; missing
  results stay missing.

## Dataset policy

- Never commit real learner responses without documented consent and redaction.
- Record provenance for every example, including author/reviewer and source.
- Keep a held-out set that is not used for prompt iteration.
- Include ambiguous, partial, alternative-correct and insufficient-evidence cases,
  not only clean examples.
- Do not encode official JAMB/WAEC claims without evidence and permission.
- Version datasets; changing an example changes the version.

## Measures (provisional)

| Dimension | Example measures |
| --- | --- |
| Operational | Schema validity, required-evidence presence, prohibited-output rate, failure rate |
| Interpretive | Agreement with expert interpretation, alternative-answer handling, uncertainty calibration |
| Diagnostic | Correct classification, evidence grounding, confusion between misconception and prerequisite gap |
| Adaptive questioning | Informativeness, objective alignment, difficulty appropriateness, learner burden |
| Assessment | Criterion agreement, independence/reliability judgements, unsupported mastery claims |
| Intervention | Educational usefulness, correctness, boundary compliance |
| System | Cost per decision, latency percentiles, escalation rate and benefit |

Rubrics and thresholds are Stage 5 decisions. They must be agreed before results
are used to promote a model.

## Model candidates

DeepSeek V4.1-Flash (primary), Anthropic Claude Opus 5.5 (escalation) and Google
Gemini 4 Carbon (future) are **provisional**. Verify exact identifiers,
availability, licensing, pricing and capabilities from current official
documentation before integration. Do not invent benchmark results.
