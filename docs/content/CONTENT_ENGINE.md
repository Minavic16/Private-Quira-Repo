# Quira Content Engine Specification

**Status:** approved direction with a **synthetic internal implementation**. The
canonical package contract, validator, lifecycle, forward migration, PostgreSQL
adapter, `quira-content` CLI and internal delivery queries exist and are tested
with synthetic fixtures. The existing question/version tables remain the question
bank; packages reference them rather than creating a second one. **No production
curriculum, staff HTTP API, learner delivery endpoint or session pinning exists.**
**Approved by:** D-022 and
[ADR 0017](../adr/0017-governed-content-engine.md) (2026-11-27). **Last
reviewed:** 2026-11-29.

Current implementation status remains authoritative in
[`README.md`](../../README.md). Curriculum source, licensing and initial seed
content remain open under D6/O-010.

---

## 1. Purpose

The Content Engine is the governed source of truth for what learners are taught
and assessed on. It exists so that:

- every published lesson, question and assessment can be traced to a source,
  author, reviewer and version;
- a learner session is never silently changed by a content edit;
- content can be validated, approved, published, rolled back and deprecated
  without editing production rows by hand;
- AI can assist authoring without gaining publishing authority;
- multi-subject breadth can be delivered without inventing curriculum structure.

The Content Engine is separate from the Learning Engine and from AI
orchestration. It produces **published content packages**; the Learning Engine
decides how a learner moves through them.

---

## 2. Scope and boundaries

### 2.1 Owns

- structured content packages and their manifests;
- lesson, step, media, question and assessment definitions in authored form;
- provenance and licensing metadata;
- validation, review and approval workflow;
- immutable published versions;
- scope-aware delivery manifests;
- dependency declarations and compatibility checks;
- rollback and deprecation;
- content CI/CD and the Git-backed authoring source;
- publish/approve/rollback audit events.

### 2.2 Does not own

- learner sessions, responses, evidence or mastery decisions;
- adaptive next-action policy;
- AI model selection, prompts or live provider calls;
- runtime learner state;
- official JAMB/WAEC alignment claims without documented evidence.

### 2.3 Relationship to existing schema

The Phase 2 schema already provides:

- `curriculum_sources`, `subjects`, `topics`, `learning_objectives`,
  `competencies` and `curriculum_external_refs`;
- `questions`, immutable `question_versions`, `assessment_criteria`;
- `learning_sessions`, `assessment_sessions`, `responses`;
- append-only evidence, diagnosis and mastery records.

These are foundations. The Content Engine adds packages, lessons, steps, media
metadata, publishing state, dependency records and delivery manifests in the
forward migration `20261128000100_content_engine.sql`; the synthetic internal
implementation is described in §16. It does not duplicate the curriculum or
question model: packages reference existing curriculum and question rows.

---

## 3. Content package contract

A **content package** is the unit of authoring, validation, approval, publishing,
delivery and rollback. It is content-addressed and immutable once published.

### 3.1 Package manifest

Every package has a manifest with at least:

| Field | Required | Meaning |
| --- | --- | --- |
| `package_id` | Yes | Stable UUIDv7 identity across versions |
| `package_version` | Yes | Monotonic version, e.g. `1.0.0` or integer |
| `schema_version` | Yes | Manifest/package schema contract |
| `title` | Yes | Human-readable package title |
| `description` | Yes | What the package teaches and for whom |
| `exam_context` | Yes | Target examination/context, if any |
| `subject_ids` | Yes | One or more local subject IDs |
| `topic_ids` | Yes | Local topics covered |
| `objective_ids` | Yes | Learning objectives addressed |
| `locale` | Yes | BCP 47 language tag |
| `license` | Yes | Licence identifier and note |
| `provenance` | Yes | Source rows, authors, reviewers, AI assistance |
| `dependencies` | Yes | Package, objective, media and question dependencies |
| `lessons` | Yes | Ordered lesson definitions |
| `question_refs` | Yes | Question/version references or embedded definitions |
| `assets` | Yes | Media metadata and content hashes |
| `content_hash` | Yes | SHA-256 of the canonical package payload |
| `created_at` | Yes | UTC timestamp |
| `approved_at` | On approval | UTC timestamp and approver |
| `published_at` | On publish | UTC timestamp and publisher |
| `deprecated_at` | On deprecation | UTC timestamp and reason |

