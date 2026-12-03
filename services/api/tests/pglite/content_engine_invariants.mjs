// Content Engine database invariants under PGlite (PostgreSQL 18 WASM).
//
// Run from any directory with:
//   PGLITE_MODULE=/tmp/opencode/pglite/node_modules/@electric-sql/pglite/dist/index.js \
//     node services/api/tests/pglite/content_engine_invariants.mjs
//
// PGlite is supporting evidence, not a substitute for the native PostgreSQL
// gate. The script applies the same forward migrations the Rust runner applies.

import { randomUUID } from 'node:crypto';
import { readFile } from 'node:fs/promises';

const modulePath = process.env.PGLITE_MODULE ?? '@electric-sql/pglite';
const { PGlite } = await import(modulePath);

const MIGRATIONS = [
  '../../migrations/20261030000100_foundation.sql',
  '../../migrations/20261030000200_domain_foundation.sql',
  '../../migrations/20261128000100_content_engine.sql',
];

const db = new PGlite();
for (const path of MIGRATIONS) {
  await db.exec(await readFile(new URL(path, import.meta.url), 'utf8'));
}

const q = (sql, params = []) => db.query(sql, params);
const one = async (sql, params = []) => (await q(sql, params)).rows[0];
const expectError = async (label, sql, params, expectedCode) => {
  try {
    await q(sql, params);
  } catch (error) {
    const code = error.code ?? error.cause?.code;
    if (code !== expectedCode) {
      throw new Error(`${label}: expected ${expectedCode}, got ${code}: ${error.message}`);
    }
    console.log(`ok: ${label} (${code})`);
    return;
  }
  throw new Error(`${label}: expected ${expectedCode}, but the statement succeeded`);
};
const ok = (label) => console.log(`ok: ${label}`);

const source = randomUUID();
const subject = randomUUID();
const topic = randomUUID();
const objective = randomUUID();
const question = randomUUID();
const questionVersion = randomUUID();
const otherSource = randomUUID();
const assetId = `asset-${randomUUID()}`;
const hashA = 'a'.repeat(64);
const hashB = 'b'.repeat(64);
const packageA = randomUUID();
const packageB = randomUUID();
const packageC = randomUUID();
const releaseA = randomUUID();
const releaseC = randomUUID();
const releaseD = randomUUID();
const validation = randomUUID();
const lifecycle = randomUUID();
const manifest = randomUUID();

await q(
  "INSERT INTO curriculum_sources (id, source_key, title, source_type) VALUES ($1::uuid, $2, 'Synthetic source', 'cdg_export')",
  [source, `synthetic-${source}`],
);
await q(
  "INSERT INTO curriculum_sources (id, source_key, title, source_type) VALUES ($1::uuid, $2, 'Other synthetic source', 'cdg_export')",
  [otherSource, `synthetic-${otherSource}`],
);
await q(
  "INSERT INTO subjects (id, code, title, source_id) VALUES ($1::uuid, $2, 'Synthetic Mathematics', $3::uuid)",
  [subject, `SYN-${subject.slice(0, 8)}`, source],
);
await q(
  "INSERT INTO topics (id, subject_id, code, title) VALUES ($1::uuid, $2::uuid, 'SYN-ALG', 'Synthetic Algebra')",
  [topic, subject],
);
await q(
  `INSERT INTO learning_objectives
     (id, topic_id, code, statement, cognitive_demand, task_complexity, complexity_rationale)
   VALUES ($1::uuid, $2::uuid, $3, 'Synthetic objective statement.', 'understand', 2,
           'Synthetic complexity rationale.')`,
  [objective, topic, `SYN-OBJ-${objective.slice(0, 8)}`],
);
await q(
  "INSERT INTO questions (id, objective_id, question_key, status) VALUES ($1::uuid, $2::uuid, $3, 'published')",
  [question, objective, `synthetic-question-${question}`],
);
await q(
  `INSERT INTO question_versions
     (id, question_id, objective_id, version_number, stem, question_type, assessment_purpose,
      expected_evidence, acceptable_answers, cognitive_demand, task_complexity,
      complexity_rationale, content_hash)
   VALUES ($1::uuid, $2::uuid, $3::uuid, 1, 'Synthetic question stem?', 'single_choice',
           'formative', 'Synthetic expected evidence.', $4::jsonb, 'understand', 2,
           'Synthetic complexity rationale.', $5)`,
  [questionVersion, question, objective, '["synthetic answer"]', 'd'.repeat(64)],
);

