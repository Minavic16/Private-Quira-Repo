# Quira — first connected UI slice

A calm, evidence-first study prototype for learners working towards an exam
goal. This is the first working slice, not the full platform: one clean journey
from a dashboard, through a subject and lesson, into practice and feedback, then
to a summary and a resumable session.

## Run it

```bash
cd apps/web-prototype
npm install
npm run dev        # http://localhost:5173
```

Production preview:

```bash
npm run build
npm run preview    # http://localhost:4173
```

The current build is not being served by a persistent preview process. Run the
commands above to inspect it locally. This is a design and behaviour reference,
not a deployed application.

## What works

Screens:

- **Today** — headed “Today”, with at most one continuation card derived from
  persisted learner state. A time-of-day greeting appears once per day. The card
  asks for setup when the study goal is incomplete, resumes an unfinished session
  at its current question, reviews a completed session only when it contains a
  first-try miss or an unreached question, or recommends practice only when
  unresolved questions exist or a lesson has been read without practice. An
  untouched topic is never a recommendation. When nothing qualifies, no card is
  rendered and subject discovery follows directly. The active exam goal sits in
  the header and opens a goal switcher. No statistics grid or progress explainer.
- **Study setup** — exam goals and subjects as compact checkbox lists, with an
  active-goal selector when several goals are selected. Changes persist
  immediately; Done returns to Today. Reached from Today or the header.
- **Learn** — the three-subject sample curriculum as a plain name list. No
  subject descriptions, counts or status clutter.
- **Subject** — topics for a subject, with level, time, question count, status
  and one primary next action.
- **Lesson** — a short text lesson with objectives, a sticky outline, a worked
  example, and a deliberate “finish lesson” step.
- **Practice** — one question at a time, answer selection, disabled submit until
  a choice is made, deterministic feedback, retry, and next.
- **Session summary** — first-try score, total attempts, solved-by-the-end count,
  answer-by-answer review, first try vs final answer on retries, and expandable
  explanations.
- **Progress** — activity, completion and accuracy kept separate, a per-topic
  table of touched topics, reset control. The empty state shows no zeroed
  statistics.
- **About** — prototype status, sample-content disclaimer, local-data context and
  the production-direction note, kept out of the normal study flow.
- **Not found** — invalid routes.

The delivered prototype's unit suite was re-run on 24 November 2026 (40/40
passed). The full Playwright interaction journey below was **not re-run**:

- Empty local state → setup prompt → select JAMB UTME and WAEC plus all three
  subjects → no continuation card is invented; Today moves straight to subject
  discovery.
- Header goal switcher → change the active goal → header updates immediately,
  survives a reload, and leaves attempts, completed lessons and the current
  session untouched. Recommendations are limited to the active goal’s subjects.
- Dashboard → subject list → subject → topic → lesson.
- Finish a lesson → Today offers practice for that lesson when it has not been
  practised yet.
- Submit disabled until an answer is selected.
- Correct and incorrect feedback, including a misconception note.
- Retry clears the choice and returns focus to the answers.
- Next question scrolls back to the question and moves focus to its heading.
- Save & exit mid-session → dashboard shows the exact question → reload → resume.
- Wrong answers are retained as first-try misses; a retry can solve the question
  without rewriting that record.
- Finish the final question → summary → back to dashboard → review the session
  when it contains a first-try miss or an unreached question.
- A completed session with review evidence exposes one review action and a quiet
  progress prompt; a perfect completed session exposes neither a review card nor
  a recommendation. The progress section is absent while a session is active and
  after a reset.
- Local reset clears both study setup and learning history, with confirmation.
- Skip link focuses main content without changing the hash route.
- About page is reachable from the footer on every screen.

## Design direction

Quira is designed as a **study ledger**, not a SaaS dashboard.

- **Warm paper and ink green.** The base is a warm off-white (`#f7f3e9`) with a
  dark ink green (`#1f5a45`) for action and confirmation. Clay is reserved for
  mistakes, amber for “correct after retry”. Nothing is decorated with a
  gradient or an illustration it did not earn.
- **Editorial hierarchy.** An old-style serif is used for questions, lesson
  titles and reflective statements; the system sans handles interface labels,
  body copy and controls. This makes the learning material feel like the point of
  the product, and the chrome feel quiet.
- **Rules and numbers, not card piles.** Hairline rules, numbered lesson
  sections, tabular figures and generous whitespace establish order. Cards appear
  only where they do real work: answer options, the lesson finish step, a worked
  example.
