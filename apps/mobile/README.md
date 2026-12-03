# Quira mobile

The Android-first production application. Flutter and Dart own presentation,
local persistence and offline session behaviour; they do not own educational
rules or AI provider calls.

The approved UI prototype in [`apps/ui-prototype`](../ui-prototype) is the
visual reference. The production app matches its warm paper canvas, brown
`#514338` brand, restrained type and subject accents.

## Current state — integrated synthetic client

**Backend-integrated and locally verified; not yet a release candidate.** On
Flutter 3.50.1 / Dart 3.14.0 the lockfile resolves, formatting is clean, analysis
reports no issues and the test suite passes (97 passed, 4 screenshot tests
skipped by design). No Android SDK/JDK build, emulator journey or physical-device
test has been run. Current project status is authoritative in
[`README.md`](../../README.md).

- **Design system.** Tokens live in `lib/core/design/quira_tokens.dart`
  (colour, spacing, radius, elevation, motion, type) and are applied by the
  `material_ui` theme in `lib/core/theme/quira_theme.dart`. Flutter 3.50
  deprecates the SDK Material import, so the app uses the official
  `material_ui` 1.12 package. Subject treatments
  (icon, accent, soft surface per subject code) live in
  `lib/core/design/subject_visuals.dart`. Onest carries UI copy, YoungSerif is
  the display face and QuiraSymbols supplies icons. A Plus Jakarta Sans asset is
  present but is not declared in `pubspec.yaml` and is not used by the theme.
- **Reusable controls** in `lib/shared/widgets/`: brand wordmark/avatar,
  buttons (primary/secondary/ghost/night, loading and disabled states, 48 dp
  targets), text field, badges, subject emblem/tile, exam card, progress
  bar/ring/segmented ring, page/section/surface/notice/empty state and the
  immersive dark hero.
- **Onboarding.** JAMB requires English plus exactly three more subjects
  (4 total); WAEC requires English and Mathematics plus exactly seven more
  (9 total). Compulsory subjects cannot be deselected, duplicates and unknown
  codes are rejected, compatible choices survive an exam switch, counts are
  derived in one place and the optional name is capped at 80 code points.
  All rules are pure in `lib/features/onboarding/domain/onboarding_rules.dart`
  and are exercised by the interface and the tests.
- **Persistence.** SQLite schema version 4 preserves onboarding and adds
  `cached_delivery_manifests`, `cached_lesson_states` and
  `response_outbox.step_id`. Onboarding choices are ordered and transactional;
  first-run drafts autosave, and editing an existing setup only writes on an
  explicit save. The cache is disposable; the response outbox is durable.
- **Networking and auth.** `lib/core/network/api_client.dart` maps Problem
  Details, attaches bearer tokens and supports raw-body delivery caching.
  `lib/core/auth/` stores the opaque session token in secure storage, bootstraps
  a guest, and implements sign-in/out, registration, guest conversion and
  password recovery. The learner is always the server session identity.
- **Learning.** `lib/features/learning/` implements delivery, session creation,
  baseline, next step, response submission, step completion, pause/resume and
  progress. Responses queued offline are drained with their learner ID and
  idempotency key; rejected/conflicting rows remain for explicit handling.
- **No AI calls.** Deterministic server feedback is displayed as returned; AI
  execution is disabled server-side while O-006 is open.
- **Shell.** Home, Learn, Progress and Profile destinations with a floating
  bottom bar on phones and a navigation rail from 720 dp. Destination state is
  preserved (`IndexedStack`), Android back returns to Home before leaving the
  app, and Profile opens the setup editor as a route.
- **Boot flow.** Local dependencies open before the first screen; a branded
  splash covers loading and a storage failure is stated honestly with a retry
  rather than skipping setup.
- Tests cover the rules, controller/repository lifecycle, database migration,
  onboarding widgets, shell navigation, API/auth behavior and shared
  design-system widgets. The current analyzer result is clean and the test
  counts are recorded in [`docs/ENGINEERING_STATUS.md`](../../docs/ENGINEERING_STATUS.md).
The final logo is not ready. The interface uses a temporary text wordmark.