const insertPackage = (id, version, status, hash, title = 'Synthetic package') =>
  q(
    `INSERT INTO content_package_versions (
        package_id, package_version, schema_version, package_kind, title, description,
        exam_context, locale, license_identifier, license_note, content_hash,
        canonical_payload, status, created_by, created_at
     ) VALUES (
        $1::uuid, $2, 'quira.content.package.v1', 'lesson', $3,
        'Synthetic package used only for database invariants.', 'synthetic', 'en-NG',
        'CC-BY-4.0', 'Synthetic fixture; no third-party content.', $4, $5::jsonb, $6,
        'pglite-fixture', now()
     )`,
    [id, version, title, hash, JSON.stringify({ synthetic: true, version }), status],
  );

await insertPackage(packageA, '1.0.0', 'draft', hashA);
await insertPackage(packageB, '1.0.0', 'draft', hashB);
await insertPackage(packageC, '1.0.0', 'draft', hashB);

// Draft-only children can be edited; published children cannot.
await q(
  "INSERT INTO content_package_subjects (package_id, package_version, subject_id) VALUES ($1::uuid, '1.0.0', $2::uuid)",
  [packageA, subject],
);
await q(
  `INSERT INTO content_assets (
      asset_id, content_hash, media_type, byte_size, alt_text, license_note, source_id, storage_key
   ) VALUES ($1, $2, 'image/png', 1024, 'Synthetic alt text.', 'Synthetic licence note.', $3::uuid, $4)`,
  [assetId, 'c'.repeat(64), source, `synthetic/${assetId}.png`],
);
await q(
  "INSERT INTO content_package_assets (package_id, package_version, asset_id, content_hash) VALUES ($1::uuid, '1.0.0', $2, $3)",
  [packageA, assetId, 'c'.repeat(64)],
);

// Illegal shortcut: draft cannot jump to approved.
await expectError(
  'draft cannot jump to approved',
  "UPDATE content_package_versions SET status = 'approved', approved_at = now(), approved_by = 'reviewer' WHERE package_id = $1::uuid",
  [packageA],
  '23001',
);
await q(
  "UPDATE content_package_versions SET status = 'validated', validated_at = now() WHERE package_id = $1::uuid",
  [packageA],
);
ok('draft -> validated');
await q(
  "UPDATE content_package_versions SET status = 'draft', validated_at = NULL WHERE package_id = $1::uuid",
  [packageA],
);
ok('validated -> draft rejection');
await q(
  "UPDATE content_package_versions SET status = 'validated', validated_at = now() WHERE package_id = $1::uuid",
  [packageA],
);
await q(
  "UPDATE content_package_versions SET status = 'approved', approved_at = now(), approved_by = 'reviewer' WHERE package_id = $1::uuid",
  [packageA],
);
ok('validated -> approved');

// Approved content is immutable.
await expectError(
  'approved payload is immutable',
  "UPDATE content_package_versions SET title = 'Changed title' WHERE package_id = $1::uuid",
  [packageA],
  '23001',
);
await q(
  "UPDATE content_package_versions SET status = 'published', published_at = now(), published_by = 'publisher' WHERE package_id = $1::uuid",
  [packageA],
);
ok('approved -> published');
await expectError(
  'published payload is immutable',
  "UPDATE content_package_versions SET canonical_payload = '{\"tampered\":true}'::jsonb WHERE package_id = $1::uuid",
  [packageA],
  '23001',
);
await expectError(
  'published cannot return to approved',
  "UPDATE content_package_versions SET status = 'approved' WHERE package_id = $1::uuid",
  [packageA],
  '23001',
);
await expectError(
  'published packages cannot be deleted',
  'DELETE FROM content_package_versions WHERE package_id = $1::uuid',
  [packageA],
  '23001',
);
await expectError(
  'published children cannot be inserted',
  "INSERT INTO content_package_topics (package_id, package_version, topic_id) VALUES ($1::uuid, '1.0.0', $2::uuid)",
  [packageA, topic],
  '23001',
);
await expectError(
  'published children cannot be deleted',
  "DELETE FROM content_package_subjects WHERE package_id = $1::uuid",
  [packageA],
  '23001',
);

// Assets are immutable once stored.
await expectError(
  'asset hash cannot change',
  "UPDATE content_assets SET content_hash = $2 WHERE asset_id = $1",
  [assetId, 'e'.repeat(64)],
  '23001',
);
await expectError(
  'assets cannot be deleted',
  'DELETE FROM content_assets WHERE asset_id = $1',
  [assetId],
  '23001',
);

