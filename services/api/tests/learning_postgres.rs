//! Live PostgreSQL contract test for the Learning Engine runtime.
//!
//! Runs only when `TEST_DATABASE_URL` points at a disposable database. The test
//! applies migrations, publishes a synthetic lesson through the Content Engine,
//! and exercises the same service and adapter used by the API.

use std::{path::PathBuf, sync::Arc};

use quira_api::{
    auth::FixedClock,
    content::{ContentService, DeliveryScope, ReleaseRequest},
    db,
    domain::{
        content::{ActorRole, CONTENT_DELIVERY_SCHEMA_VERSION, ContentActor, ContentPackage},
        ids::EntityId,
    },
    learning::{LearningService, StartLessonRequest},
    repository::{PostgresContentRepository, PostgresLearningRepository},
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
             VALUES ($1::text::uuid, $2, 'Synthetic learning source', 'cdg_export')",
            &[&seed.source, &format!("synthetic-{}", seed.source)],
        )
        .await
        .expect("source fixture");
    client
        .execute(
            "INSERT INTO subjects (id, code, title, source_id)
             VALUES ($1::text::uuid, $2, 'Synthetic Learning Mathematics', $3::text::uuid)",
            &[
                &seed.subject,
                &format!("LEARN-{}", &seed.subject[..8]),
                &seed.source,
            ],
        )
        .await
        .expect("subject fixture");
    client
        .execute(
            "INSERT INTO topics (id, subject_id, code, title)
             VALUES ($1::text::uuid, $2::text::uuid, $3, 'Synthetic Learning Algebra')",
            &[
                &seed.topic,
                &seed.subject,
                &format!("LEARN-TOPIC-{}", &seed.topic[..8]),
            ],
        )
        .await
        .expect("topic fixture");
    client
        .execute(
            "INSERT INTO learning_objectives (
                id, topic_id, code, statement, cognitive_demand,
                task_complexity, complexity_rationale
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3, 'Synthetic learning objective.',
                'understand', 2, 'Synthetic complexity rationale.'
             )",
            &[
                &seed.objective,
                &seed.topic,
                &format!("LEARN-OBJ-{}", &seed.objective[..8]),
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
                &format!("synthetic-learning-question-{}", seed.question),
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
                'Synthetic learning question?', 'single_choice', 'formative',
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
async fn postgres_learning_runtime_is_pinned_owned_and_evidence_based() {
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
                "skipping PostgreSQL learning-engine test: TEST_DATABASE_URL is not set; \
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
        .expect("migrations should apply");
    let client = pool.get().await.expect("test client");
    let seed = seed(&client).await;

    let content_repo = Arc::new(PostgresContentRepository::new(pool.clone()));
    let content = ContentService::new(PostgresContentRepository::new(pool.clone()));
    let author = ContentActor::human("learning-author", ActorRole::Author).expect("author");
    let reviewer = ContentActor::human("learning-reviewer", ActorRole::Reviewer).expect("reviewer");
    let publisher =
        ContentActor::human("learning-publisher", ActorRole::Publisher).expect("publisher");
    let package_id = id();
    let (record, report) = content
        .ingest_and_validate(
            fixture_package(&seed, &package_id),
            &author,
            Some("synthetic-learning"),
            "2026-12-02T10:00:00Z",
        )
        .await
        .expect("draft validates");
    assert!(report.valid, "{:#?}", report.issues);
    let hash = record.package.content_hash.clone().expect("sealed hash");
    content
        .approve(
            &package_id,
            &record.package.package_version,
            &hash,
            &reviewer,
            "2026-12-02T10:05:00Z",
        )
        .await
        .expect("approval");
    let manifest = content
        .build_manifest(
            &EntityId::generate().into_string(),
            &scope(&seed),
            &record.package,
            "2026-12-02T10:10:00Z",
        )
        .await
        .expect("manifest");
    content
        .release(
            &ReleaseRequest {
                package_id: package_id.clone(),
                package_version: record.package.package_version.clone(),
                scope: scope(&seed),
                git_revision: Some("synthetic-learning".to_owned()),
                reason: "synthetic learning release".to_owned(),
                actor: publisher,
                occurred_at: "2026-12-02T10:10:00Z".to_owned(),
            },
            &manifest,
        )
        .await
        .expect("release");

    let learner = EntityId::generate();
    client
        .execute(
            "INSERT INTO learner_profiles (id, display_name) VALUES ($1::text::uuid, 'Synthetic learner')",
            &[&learner.as_str()],
        )
        .await
        .expect("learner fixture");
    let other = EntityId::generate();
    client
        .execute(
            "INSERT INTO learner_profiles (id, display_name) VALUES ($1::text::uuid, 'Other synthetic learner')",
            &[&other.as_str()],
        )
        .await
        .expect("other learner fixture");

    let learning = LearningService::new(
        Arc::new(PostgresLearningRepository::new(pool.clone())),
        content_repo,
        Arc::new(FixedClock::new(1_800_000_000)),
    );
    let session = learning
        .start(
            &learner,
            StartLessonRequest {
                package_id: package_id.clone(),
                package_version: record.package.package_version.clone(),
                lesson_id: "lesson-fractions-halves".to_owned(),
                kind: None,
            },
        )
        .await
        .expect("start lesson");
    let session_id = EntityId::parse(session.session_id.clone()).expect("session id");
    assert!(matches!(
        learning.get(&other, &session_id).await,
        Err(quira_api::learning::LearningError::SessionNotFound)
    ));

    learning
        .baseline(&learner, &session_id, vec![], true)
        .await
        .expect("skip baseline");
    learning
        .complete_step(&learner, &session_id, "orient-1")
        .await
        .expect("orient");
    learning
        .complete_step(&learner, &session_id, "visual-1")
        .await
        .expect("visual");
    learning
        .complete_step(&learner, &session_id, "explain-1")
        .await
        .expect("explain");

    let submitted = learning
        .submit_response(
            &learner,
            &session_id,
            "check-1",
            Some("1/2".to_owned()),
            vec![],
            Some(4),
            "postgres-learning-check-1",
        )
        .await
        .expect("submitted response");
    assert_eq!(submitted.feedback.answer_class, "correct");
    assert_eq!(submitted.next_step_id.as_deref(), Some("practice-1"));

    let stored: (i64, String) = {
        let row = client
            .query_one(
                "SELECT count(*)::bigint, min(classification)
                   FROM evidence_records
                  WHERE learner_id = $1::text::uuid
                    AND learning_session_id = $2::text::uuid",
                &[&learner.as_str(), &session_id.as_str()],
            )
            .await
            .expect("evidence query");
        (row.get(0), row.get(1))
    };
    assert_eq!(stored.0, 1);
    assert_eq!(stored.1, "insufficient_evidence");

    let step_error = client
        .execute(
            "UPDATE lesson_step_states SET status = 'pending'
              WHERE lesson_session_id = $1::text::uuid AND step_id = 'check-1'",
            &[&session_id.as_str()],
        )
        .await
        .expect_err("completed steps cannot be reopened");
    assert_eq!(
        step_error.code(),
        Some(&SqlState::RESTRICT_VIOLATION),
        "unexpected step error: {step_error}"
    );

    let adaptation_error = client
        .execute(
            "DELETE FROM lesson_adaptation_decisions WHERE lesson_session_id = $1::text::uuid",
            &[&session_id.as_str()],
        )
        .await
        .expect_err("adaptation history is append-only");
    assert_eq!(
        adaptation_error.code(),
        Some(&SqlState::RESTRICT_VIOLATION),
        "unexpected adaptation error: {adaptation_error}"
    );

    learning
        .submit_response(
            &learner,
            &session_id,
            "practice-1",
            Some("1/2".to_owned()),
            vec![],
            None,
            "postgres-learning-practice-1",
        )
        .await
        .expect("practice response");
    learning
        .complete_step(&learner, &session_id, "reflect-1")
        .await
        .expect("reflect");
    let completed = learning
        .complete(&learner, &session_id)
        .await
        .expect("complete lesson");
    assert_eq!(completed.runtime_status, "completed");

    let progress = learning.progress(&learner).await.expect("progress");
    assert_eq!(progress.objectives.len(), 1);
    assert!(progress.objectives[0].distinct_sessions >= 1);
    assert!(progress.objectives[0].mastery_status.is_none());
}
