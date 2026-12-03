//! Live PostgreSQL contract tests for the Content Engine.
//!
//! These run only when `TEST_DATABASE_URL` points at a **disposable** database.
//! They apply migrations, create synthetic content and exercise the same
//! service and adapter used by the CLI. The test deliberately leaves its
//! append-only evidence behind, so the database must be disposable.

use std::path::PathBuf;

use quira_api::{
    content::{
        ContentRepository, ContentService, DeliveryScope, ReleaseRequest,
        memory::MemoryContentRepository,
    },
    db,
    domain::{
        content::{ActorRole, CONTENT_DELIVERY_SCHEMA_VERSION, ContentActor, ContentPackage},
        ids::EntityId,
    },
    repository::content::PostgresContentRepository,
};
use serde_json::Value;
use tokio_postgres::error::SqlState;

struct Seed {
    source: String,
    subject: String,
    topic: String,
    objective: String,
    question: String,
    version: String,
    asset: String,
}

fn id() -> String {
    EntityId::generate().into_string()
}

fn replace_ids(value: &mut Value, replacements: &[(&str, &str)]) {
    match value {
        Value::String(current) => {
            if let Some((_, replacement)) = replacements
                .iter()
                .find(|(original, _)| current == original)
            {
                *current = (*replacement).to_owned();
            }
        }
        Value::Array(items) => {
            for item in items {
                replace_ids(item, replacements);
            }
        }
        Value::Object(map) => {
            for item in map.values_mut() {
                replace_ids(item, replacements);
            }
        }
        _ => {}
    }
}

async fn seed(client: &deadpool_postgres::Client) -> Seed {
    let seed = Seed {
        source: id(),
        subject: id(),
        topic: id(),
        objective: id(),
        question: id(),
        version: id(),
        asset: format!("synthetic-asset-{}", id()),
    };

    client
        .execute(
            "INSERT INTO curriculum_sources (id, source_key, title, source_type)
             VALUES ($1::text::uuid, $2, 'Synthetic content source', 'cdg_export')",
            &[&seed.source, &format!("synthetic-{}", seed.source)],
        )
        .await
        .expect("source fixture");
    client
        .execute(
            "INSERT INTO subjects (id, code, title, source_id)
             VALUES ($1::text::uuid, $2, 'Synthetic Mathematics', $3::text::uuid)",
            &[
                &seed.subject,
                &format!("SYN-{}", &seed.subject[..8]),
                &seed.source,
            ],
        )
        .await
        .expect("subject fixture");
    client
        .execute(
            "INSERT INTO topics (id, subject_id, code, title)
             VALUES ($1::text::uuid, $2::text::uuid, 'SYN-ALG', 'Synthetic Algebra')",
            &[&seed.topic, &seed.subject],
        )
        .await
        .expect("topic fixture");
    client
        .execute(
            "INSERT INTO learning_objectives (
                id, topic_id, code, statement, cognitive_demand,
                task_complexity, complexity_rationale
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3, 'Synthetic objective statement.',
                'understand', 2, 'Synthetic complexity rationale.'
             )",
            &[
                &seed.objective,
                &seed.topic,
                &format!("SYN-OBJ-{}", &seed.objective[..8]),
            ],
        )
        .await
        .expect("objective fixture");
    client
        .execute(
            "INSERT INTO questions (id, objective_id, question_key, status)
             VALUES ($1::text::uuid, $2::text::uuid, $3, 'published')",
            &[
                &seed.question,
                &seed.objective,
                &format!("synthetic-question-{}", seed.question),
            ],
        )
        .await
        .expect("question fixture");
    client
        .execute(
            "INSERT INTO question_versions (
                id, question_id, objective_id, version_number, stem, question_type,
                assessment_purpose, expected_evidence, acceptable_answers,
                cognitive_demand, task_complexity, complexity_rationale, content_hash
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3::text::uuid, 1,
                'Synthetic question stem?', 'single_choice', 'formative',
                'Synthetic expected evidence.', $4::jsonb, 'understand', 2,
                'Synthetic complexity rationale.', $5
             )",
            &[
                &seed.version,
                &seed.question,
                &seed.objective,
                &serde_json::json!(["synthetic answer"]),
                &"d".repeat(64),
            ],
        )
        .await
        .expect("question version fixture");

    seed
}