The manifest must not contain untyped “misc” fields that bypass validation.

The package also carries the artefacts needed to teach and interpret responses:

- answer keys and accepted-answer variants;
- feedback definitions keyed to answer classes, misconceptions and hints;
- remediation references to objectives, lessons or prerequisite material;
- validation results and the validator version;
- the change history and review record for this version;
- the publication record once published.

These are versioned with the package. A package that references a question but
cannot supply its answer key and feedback contract is incomplete.

### 3.2 Lesson definition

A lesson is a structured instructional sequence, not a blob of prose. Each
lesson has:

- `lesson_id`, `title`, `objective_ids`, `estimated_minutes`;
- `prerequisites` (objective or lesson references);
- ordered `steps`;
- accessibility metadata;
- a completion policy that does not equate completion with mastery.

A step has a `step_type` and explicit purpose. Supported step types for the
first implementation:

| Step type | Purpose |
| --- | --- |
| `orient` | Set the goal, context and relevance |
| `activate` | Surface prior knowledge or a productive challenge |
| `explain` | Teach a concept progressively |
| `visual` | Diagram, representation or worked visual |
| `worked_example` | Model a complete solution with reasoning |
| `guided_practice` | Learner attempts with hints/scaffolding |
| `check` | Embedded question with answer-responsive feedback |
| `independent_practice` | Unsupported application |
| `reflect` | Learner explains what changed in their understanding |
| `retrieval` | Delayed recall/application of earlier material |

Each step declares:

- the objective(s) it serves;
- the evidence it is intended to produce, if any;
- whether it is required or optional;
- its feedback policy;
- any media references and alt text;
- any adaptation/branching conditions.

A step that produces no evidence is allowed for instruction, but it cannot be
counted as mastery evidence.

### 3.3 Question references

The Content Engine must not create a second question bank. Questions remain
versioned in the existing `questions` / `question_versions` model, extended as
needed. A package may:

- reference published `question_version_id`s; or
- include authored question definitions that are materialized into the question
  model during package validation/publishing.

Every question must have an objective, assessment purpose, expected evidence,
acceptable answers, answer key, feedback definitions, remediation reference
where applicable, cognitive demand, task complexity, complexity rationale and at
least one required criterion, as required by the assessment model. Feedback must
be answer-responsive, not only correct/incorrect.

A published package references exact question versions. It never references “the
current version” of a question. Question publication keeps its existing
`draft → in_review → published → retired` lifecycle; package approval does not
replace or bypass it, and a package may only reference question versions that
are published at package validation time.

### 3.4 Media and assets

Media metadata is stored in PostgreSQL; bytes live in object storage behind a
domain port. Each asset records:

- content hash;
- media type;
- byte size;
- dimensions/duration where applicable;
- alt text or transcript;
- licence/provenance;
- storage key, not a permanent public URL.

Published assets are immutable. Replacing an asset creates a new asset record and
a new package version.

---

## 4. Provenance and licensing

Provenance is mandatory, not optional metadata.

Every package records:

- curriculum source row(s), including publisher, version, retrieval time,
  content hash and licence note;
- author(s) and reviewer(s);
- whether AI assisted any part of the content, with provider, model, prompt or
  generation-contract version where applicable;
- human edits and the review history, including who changed what and when;
- validation results and the validator version;
- external curriculum references and their `verified` / `inferred` /
  `unverified` status;
- transformations applied to source material;
- permission or licence basis for redistribution;
- publication history for the package identity.

Rules:

- No package can be validated without a licence note and source provenance.
- A verified external mapping requires confidence and evidence.
- Missing hierarchy is not invented. A package may cover only the objectives it
  can actually support.
