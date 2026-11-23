# Quira UI prototype

Standalone HTML/CSS/JS design and interaction reference for the Quira mobile
application. It is **not** the production client: Quira ships as a Flutter/Dart
application, and this prototype must not be embedded in a WebView as a shortcut.

## Run

Open `onboarding.html` in a browser, or serve the folder:

```bash
python3 -m http.server 8080   # http://localhost:8080/onboarding.html
```

Keep `styles.css`, `app.js` and `onboarding-rules.js` beside the HTML files.
The main screens are `onboarding.html`, `home.html`, `learn.html`,
`subject.html`, `lesson.html`, `progress.html` and `profile.html`.

## Onboarding rules

| Examination | Compulsory (auto-selected, locked) | Additional required | Total |
| --- | --- | --- | --- |
| JAMB UTME | English Language | exactly 3 | 4 |
| WAEC SSCE | English Language, Mathematics | exactly 7 | 9 |

- Continue stays disabled until the total is reached.
- Required subjects cannot be deselected; a tap explains why instead.
- Tapping a subject at the limit is refused and explained.
- Switching examination keeps compatible optional choices, adds the new
  compulsory subjects and trims anything that no longer fits.
- The learner name is optional; it is trimmed, capped at 80 characters and
  never blocks Continue.
- The catalogue is prototype data, not a verified JAMB/WAEC
  subject-combination or eligibility catalogue.

The rules live in `onboarding-rules.js` as pure, DOM-free functions
(`reconcile`, `toggle`, `describe`) shared by the screen and the tests.
`app.js` only renders state and collects input.

## State and mock-data boundary

Prototype state is tab-scoped `sessionStorage` only:

| Key | Meaning |
| --- | --- |
| `quiraName` | optional learner name |
| `quiraExam` | `jamb` or `waec` |
| `quiraSubjects` | selected subject names |

`profile.html` reflects those three values. `home.html`, `learn.html`,
`subject.html`, `lesson.html` and `progress.html` contain illustrative data:
topic counts, study time, dates and lesson content are not real learner data,
and nothing in this folder calls the API. Recreate the design and behaviour
natively in Flutter for production.

## Accessibility and motion

- Exam choices expose `aria-pressed`; selected subjects expose `aria-pressed`;
  compulsory subjects expose `aria-disabled`.
- The remaining-subjects line is an `aria-live="polite"` region, so count
  changes and locked/limit explanations are announced.
- The name input has an accessible label.
- Motion is CSS-only and functional: page entrance (existing), subject
  background transitions, a count tick and a short fade when switching
  examinations. `prefers-reduced-motion` disables all of it.

## Verification

```bash
npm install   # test-only dependency (linkedom); the prototype itself has none
npm test
```

The prototype reports 32 checks executed on 2 November 2026, all passed. They
cover every JAMB and WAEC case in the implementation directive, examination
switching, preservation and trimming of selections, duplicate and overflow
defence, Continue gating, optional names, reopening the screen, the profile
hand-off, the visible subject list, template selectors, local links and
learner-facing terminology. The UI tests load the real
`onboarding.html`/`profile.html` and `app.js` into a DOM implementation
(`linkedom`) and drive real click events.

**Stage 0 did not re-run these checks** because Node is absent. The result is a
historical report, not current verification.

Not executed here: real-browser visual layout, console-error capture and touch
scrolling (no Chromium runtime is installed), and any Flutter analyzer or test
(no Flutter/Dart SDK is installed).

## Known limitations

- The header still reads "Getting started · 1 of 2" from the supplied design;
  no second onboarding step exists yet.
- Onboarding state is per-tab and is cleared when session storage is cleared.
- There is no authentication, API sync or real curriculum content.
- The subject catalogue is illustrative.