- **One action at a time.** Today has a single primary action only when persisted
  state justifies it. Review is primary only for a completed session with a
  demonstrated gap; progress sits behind a quieter link, and there is no
  secondary “see the topic” action.
- **Every line earns its place.** Interface copy should guide an action, supply
  necessary context, give feedback or support learning. Product explanations and
  prototype disclaimers live in About, not in the study flow.
- **Two reading measures.** Desktop pages use a wide working area for navigation
  and context, then a narrower measure (66 characters) for prose and feedback.
  Mobile is the primary width, with 20px gutters and controls sized for thumbs.
- **Honest progress language.** Activity, completion, first-try accuracy and
  mastery are distinct concepts. Progress shows the first three with the sample
  size visible; Today avoids zeroed statistics and discouraging percentages.
  Mastery is not claimed, and retries never inflate first-try accuracy.
- **No brand shortcut.** The wordmark is temporary text only. No logo,
  illustration system or icon grid has been invented as a permanent asset.

## Architecture

```
src/
  content/     sample exam goals, subjects, topics, lessons and questions
  domain/      deterministic evaluation, continuation and progress logic (pure)
  storage/     ProgressStore interface and localStorage adapter
  app/         hash router
  ui/          screens and small shared UI primitives
  styles/      tokens, base styles, product layout
test/          domain tests (Node test runner)
scripts/       Playwright journey and screenshot verification
```

The production proposal that used to live beside this prototype is archived at
`../../docs/archive/production-architecture-proposal.md`; it has been superseded
by the repository-root architecture documents.

Content is data, not JSX. `src/content/catalog.ts` is the single boundary for
sample exam goals and subjects, so fixture content can later be replaced without
changing learner state or continuation logic. Evaluation is deterministic and
returns a structured result with `source: "deterministic"`. A future evaluator can
implement the same boundary, but this slice does not pretend to use AI.

The UI does not know where progress is stored. `browserProgressStore` implements
`ProgressStore`, so the localStorage adapter can be replaced by IndexedDB or a
synced store later.

### Production direction

Production is a **Flutter + Dart** client, a **Rust** backend, **PostgreSQL** on
the server and **SQLite plus a controlled content cache** on the device. The
current foundation exists under [`/apps/mobile`](../mobile) and
[`/services/api`](../../services/api); the learning engine does not. Studying
must work offline; leaderboards and cross-device sync may require connectivity.
See [`/ARCHITECTURE.md`](../../ARCHITECTURE.md) and
[`/docs/archive/production-architecture-proposal.md`](../../docs/archive/production-architecture-proposal.md).

This React prototype remains a design and interaction reference. It is not the
production stack and is not deployed as the student application.

The separate production daily welcome screen — shown once per day with the
learner’s streak and Quira’s custom loading animation — is not implemented. It is
deferred until the logo is finalized; the prototype keeps only the quiet
once-daily greeting on Today.

### Progress data

- Key: `quira.progress.v1`
- Versioned snapshot with defensive parsing.
- Malformed JSON is backed up to `quira.progress.v1.corrupt` before being treated
  as empty.
- Every attempt is appended with its first/retry attempt number; session answers
  keep first choice, last choice, first-try correctness and solved state.
- `selectedExamIds`, `activeExamId` and `selectedSubjectIds` are stored in the same
  snapshot. Switching the active goal changes the active context without removing
  attempts, completed lessons or the current session. Legacy snapshots without
  these fields load with an empty study setup.
- `lastTopicId` and an active session make resume work across reloads.
- No service worker, no background sync, and no offline claim. Clearing site data
  loses progress. This is deliberate for the prototype.

## Accessibility and performance

- Semantic landmarks, headings, lists, `fieldset`/`legend`, real radio inputs.
- Skip link; programmatic focus management after route changes, feedback,
  question advance and lesson completion.
- Visible focus rings; options get a focus ring through `:has(input:focus-visible)`.
- State is not conveyed by colour alone: correct/incorrect options carry icons and
  screen-reader text; statuses use words as well as colour.
- Reduced-motion preference is respected by CSS and by the lesson outline scroll.
- No web fonts, images, video, analytics, or third-party runtime requests. The app
  is a single HTML entry plus CSS and JS.
- Build output re-run on 24 November 2026: **JS 277.14 kB raw / 83.92 kB gzip**,
  **CSS 31.09 kB raw / 5.89 kB gzip**. `node_modules` was 96 MB on disk; the
  build output was 309 kB.