- Official JAMB/WAEC alignment is not claimed without documented evidence.
- AI-generated or AI-edited content must be labelled and reviewed by a human
  before approval.
- The package manifest and published artifact retain the provenance of the
  version that was approved, even if later source metadata changes.

---

## 5. Lifecycle

```text
draft ──► validated ──► approved ──► published ──► deprecated
  │           │             │             │
  └───────────┴─────────────┴─────────────┘
        rejection returns to draft with reasons
```

### 5.1 States

| State | Meaning | Mutable? |
| --- | --- | --- |
| `draft` | Author is still working | Yes, by an authorized author |
| `validated` | Automated and editorial validation passed; not approved | Limited metadata only |
| `approved` | An authorized human approved this exact artifact | No content changes |
| `published` | Available for delivery; immutable | No; only deprecation metadata |
| `deprecated` | No new sessions should start; existing pinned sessions may finish | No content changes |

### 5.2 Transition guards

| Transition | Guard |
| --- | --- |
| `draft → validated` | Schema, referential, educational, provenance, licence and accessibility checks pass |
| `validated → approved` | Authorized human reviewer approves the exact content hash |
| `approved → published` | Publish job verifies hash, dependencies and scope; writes audit event |
| `published → deprecated` | Authorized publisher gives a reason; existing pinned sessions unaffected |
| `draft/validated → draft` | Rejection with reasons; previous state retained in audit history |

Invalid transitions are rejected. A published package cannot return to draft. A
deprecated package cannot be republished under the same version; a new version is
required.

### 5.3 Approval and publishing authority

- Authors can create and edit drafts.
- Reviewers can validate/approve within their scope.
- Publishers can publish approved packages.
- Administrators can manage roles, but role administration is audited.
- AI cannot approve or publish.
- The same person may hold more than one role only if the deployment policy
  allows it; the audit record must show the actual actor.

The exact role-assignment policy is an operational decision, not a reason to
weaken the lifecycle.

---

## 6. Immutability and session version pinning

### 6.1 Published immutability

Once published:

- the package payload and content hash cannot change;
- lesson steps, question references, assets and provenance cannot be edited in
  place;
- corrections create a new package version;
- deprecation changes availability metadata, not the published payload;
- the published artifact remains readable for audit and for sessions that pinned
  it.

Database triggers and/or storage-level immutability must enforce this, not only
application code.

### 6.2 Session pinning

When a learning session starts, the Learning Engine pins:

- `package_id` and `package_version`;
- `lesson_id` and lesson version;
- every `question_version_id` used;
- asset hashes for delivered media;
- the manifest/content hash.

All responses, evidence and feedback in that session reference the pinned
versions. A later publish, rollback or deprecation must not change what the
learner saw or what the evidence means.

If a pinned version is unavailable due to an operational error, the session must
fail explicitly or pause with a recoverable message. It must not silently
substitute a different version.

### 6.3 Resumption

A resumed session uses the same pinned versions. If the learner starts a new
session, it may use the current published version according to the delivery
policy. The transition between versions is recorded so progress is explainable.

---

## 7. Scope-aware delivery

Delivery is not “return every published package”. A delivery request declares a
scope, and the Content Engine returns only content that is:

- published and not deprecated for new sessions;
- compatible with the requested schema/app version;
- authorized for the learner/cohort;
- available in the requested locale;
- complete with its dependencies and assets;
- within the requested subject/topic/objective scope.

Scope dimensions:

| Dimension | Examples |
| --- | --- |
| Curriculum | exam context, subject, topic, objective, prerequisite path |
| Learner | authenticated learner, guest, cohort/entitlement |
| Locale | language and regional variant |
| Platform | app/schema version, offline package capability |
| Release | published channel, preview/draft channel for staff only |
| Remediation | prerequisite/remediation path requested by the Learning Engine |
| Device | storage/bandwidth constraints for offline bundles |

The delivery manifest includes package versions, content hashes, asset sizes and
dependency closure so the client can verify what it downloaded and detect stale
or partial bundles.