// Validation history and lifecycle audit are append-only.
await q(
  `INSERT INTO content_package_validations (
      id, package_id, package_version, content_hash, validator_version, valid, report
   ) VALUES ($1::uuid, $2::uuid, '1.0.0', $3, 'quira.content.validator.v1', true,
             '{"valid":true,"issues":[]}'::jsonb)`,
  [validation, packageA, hashA],
);
await expectError(
  'validation history cannot change',
  "UPDATE content_package_validations SET valid = false WHERE id = $1::uuid",
  [validation],
  '23001',
);
await expectError(
  'validation history cannot be deleted',
  'DELETE FROM content_package_validations WHERE id = $1::uuid',
  [validation],
  '23001',
);
await q(
  `INSERT INTO content_lifecycle_events (
      id, package_id, package_version, action, from_status, to_status, actor_id,
      actor_role, reason, occurred_at
   ) VALUES ($1::uuid, $2::uuid, '1.0.0', 'publish', 'approved', 'published',
             'publisher', 'publisher', 'Synthetic publish.', now())`,
  [lifecycle, packageA],
);
await expectError(
  'lifecycle events cannot change',
  "UPDATE content_lifecycle_events SET action = 'tampered' WHERE id = $1::uuid",
  [lifecycle],
  '23001',
);
await expectError(
  'lifecycle events cannot be deleted',
  'DELETE FROM content_lifecycle_events WHERE id = $1::uuid',
  [lifecycle],
  '23001',
);

// Controlled release: published package, exact hash, one active release per scope.
await q(
  `INSERT INTO content_releases (
      id, channel, scope_key, subject_id, locale, schema_version, package_id,
      package_version, content_hash, reason, actor_id, created_at
   ) VALUES ($1::uuid, 'stable', $2, $3::uuid, 'en-NG', 'quira.content.package.v1',
             $4::uuid, '1.0.0', $5, 'Synthetic release.', 'publisher', now())`,
  [releaseA, `channel=stable;subject=${subject};topic=-;objective=-;locale=en-NG;schema=quira.content.package.v1;platform=-`, subject, packageA, hashA],
);
ok('release requires a published package');
await expectError(
  'one active release per channel and scope',
  `INSERT INTO content_releases (
      id, channel, scope_key, subject_id, locale, schema_version, package_id,
      package_version, content_hash, reason, actor_id, created_at
   ) VALUES ($1::uuid, 'stable', $2, $3::uuid, 'en-NG', 'quira.content.package.v1',
             $4::uuid, '1.0.0', $5, 'Duplicate active release.', 'publisher', now())`,
  [randomUUID(), `channel=stable;subject=${subject};topic=-;objective=-;locale=en-NG;schema=quira.content.package.v1;platform=-`, subject, packageA, hashA],
  '23505',
);
await expectError(
  'release rejects a draft package',
  `INSERT INTO content_releases (
      id, channel, scope_key, subject_id, locale, schema_version, package_id,
      package_version, content_hash, reason, actor_id, created_at
   ) VALUES ($1::uuid, 'stable', 'draft-scope', NULL, 'en-NG', 'quira.content.package.v1',
             $2::uuid, '1.0.0', $3, 'Draft release.', 'publisher', now())`,
  [randomUUID(), packageB, hashB],
  '23514',
);
await expectError(
  'release rejects a hash mismatch',
  `INSERT INTO content_releases (
      id, channel, scope_key, subject_id, locale, schema_version, package_id,
      package_version, content_hash, reason, actor_id, created_at
   ) VALUES ($1::uuid, 'stable', 'wrong-hash-scope', NULL, 'en-NG', 'quira.content.package.v1',
             $2::uuid, '1.0.0', $3, 'Wrong hash release.', 'publisher', now())`,
  [randomUUID(), packageA, hashB],
  '23514',
);

await q(
  `INSERT INTO content_release_packages (release_id, package_id, package_version, content_hash, role)
   VALUES ($1::uuid, $2::uuid, '1.0.0', $3, 'primary')`,
  [releaseA, packageA, hashA],
);
ok('release package records the primary package');

// A release cannot smuggle in a draft dependency.
await q(
  `INSERT INTO content_releases (
      id, channel, scope_key, subject_id, locale, schema_version, package_id,
      package_version, content_hash, reason, actor_id, created_at
   ) VALUES ($1::uuid, 'preview', 'dependency-scope', NULL, 'en-NG',
             'quira.content.package.v1', $2::uuid, '1.0.0', $3,
             'Synthetic dependency release.', 'publisher', now())`,
  [releaseC, packageA, hashA],
);
await expectError(
  'release dependencies must be published',
  `INSERT INTO content_release_packages (release_id, package_id, package_version, content_hash, role)
   VALUES ($1::uuid, $2::uuid, '1.0.0', $3, 'dependency')`,
  [releaseC, packageB, hashB],
  '23514',
);