- Target: modern mobile Chrome/Android WebView (the layout uses CSS grid,
  `clamp`, `dvh` with a `vh` fallback, and `:has` for the option focus ring).

## Verification

Commands and results from the current checkout. Typecheck, 40/40 tests and the
production build were re-run on 24 November 2026 with Node 24.18.0.

```bash
npm run typecheck
# tsc --noEmit — passed

npm test
# node --test "test/**/*.test.ts"
# 40 tests, 40 pass, 0 fail

npm run build
# passed
# JS 277.14 kB raw / 83.92 kB gzip
# CSS 31.09 kB raw / 5.89 kB gzip

npm run verify:ui
# Not re-run on 24 November 2026.
# Requires `npm run preview` on port 4173; drives it with Playwright + Chromium.
# Historical report: 52 logged steps, including 30 screenshots; all passed.
```

`scripts/verify-ui.mjs` checks the full journey, persistence across a reload,
the daily welcome appearing once, focus movement, route-safe skip link, the empty
no-goal setup state, and these continuation cases separately: an unfinished
session resuming at its saved question; a learner with no activity and no
recommendation evidence seeing no card; a seeded fully covered topic with no
qualifying recommendation seeing no card; a completed session with a first-try
miss showing review; and a completed lesson without practice showing a practice
recommendation. It also confirms that “Mathematics · Review” is absent from the
continuation area, that an untouched topic is never offered as a recommendation,
and that switching exam goals preserves history. It covers disabled/enabled
submission, retry and summary states, progress numbers, local reset, the
description-free Learn index, and **no horizontal overflow** at 360px, 390px and
1366px. It fails on console errors, page errors or failed requests.

The delivered prototype reported visual verification by inspecting Playwright
screenshots at 390×844 (mobile), 360×800 (narrow mobile) and 1366×900 (desktop);
this was **not re-performed in Stage 0**. Full-page screenshots were captured with
fixed/sticky chrome temporarily neutralised so the document could be inspected;
viewport screenshots preserve the real chrome.

The **Frontend Design plugin was not available** in this environment, so the
visual review was done directly against the rendered app rather than through that
plugin.

## Build environment note

This host reports `android arm64`. Vite 8's native Rolldown binding cannot load
through the Android linker namespace, so this project includes the WASI fallback
`@rolldown/binding-wasm32-wasi`. The host's Lightning CSS native addon also cannot
load, so `cssMinify` is disabled in `vite.config.ts` (readable CSS, 5.9 kB gzip).
TypeScript was pinned to 5.9.3 because the TypeScript 7 native package only
supports the standard desktop platforms. On a normal Linux/macOS CI machine,
native bindings should work and CSS minification can be re-enabled.

## Remaining limitations

- The Flutter client, Rust backend, PostgreSQL schema and SQLite offline schema
  are now a Phase 2 domain foundation, not a learning implementation. The domain
  model, read-only curriculum API and offline outbox schema exist; no learner
  workflow, lesson, adaptive assessment, evidence write path or AI orchestration
  exists in production code yet.
- Three subjects, one topic each, and three single-choice sample questions per
  topic. No question bank, no official exam content, no open-ended grading.
- The exam-goal catalog is sample data. JAMB UTME and WAEC both currently map to
  the same three fixture subjects; this is not an official syllabus claim. The
  mapping is isolated in `src/content/catalog.ts` so it can be replaced.
- Study history is shared across goals in this prototype. Switching the active
  goal changes the header and the subjects considered for recommendations, but
  attempts, completed lessons and a current or completed session are not
  partitioned by goal.
- The next action is deterministic and deliberately narrow: resume an unfinished
  session; review a completed session only for a first-try miss or an unreached
  question; otherwise recommend practice for unresolved questions or a lesson
  read without practice. It is not a mastery-based recommendation engine, and an
  untouched topic is never promoted.
- No authentication, sync, payments, AI evaluator, or cross-device progress.
- Local persistence only. It is not an offline-first implementation; no service
  worker or asset cache exists yet. Clearing site data deletes progress.
- No real low-end Android device performance testing yet; bundle and request
  budgets are small, but this has not been measured on a physical cheap phone or
  a throttled network.
- Mastery is intentionally not shown. A handful of answers is not evidence
  enough, and the product should not pretend otherwise.
- The temporary text wordmark is not a brand decision.

The prototype is frozen as a design and behaviour reference. Current work
follows [`ROADMAP.md`](../../ROADMAP.md) Stage 0–6. Do not add the learning engine
to this prototype; its tested learner-state rules are reference behaviour for the
Flutter implementation.