Draft/preview content is never delivered to learners. It may be delivered only to
an authenticated staff preview scope and must be clearly marked.

---

## 8. Dependencies and compatibility

A package declares dependencies on:

- curriculum objectives/topics that must exist and be active;
- prerequisite packages or lessons;
- question versions and assessment criteria;
- media assets;
- package schema version;
- minimum client/app contract version.

Validation rejects:

- missing dependencies;
- dependency cycles;
- references to draft, retired or deprecated content where a published version
  is required;
- incompatible schema versions;
- objective/question mismatches;
- packages that claim coverage they cannot support.

Deprecating a package does not break sessions that already pinned it. New
sessions must resolve a non-deprecated replacement or report that the content is
unavailable. Dependency resolution is deterministic and recorded in the delivery
manifest.

---

## 9. Rollback

Rollback is a controlled publish operation, not a database restore.

To roll back:

1. Select a previously published, immutable package version.
2. Verify its dependencies and assets are still available.
3. Publish it as the active version for the affected scope.
4. Record the rollback reason, actor, previous version and new active version.
5. Leave the superseded version readable and leave existing pinned sessions
   untouched.

Rollback must not delete the faulty version. It remains available for
investigation and audit. If the previous version cannot be made available, the
operation fails closed rather than serving partial content.

---

## 10. Content CI/CD and Git-backed authoring

### 10.1 Git as the authoring source

Authored content lives in a Git repository or a Git-backed content store, not
only in production database rows. The source includes:

- package manifests;
- lesson/step definitions;
- question definitions or references;
- media metadata and asset pointers;
- provenance and licence records;
- validation configuration;
- review/approval metadata.

Git history provides diffs, review and attribution. A database publish record
provides the operational state.

### 10.2 Pipeline

```text
authoring branch
   │
   ├─ schema validation
   ├─ referential validation against curriculum/question IDs
   ├─ educational validation (objective, evidence, criteria, answer keys)
   ├─ provenance/licence validation
   ├─ accessibility and localization checks
   ├─ duplicate/conflict checks
   ├─ deterministic package build + content hash
   ▼
review and approval
   ▼
publish job (idempotent, audited)
   ▼
delivery manifest / database active version
```

The pipeline must be reproducible: the same source and toolchain produce the same
package hash. A failed validation blocks approval. A failed publish leaves the
previous active version in place.

### 10.3 Content CI checks

At minimum:

- manifest schema and required fields;
- all referenced IDs exist and are compatible;
- every lesson step has a purpose and objective;
- every question has an objective, purpose, evidence intent and criteria;
- answer keys are internally consistent;
- retention/transfer requirements are represented correctly;
- media exists, hashes match and alt text/transcript is present where required;
- licence/provenance is present;
- no official-alignment claim without evidence;
- no duplicate stable IDs or conflicting versions;
- no duplicate or near-duplicate questions within the declared scope;
- prerequisite and dependency ordering is valid;
- unsupported or untraceable claims are rejected;
- package dependency closure is complete and acyclic;
- published payload is immutable and content-addressed.

Educational quality review remains a human responsibility; CI proves structure,
not pedagogical soundness.

---

## 11. Storage model

Logical storage:

| Store | Responsibility |
| --- | --- |
| Git / Git-backed authoring store | Authored source, review history, package manifests |
| Object storage | Media bytes, content-addressed |
| PostgreSQL | Package/version metadata, lifecycle state, dependencies, delivery manifests, publish/rollback audit, references to question/curriculum rows |
| Immutable package artifact | Canonical serialized package with hash, retained for audit and reproducible delivery |

The database is the operational source of truth for what is published. Git is the
authoring source of truth. A publish record must identify the Git commit/tree or
equivalent source revision and the package hash.

The exact object-storage provider remains open (P-003); local development may use
a filesystem adapter.

---

## 12. API surface

The HTTP contract below is a candidate and is **not implemented**; it is not in
`contracts/openapi/quira.v1.json`. The operator CLI in §12.3 is implemented.