## Screenshots

`test/screenshot_test.dart` captures PNG fixtures into `screenshots/` using
the bundled font and a device-sized surface:

```bash
flutter test test/screenshot_test.dart --dart-define=QUIRA_SCREENSHOTS=true
```

The test is skipped by default (pixel output is host-dependent and must not
make CI flaky). It loads the Material icon font from the local Flutter SDK,
so run it with `flutter` on your PATH.

## Prerequisites

- `pubspec.yaml`, `pubspec.lock` and CI require Dart 3.13+ and Flutter 3.47+
  (`material_ui` needs Flutter 3.47); CI pins Flutter 3.50.1 (Dart 3.14). Local
  checks ran on that version.
- JDK 17 or newer for Gradle.
- Android SDK platform 36 and build-tools 36 for the included runner.
- An emulator or device for a full run.

## Android runner

The runner is included under `android/` and was generated from a Flutter 3.47
template (AGP 9.1, Gradle 9.3.1, Kotlin 2.4.0, `compileSdk` 36). There is no
need to regenerate scaffolding to build the app, but it has not been built in
this environment.

- The application ID is the provisional `com.quira.quira_mobile`; the final
  identity is open (D9/O-009).
- Release builds currently use debug signing (`android/app/build.gradle.kts`).
  This is not a releasable configuration.
- The app has no custom native code; its platform plugins are
  `flutter_secure_storage` and `sqflite`, neither of which needs the NDK. The
  Flutter Gradle plugin force-provisions NDK 28.2 when it is missing; do not
  re-add `ndkVersion` unless custom native code is introduced.
- `android/gradle.properties` is memory-tuned for low-RAM devices (640 MB
  Gradle heap, no persistent daemon, Kotlin compiled in-process). Raise these
  values on machines with more memory.
- `android/local.properties` and `*.iml` are machine-generated and ignored.

## Commands

Run from `apps/mobile`.

```bash
flutter pub get --enforce-lockfile
flutter analyze
flutter test
flutter build apk --debug
flutter run --dart-define=QUIRA_API_BASE_URL=http://10.0.2.2:8080/api/v1
```

## Configuration

| Define | Default | Notes |
| --- | --- | --- |
| `QUIRA_ENV` | `development` | `development`, `staging` or `production` |
| `QUIRA_API_BASE_URL` | `http://10.0.2.2:8080/api/v1` | Absolute URL. HTTPS is mandatory in production. |
| `QUIRA_DATABASE_NAME` | `quira.db` | Local SQLite file name |

`10.0.2.2` is the Android emulator alias for the host machine. A physical
device needs the host's LAN address or a deployed API. Configuration is
validated when local dependencies open at boot.

## Local database policy

- The schema version is explicit and upgrades fail loudly until a migration is
  registered. Schema 4 preserves onboarding and adds delivery/lesson caches plus
  the outbox step link.
- The local curriculum and delivery caches are disposable and may be replaced
  wholesale. The response outbox is durable, but the server remains authoritative
  for evidence, diagnosis and mastery.
- Learner evidence, sessions and server decisions are not authored on the
  device. Do not add them as ad-hoc local tables.
- Deterministic offline evaluation may only be presented as such. An
  AI-dependent decision is never simulated while offline.

## Structure

```text
lib/
  app/                        boot flow: splash, retry, onboarding/shell switch
  core/config/                build-time configuration
  core/database/              SQLite lifecycle, metadata, onboarding and caches
  core/network/               HTTP client and Problem Details mapping
  core/auth/                  secure session store and auth repository
  core/design/                tokens and subject visuals
  core/theme/                 Material theme built on the tokens
  features/onboarding/        setup: pure rules, profile, repository, screen
  features/learning/          delivery, lesson models, repository and controller
  features/shell/             destinations, bottom bar and rail
  features/home|learn|progress|profile/
  shared/widgets/             reusable design-system controls
test/
  support/                    in-memory repository and pump helpers
screenshots/                  PNG fixtures captured by the screenshot test
android/                      Android runner (AGP 9.1, Gradle 9.3.1)
```