// Release history is append-only and an active release may only be superseded.
await expectError(
  'release content cannot change',
  "UPDATE content_releases SET content_hash = $2 WHERE id = $1::uuid",
  [releaseA, hashB],
  '23001',
);
await q(
  "UPDATE content_releases SET status = 'superseded', superseded_at = now() WHERE id = $1::uuid",
  [releaseA],
);
ok('active release -> superseded');
await expectError(
  'a superseded release cannot change again',
  "UPDATE content_releases SET status = 'superseded' WHERE id = $1::uuid",
  [releaseA],
  '23001',
);
await expectError(
  'release rows cannot be deleted',
  'DELETE FROM content_releases WHERE id = $1::uuid',
  [releaseA],
  '23001',
);
await expectError(
  'release package rows cannot change',
  "UPDATE content_release_packages SET role = 'dependency' WHERE release_id = $1::uuid",
  [releaseA],
  '23001',
);
await expectError(
  'release package rows cannot be deleted',
  'DELETE FROM content_release_packages WHERE release_id = $1::uuid',
  [releaseA],
  '23001',
);

// Delivery manifests are immutable snapshots.
await q(
  `INSERT INTO content_delivery_manifests (id, release_id, manifest, content_hash)
   VALUES ($1::uuid, $2::uuid, '{"schema_version":"quira.content.delivery.v1"}'::jsonb, $3)`,
  [manifest, releaseC, 'f'.repeat(64)],
);
await expectError(
  'delivery manifests cannot change',
  "UPDATE content_delivery_manifests SET content_hash = $2 WHERE id = $1::uuid",
  [manifest, hashA],
  '23001',
);
await expectError(
  'delivery manifests cannot be deleted',
  'DELETE FROM content_delivery_manifests WHERE id = $1::uuid',
  [manifest],
  '23001',
);

// Deprecation is metadata-only and final for that version.
await q(
  `UPDATE content_package_versions
      SET status = 'deprecated', deprecated_at = now(), deprecated_by = 'publisher',
          deprecation_reason = 'Synthetic deprecation.'
    WHERE package_id = $1::uuid`,
  [packageA],
);
ok('published -> deprecated');
await expectError(
  'deprecated payload is immutable',
  "UPDATE content_package_versions SET title = 'Changed after deprecation' WHERE package_id = $1::uuid",
  [packageA],
  '23001',
);
await expectError(
  'a deprecated version cannot be republished',
  "UPDATE content_package_versions SET status = 'published' WHERE package_id = $1::uuid",
  [packageA],
  '23001',
);
await expectError(
  'a deprecated version cannot be released',
  `INSERT INTO content_releases (
      id, channel, scope_key, subject_id, locale, schema_version, package_id,
      package_version, content_hash, reason, actor_id, created_at
   ) VALUES ($1::uuid, 'stable', 'deprecated-scope', NULL, 'en-NG',
             'quira.content.package.v1', $2::uuid, '1.0.0', $3,
             'Deprecated release.', 'publisher', now())`,
  [releaseD, packageA, hashA],
  '23514',
);

// References still point at the existing question bank, not a second one.
await expectError(
  'package questions must reference an existing question version',
  `INSERT INTO content_package_questions (
      package_id, package_version, local_id, question_version_id, objective_id, content_hash
   ) VALUES ($1::uuid, '1.0.0', 'q-missing', $2::uuid, $3::uuid, $4)`,
  [packageC, randomUUID(), objective, 'e'.repeat(64)],
  '23503',
);
await q(
  `INSERT INTO content_package_questions (
      package_id, package_version, local_id, question_version_id, objective_id, content_hash
   ) VALUES ($1::uuid, '1.0.0', 'q-linked', $2::uuid, $3::uuid, $4)`,
  [packageC, questionVersion, objective, 'e'.repeat(64)],
);
ok('package question links to the existing question version');

// Content hashes must be lowercase SHA-256.
await expectError(
  'content hashes must be SHA-256 shaped',
  `INSERT INTO content_package_versions (
      package_id, package_version, schema_version, package_kind, title, description,
      exam_context, locale, license_identifier, license_note, content_hash,
      canonical_payload, created_by, created_at
   ) VALUES ($1::uuid, '1.0.0', 'quira.content.package.v1', 'lesson', 'Bad hash',
             'Synthetic package with an invalid hash.', 'synthetic', 'en-NG',
             'CC-BY-4.0', 'Synthetic licence note.', 'not-a-hash', '{}'::jsonb,
             'pglite-fixture', now())`,
  [randomUUID()],
  '23514',
);

const stages = await one("SELECT value FROM app_metadata WHERE key = 'schema_stage'");
if (stages.value !== 'content_engine') {
  throw new Error(`unexpected schema stage: ${stages.value}`);
}
console.log('ok: schema stage recorded');

await db.close();
console.log('content engine invariants passed');