### 12.1 Learner delivery (authenticated or guest)

| Method | Path | Purpose |
| --- | --- | --- |
| GET | `/api/v1/content/subjects` | Published subjects available to the learner |
| GET | `/api/v1/content/subjects/{subject_id}/manifest` | Delivery manifest for a subject |
| GET | `/api/v1/content/packages/{package_id}/versions/{version}` | Published package metadata |
| GET | `/api/v1/content/lessons/{lesson_id}` | Pinned or current published lesson, by scope |
| GET | `/api/v1/content/assets/{asset_id}` | Signed asset URL or redirect |

### 12.2 Authoring and publishing (staff only)

| Method | Path | Purpose |
| --- | --- | --- |
| POST | `/api/v1/content/packages` | Create a draft package |
| POST | `/api/v1/content/packages/{package_id}/validate` | Run validation |
| POST | `/api/v1/content/packages/{package_id}/approve` | Approve an exact hash |
| POST | `/api/v1/content/packages/{package_id}/publish` | Publish an approved version |
| POST | `/api/v1/content/packages/{package_id}/deprecate` | Deprecate a published version |
| POST | `/api/v1/content/packages/{package_id}/rollback` | Activate a prior published version |

These routes require explicit staff roles and audit events. They must not be
exposed before authentication and authorization are implemented.

### 12.3 Authoring CLI

A command-line surface is the first practical authoring path before a staff UI.
The implemented commands are:

```text
quira-content validate <package.json> [--catalog <catalog.json>] [--seal] [--out <file>] [--json]
quira-content inspect <package.json> | --package-id <id> --version <version> [--db]
quira-content diff <left.json> <right.json> | --package-id <id> --from <version> --to <version> [--db]
quira-content approve --package-id <id> --version <version> --hash <sha256> --actor <id> [--role <role>] [--db]
quira-content release --package-id <id> --version <version> --actor <id> --channel <channel> --locale <locale> [--db]
quira-content rollback --package-id <id> --to <version> --actor <id> --channel <channel> --locale <locale> [--db]
quira-content deprecate --package-id <id> --version <version> --actor <id> --reason <text> [--db]
quira-content delivery --channel <channel> --locale <locale> [--schema-version <version>] [--db]
```

`validate`, `inspect` and `diff` can run offline against files and a catalogue
snapshot. The other operations require `--db` and `DATABASE_URL`. The CLI calls
the same validation, lifecycle and publishing service used by the repository; it
does not bypass approval, immutability or audit rules, and it never writes learner
records. Validation failure returns a non-zero exit code.

---

## 13. Testing strategy

| Layer | Required tests |
| --- | --- |
| Manifest schema | Required fields, unknown-field rejection, version and locale validity |
| Referential integrity | Missing subject/topic/objective/question/asset references, cross-subject mismatches |
| Educational validation | Objective, purpose, evidence intent, answer key, feedback and criteria completeness |
| Provenance/licence | Missing source, missing licence, unverified official-alignment claim |
| Dependency graph | Missing dependency, cycle, incompatible schema version, deprecated reference |
| Determinism | Same source and toolchain produce the same canonical payload and hash |
| Immutability | Published payload and hash cannot be edited; database/storage rejects mutation |
| Lifecycle | Every legal transition succeeds; every illegal transition is rejected and audited |
| Pinning | A session keeps its pinned versions across publish, deprecate and rollback |
| Delivery | Scope filtering, locale/platform compatibility, dependency closure and stale-client handling |
| Rollback | Prior version becomes active; faulty version remains readable; incomplete target fails closed |
| Security | AI/service identity cannot approve or publish; unauthorized actor receives `403` and is audited |
| Native database | Forward migrations and the full publish/rollback path run on disposable native PostgreSQL |

Tests must use fixtures that include at least one invalid package per rule. A
schema-valid package with a wrong answer key is still a failure. Educational
quality review remains human; automated tests prove contract and traceability,
not pedagogical soundness.

