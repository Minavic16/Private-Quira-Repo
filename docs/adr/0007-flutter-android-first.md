# ADR 0007 — Flutter, Android-first

- **Status:** Accepted
- **Date:** 2026-10-30
- **Deciders:** Quira engineering

## Context

Quira's initial learners are Nigerian JAMB UTME candidates, predominantly on
Android devices with varied performance, storage and connectivity. The interface
must be distinctive, calm and performant, with reliable offline study.

The existing web prototype is a design experiment, not a genuine mobile
application. Wrapping it in a web view would not provide reliable offline
storage, native performance or a credible mobile product.

## Decision

Use Flutter and Dart for the production application, validated on Android first.
Use `sqflite` for local persistence and keep educational policy out of widgets.

Do not target iOS in Phase 1. Do not treat the React prototype as the production
client.

## Consequences

**Positive**

- One codebase and a custom interface across future platforms.
- Mature local database options and offline support.
- Android-first keeps performance validation aligned with the initial market.

**Negative**

- Flutter/Dart add a fourth language and toolchain to the repository (with Rust,
  TypeScript and SQL).
- The current environment lacks the SDK, so Phase 1 mobile verification is
  blocked.
- Platform runner generation and device testing require additional setup.

**Constraints**

- Measure cold start, memory, frame time and storage on a low-end Android device
  before Phase 5 exit.
- Accessibility and text scaling are acceptance criteria, not polish.
- Native Kotlin may be evaluated only if Flutter cannot meet measured device
  requirements; language preference is not a reason.

## Alternatives considered

1. **React Native.** Rejected: the required production mobile stack is
   Flutter/Dart, and the existing React prototype is web-only.
2. **Native Kotlin only.** Deferred: higher cost for a small team and no current
   need for deep platform integration.
3. **Web app / PWA.** Rejected: does not satisfy the requirement for a genuine
   mobile application or reliable offline behaviour.