fn fixture_package(seed: &Seed, package_id: &str) -> ContentPackage {
    let mut value: Value =
        serde_json::from_str(include_str!("fixtures/content/valid_lesson.quira.json"))
            .expect("fixture JSON");
    replace_ids(
        &mut value,
        &[
            ("01920000-0000-7000-8000-000000000001", package_id),
            ("01920000-0000-7000-8000-000000000013", &seed.source),
            ("01920000-0000-7000-8000-000000000010", &seed.subject),
            ("01920000-0000-7000-8000-000000000011", &seed.topic),
            ("01920000-0000-7000-8000-000000000012", &seed.objective),
            ("01920000-0000-7000-8000-000000000014", &seed.version),
            ("fractions-halves-diagram", &seed.asset),
        ],
    );
    ContentPackage::from_value(value).expect("fixture package must parse")
}

fn scope(seed: &Seed) -> DeliveryScope {
    DeliveryScope {
        channel: "stable".to_owned(),
        subject_id: Some(EntityId::parse(&seed.subject).expect("subject id")),
        topic_id: None,
        objective_id: None,
        locale: "en-NG".to_owned(),
        schema_version: CONTENT_DELIVERY_SCHEMA_VERSION.to_owned(),
        platform: None,
    }
}

#[tokio::test]
async fn postgres_content_engine_enforces_lifecycle_release_and_immutability() {
    let database_url = match std::env::var("TEST_DATABASE_URL") {
        Ok(url) => url,
        Err(_) => {
            assert_ne!(
                std::env::var("QUIRA_REQUIRE_DATABASE_TESTS").as_deref(),
                Ok("1"),
                "TEST_DATABASE_URL is required when QUIRA_REQUIRE_DATABASE_TESTS=1; \
                 a skipped database test is not verification"
            );
            eprintln!(
                "skipping PostgreSQL content-engine test: TEST_DATABASE_URL is not set; \
                 point it at a disposable database to run it"
            );
            return;
        }
    };

    let pool = db::connect(&database_url, 2)
        .await
        .expect("disposable test database must be reachable");
    let migrations = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("migrations");
    db::run_migrations(&pool, &migrations)
        .await
        .expect("migrations should apply to a disposable database");
    let client = pool.get().await.expect("test client");
    let seed = seed(&client).await;

    let service = ContentService::new(PostgresContentRepository::new(pool.clone()));
    let author = ContentActor::human("author-1", ActorRole::Author).expect("author");
    let reviewer = ContentActor::human("reviewer-1", ActorRole::Reviewer).expect("reviewer");
    let publisher = ContentActor::human("publisher-1", ActorRole::Publisher).expect("publisher");
    let started = "2026-11-28T12:00:00Z";

    let package_id = id();
    let (record, report) = service
        .ingest_and_validate(
            fixture_package(&seed, &package_id),
            &author,
            Some("synthetic-revision"),
            started,
        )
        .await
        .expect("draft must validate");
    assert!(report.valid, "{:#?}", report.issues);
    let hash = record.package.content_hash.clone().expect("sealed hash");

    service
        .approve(
            &package_id,
            &record.package.package_version,
            &hash,
            &reviewer,
            "2026-11-28T12:05:00Z",
        )
        .await
        .expect("approval");

    let manifest = service
        .build_manifest(
            &EntityId::generate().into_string(),
            &scope(&seed),
            &record.package,
            started,
        )
        .await
        .expect("manifest");
    let release = service
        .release(
            &ReleaseRequest {
                package_id: package_id.clone(),
                package_version: record.package.package_version.clone(),
                scope: scope(&seed),
                git_revision: Some("synthetic-revision".to_owned()),
                reason: "synthetic PostgreSQL release".to_owned(),
                actor: publisher,
                occurred_at: "2026-11-28T12:10:00Z".to_owned(),
            },
            &manifest,
        )
        .await
        .expect("release");
    assert_eq!(release.content_hash, hash);

    let delivered = service
        .delivery(&scope(&seed))
        .await
        .expect("delivery query")
        .expect("active manifest");
    assert_eq!(delivered.packages[0].content_hash, hash);

    // Published payloads, assets and audit history are immutable.
    let payload_error = client
        .execute(
            "UPDATE content_package_versions
                SET canonical_payload = '{\"tampered\":true}'::jsonb
              WHERE package_id = $1::text::uuid AND package_version = $2",
            &[&package_id, &record.package.package_version],
        )
        .await
        .expect_err("published payloads must be immutable");
    assert_eq!(
        payload_error.code(),
        Some(&SqlState::RESTRICT_VIOLATION),
        "unexpected payload error: {payload_error}"
    );

    let asset_error = client
        .execute(
            "UPDATE content_assets SET content_hash = $2 WHERE asset_id = $1",
            &[&seed.asset, &"e".repeat(64)],
        )
        .await
        .expect_err("published assets must be immutable");
    assert_eq!(
        asset_error.code(),
        Some(&SqlState::RESTRICT_VIOLATION),
        "unexpected asset error: {asset_error}"
    );

    let audit_error = client
        .execute(
            "DELETE FROM content_lifecycle_events
              WHERE package_id = $1::text::uuid AND package_version = $2",
            &[&package_id, &record.package.package_version],
        )
        .await
        .expect_err("lifecycle events are append-only");
    assert_eq!(
        audit_error.code(),
        Some(&SqlState::RESTRICT_VIOLATION),
        "unexpected audit error: {audit_error}"
    );

    let release_delete_error = client
        .execute(
            "DELETE FROM content_releases WHERE id = $1::text::uuid",
            &[&release.release_id],
        )
        .await
        .expect_err("release history is append-only");
    assert_eq!(
        release_delete_error.code(),
        Some(&SqlState::RESTRICT_VIOLATION),
        "unexpected release delete error: {release_delete_error}"
    );

    // Only one active release may exist for a channel and scope.
    let duplicate_error = client
        .execute(
            "INSERT INTO content_releases (
                id, channel, scope_key, subject_id, locale, schema_version,
                package_id, package_version, content_hash, reason, actor_id, created_at
             ) VALUES (
                $1::text::uuid, $2, $3, $4::text::uuid, $5, $6,
                $7::text::uuid, $8, $9, 'duplicate active release', 'publisher-1', now()
             )",
            &[
                &id(),
                &release.scope.channel,
                &release.scope.scope_key(),
                &seed.subject,
                &release.scope.locale,
                &release.scope.schema_version,
                &package_id,
                &record.package.package_version,
                &hash,
            ],
        )
        .await
        .expect_err("duplicate active releases must be rejected");
    assert_eq!(
        duplicate_error.code(),
        Some(&SqlState::UNIQUE_VIOLATION),
        "unexpected duplicate release error: {duplicate_error}"
    );

    // Package approval does not publish a question. A validated package
    // without an exact question version cannot be approved or released.
    let mut pending = fixture_package(&seed, &package_id);
    pending.package_version = "2.0.0".to_owned();
    pending.questions[0].question_version_id = None;
    let (pending_record, pending_report) = service
        .ingest_and_validate(pending, &author, None, "2026-11-28T12:15:00Z")
        .await
        .expect("pending-question package is a valid draft");
    assert!(pending_report.has_code("question_version_pending"));
    let pending_hash = pending_record
        .package
        .content_hash
        .clone()
        .expect("pending hash");
    let approval_error = service
        .approve(
            &package_id,
            "2.0.0",
            &pending_hash,
            &reviewer,
            "2026-11-28T12:20:00Z",
        )
        .await
        .expect_err("a package with an unpublished question cannot be approved");
    assert!(
        matches!(
            approval_error,
            quira_api::content::ContentError::Incomplete(_)
        ),
        "unexpected approval error: {approval_error}"
    );

    // The database also refuses to release a validated but unpublished package.
    let draft_release_error = client
        .execute(
            "INSERT INTO content_releases (
                id, channel, scope_key, subject_id, locale, schema_version,
                package_id, package_version, content_hash, reason, actor_id, created_at
             ) VALUES (
                $1::text::uuid, 'stable', 'gate-approved-scope', NULL, 'en-NG',
                $2, $3::text::uuid, '2.0.0', $4, 'approved but unpublished',
                'publisher-1', now()
             )",
            &[
                &id(),
                &CONTENT_DELIVERY_SCHEMA_VERSION,
                &package_id,
                &pending_hash,
            ],
        )
        .await
        .expect_err("a release must point at a published package");
    assert_eq!(
        draft_release_error.code(),
        Some(&SqlState::CHECK_VIOLATION),
        "unexpected draft release error: {draft_release_error}"
    );

    // The old version remains readable after rollback/deprecation.
    let history = service
        .repository()
        .get_package(&package_id, &record.package.package_version)
        .await
        .expect("history query")
        .expect("published version remains readable");
    assert_eq!(
        history.status,
        quira_api::domain::content::PackageStatus::Published
    );

    // Keep the in-memory repository compiled alongside the live adapter so the
    // shared service contract cannot drift without a compile error.
    let memory = MemoryContentRepository::new();
    let _ = ContentService::new(memory);
}