---

## 14. Audit and observability

Record:

- package created, validated, approved, published, deprecated and rolled back;
- actor, role, timestamp, request ID;
- package ID/version and content hash;
- source Git revision;
- validation failures and rejection reasons;
- dependency resolution result;
- delivery manifest version and scope;
- any pinned-version failure.

Metrics: publish latency, validation failure rate, package size, asset download
failures, stale-client manifest requests. Do not log learner responses or full
package payloads by default.

---

## 15. Failure modes

| Failure | Required behaviour |
| --- | --- |
| Missing provenance/licence | Validation fails; no approval |
| Missing objective/question/asset | Validation fails with a specific reference |
| Dependency cycle | Validation fails |
| Hash mismatch | Publish fails; previous version remains active |
| Unauthorized approve/publish | `403`; audit attempt |
| Published payload edited | Database/storage rejects; incident |
| Pinned version unavailable | Session pauses/fails explicitly; no silent substitution |
| Rollback target incomplete | Rollback fails closed |
| Deprecated package requested for a new session | Resolve replacement or report unavailable |
| Stale client manifest | Return compatibility guidance; do not serve incompatible content |

---

## 16. Implementation status

**Snapshot:** 2026-11-29. The implementation is uncommitted and uses synthetic
fixtures only. It is an internal subsystem, not a production publishing service.

| Capability | Status |
| --- | --- |
| Content Engine direction and this specification | Approved 2026-11-27 |
| Package manifest and schema | **Implemented:** strict canonical contract, canonical JSON, SHA-256 sealing and stable IDs in `domain/content/model.rs` |
| Lesson/step model | **Implemented as a contract:** all documented step types, evidence intent, accessibility, completion policy; no learner runtime |
| Content tables/migrations | **Implemented forward migration** `20261128000100_content_engine.sql`; applied under PGlite; native PostgreSQL unverified |
| Validation pipeline | **Implemented:** structural, referential, scope, provenance, licence, accessibility, question, asset, dependency-cycle and coverage checks with a deterministic report |
| Git-backed authoring | **Partial:** packages are files in Git and the CLI records a Git revision; no Git hook, automated content CI or authoring UI |
| Approval/publish/rollback workflow | **Implemented:** `draft → validated → approved → published → deprecated`, exact-hash approval, human reviewer/publisher guards, immutable published payloads, rollback by republishing a published version |
| Delivery manifests and scope resolution | **Implemented as internal queries:** deterministic dependency closure, asset hashes and most-specific active release selection; no learner HTTP endpoint |
| Content API | **Not implemented:** the CLI is the only operator surface; there is no staff HTTP API or OpenAPI surface |
| Existing question/version lifecycle | **Implemented foundation, unchanged:** packages reference exact published `question_versions`; package approval never publishes a question |
| Curriculum seed/import | **Not implemented; D6/O-010 open** |

### 16.1 Implemented modules and commands

| Path | Purpose |
| --- | --- |
| `services/api/src/domain/content/model.rs` | Canonical package, lesson, question, asset, provenance, dependency and remediation types; canonicalisation and hashing |
| `services/api/src/domain/content/validation.rs` | Validator, catalogue snapshot and deterministic issue report |
| `services/api/src/domain/content/lifecycle.rs` | Transition guards, actor authority, immutability predicates and package diff |
| `services/api/src/content/mod.rs` | Application service, repository port, release/delivery manifest types and scope matching |
| `services/api/src/content/memory.rs` | In-memory adapter for unit and end-to-end tests |
| `services/api/src/repository/content.rs` | PostgreSQL adapter and explicit-SQL persistence |
| `services/api/src/bin/quira-content.rs` | `quira-content` operator CLI |
| `services/api/migrations/20261128000100_content_engine.sql` | Forward-only schema, lifecycle triggers, immutability and append-only history |

CLI operations:

```text
quira-content validate <package.json> [--catalog <catalog.json>] [--db --actor <id>] [--seal] [--json]
quira-content inspect <package.json> | --package-id <id> --version <version> [--db]
quira-content diff <left.json> <right.json> | --package-id <id> --from <version> --to <version> [--db]
quira-content approve --package-id <id> --version <version> --hash <sha256> --actor <id> [--db]
quira-content release --package-id <id> --version <version> --actor <id> --channel <channel> --locale <locale> [--db]
quira-content rollback --package-id <id> --to <version> --actor <id> --channel <channel> --locale <locale> [--db]
quira-content deprecate --package-id <id> --version <version> --actor <id> --reason <text> [--db]
quira-content delivery --channel <channel> --locale <locale> [--schema-version <version>] [--db]
```

`--db` operations require `DATABASE_URL`. The CLI does not expose a network
listener and cannot write learner records.

### 16.2 Verification evidence

- `cargo fmt`, `cargo check`, `cargo clippy -D warnings` passed.
- 131 library tests passed, including the content model, validator, lifecycle and
  service tests.
- 6 synthetic end-to-end content tests passed: validate, approve, release,
  scoped delivery, supersede, rollback, deprecate, invalid-package rejection and
  dependency closure.
- 6 static migration contract tests passed.
- 5 CLI tests passed for `validate`, `inspect`, `diff` and `help`.
- 39 Content Engine invariants passed under PGlite PostgreSQL 18.7 (WASM),
  including illegal transitions, published/asset/audit immutability, release
  scope uniqueness, hash mismatch rejection, draft dependency rejection and
  append-only history. All three migrations applied to an empty PGlite database:
  43 tables, 221 `CHECK` constraints, 100 foreign keys, 31 unique constraints,
  46 non-internal triggers, 124 indexes and 2 views.
- A gated native-PostgreSQL content test exists but **returned early** because
  `TEST_DATABASE_URL` was unset. PGlite is supporting evidence only.

### 16.3 Known gaps

- No production curriculum, licensed source or approved seed content (D6/O-010).
- No staff authentication, HTTP authoring API or review UI; the CLI trusts the
  operator-supplied actor id and role.
- No learner delivery endpoint; public delivery remains blocked by native auth
  and ownership enforcement.
- No session pinning or Learning Engine runtime; published packages are not yet
  consumed by learners.
- Git revision capture is manual; no content CI workflow or Git hook is wired.
- Assets store metadata and a storage key only; the object-storage port is not
  implemented.
- Authored questions without an exact published `question_version_id` may be
  validated but cannot be approved or released. Materialising authored questions
  into the question bank is not implemented.
- Native PostgreSQL migration and adapter behaviour are not yet verified.

**Gate:** no production content may be published until D6/O-010 resolves source
and licensing, the native PostgreSQL gate passes, staff authentication exists and
the Learning Engine can pin published versions. Synthetic fixtures are not
curriculum content.

---

## 17. Open items

- D6/O-010: curriculum source, licence, subject/topic scope and seed content.
- Exact multi-subject breadth and MVP acceptance criteria (D-021).
- Object-storage provider (P-003).
- Authoring UI and review tooling.
- Localization scope and translation workflow.
- Media accessibility requirements beyond alt text/transcripts.
- Whether packages are stored as one artifact per subject/topic or a larger
  bundle; the manifest must support both without changing identity rules.
- Retention of deprecated packages and audit artifacts.

These are not approved by this specification. They must be decided before the
relevant implementation work.

---

## 18. References

- [D-022](../../DECISIONS.md) — governed Content Engine.
- [ADR 0017](../adr/0017-governed-content-engine.md) — accepted direction.
- [Learning Engine specification](../learning/LEARNING_ENGINE.md) — consumer of
  published packages.
- [Assessment model](../domain/ASSESSMENT_MODEL.md) — question/version rules.
- [Domain model](../domain/DOMAIN_MODEL.md) — curriculum and provenance model.
- [D-017](../../DECISIONS.md) — CDG boundary and provenance.
- [ROADMAP.md](../../ROADMAP.md) — implementation sequence.
