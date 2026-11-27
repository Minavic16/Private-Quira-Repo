//! Live PostgreSQL contract tests.
//!
//! These run only when `TEST_DATABASE_URL` points at a **disposable** database.
//! They apply migrations and insert fixtures, so they must never be pointed at
//! development, staging or production data. Append-only rules intentionally
//! prevent the test from cleaning up its own evidence rows.

use std::path::PathBuf;

use deadpool_postgres::Client;
use quira_api::{db, domain::ids::EntityId};
use tokio_postgres::error::SqlState;

struct Seed {
    source: String,
    learner: String,
    subject: String,
    topic: String,
    objective: String,
    question: String,
    version: String,
    session: String,
    response: String,
    evidence: String,
}

fn id() -> String {
    EntityId::generate().into_string()
}

async fn insert_evidence(
    client: &Client,
    seed: &Seed,
    classification: &str,
    direction: &str,
    basis: &str,
    validation_status: &str,
) -> Result<u64, tokio_postgres::Error> {
    client
        .execute(
            "INSERT INTO evidence_records (
                id, learner_id, objective_id, learning_session_id, response_id,
                dimension, classification, direction, basis, validation_status,
                rationale, origin, contract_version, recorded_at
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3::text::uuid, $4::text::uuid, $5::text::uuid,
                'procedural_competence', $6, $7, $8, $9,
                'Reviewed performance.', 'deterministic', 'quira.evidence.v1', now()
             )",
            &[
                &id(),
                &seed.learner,
                &seed.objective,
                &seed.session,
                &seed.response,
                &classification,
                &direction,
                &basis,
                &validation_status,
            ],
        )
        .await
}

async fn seed(client: &Client) -> Seed {
    let seed = Seed {
        source: id(),
        learner: id(),
        subject: id(),
        topic: id(),
        objective: id(),
        question: id(),
        version: id(),
        session: id(),
        response: id(),
        evidence: id(),
    };

    client
        .execute(
            "INSERT INTO learner_profiles (id) VALUES ($1::text::uuid)",
            &[&seed.learner],
        )
        .await
        .expect("learner fixture");

    client
        .execute(
            "INSERT INTO curriculum_sources (id, source_key, title, source_type)
             VALUES ($1::text::uuid, $2, 'Integration fixture source', 'cdg_export')",
            &[&seed.source, &format!("fixture-{}", seed.source)],
        )
        .await
        .expect("source fixture");

    client
        .execute(
            "INSERT INTO subjects (id, code, title, source_id)
             VALUES ($1::text::uuid, $2, 'Mathematics', $3::text::uuid)",
            &[
                &seed.subject,
                &format!("MATH-{}", &seed.subject[..8]),
                &seed.source,
            ],
        )
        .await
        .expect("subject fixture");

    client
        .execute(
            "INSERT INTO topics (id, subject_id, code, title)
             VALUES ($1::text::uuid, $2::text::uuid, 'ALG', 'Algebra')",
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
                $1::text::uuid, $2::text::uuid, $3, 'Solve a quadratic equation.',
                'apply', 3, 'Requires selecting a method and checking both roots.'
             )",
            &[
                &seed.objective,
                &seed.topic,
                &format!("OBJ-{}", &seed.objective[..8]),
            ],
        )
        .await
        .expect("objective fixture");

    client
        .execute(
            "INSERT INTO questions (id, objective_id, question_key)
             VALUES ($1::text::uuid, $2::text::uuid, $3)",
            &[
                &seed.question,
                &seed.objective,
                &format!("question-{}", seed.question),
            ],
        )
        .await
        .expect("question fixture");

    let content_hash = "a".repeat(64);
    let expected_evidence = serde_json::json!([
        {"kind": "exact", "value": "x = 2 or x = 3"}
    ]);
    client
        .execute(
            "INSERT INTO question_versions (
                id, question_id, objective_id, version_number, stem, question_type,
                assessment_purpose, expected_evidence, acceptable_answers,
                cognitive_demand, task_complexity, complexity_rationale, content_hash
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3::text::uuid, 1, 'Solve x^2 - 5x + 6 = 0.',
                'short_answer', 'formative', 'Evidence of procedural competence.',
                $4::jsonb, 'apply', 3, 'Two roots and a valid method.', $5
             )",
            &[
                &seed.version,
                &seed.question,
                &seed.objective,
                &expected_evidence,
                &content_hash,
            ],
        )
        .await
        .expect("question version fixture");

    client
        .execute(
            "INSERT INTO learning_sessions (
                id, learner_id, primary_objective_id, kind, status, started_at
             ) VALUES ($1::text::uuid, $2::text::uuid, $3::text::uuid, 'practice', 'active', now())",
            &[&seed.session, &seed.learner, &seed.objective],
        )
        .await
        .expect("session fixture");

    client
        .execute(
            "INSERT INTO responses (
                id, learner_id, learning_session_id, question_version_id,
                attempt_number, response_text, selected_options, status,
                client_mutation_id, submitted_at
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3::text::uuid, $4::text::uuid, 1, 'x = 2 or x = 3',
                '[]'::jsonb, 'submitted', $5, now()
             )",
            &[
                &seed.response,
                &seed.learner,
                &seed.session,
                &seed.version,
                &format!("fixture-mutation-{}", seed.response),
            ],
        )
        .await
        .expect("response fixture");

    client
        .execute(
            "INSERT INTO evidence_records (
                id, learner_id, objective_id, learning_session_id, response_id,
                dimension, classification, direction, basis, validation_status,
                rationale, origin, contract_version, recorded_at
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3::text::uuid, $4::text::uuid, $5::text::uuid,
                'procedural_competence', 'insufficient_evidence', 'contradicts',
                'single_observation', 'unvalidated',
                'One incorrect attempt is only an observation.',
                'deterministic', 'quira.evidence.v1', now()
             )",
            &[
                &seed.evidence,
                &seed.learner,
                &seed.objective,
                &seed.session,
                &seed.response,
            ],
        )
        .await
        .expect("evidence fixture");

    seed
}

#[tokio::test]
async fn postgres_enforces_history_and_educational_constraints() {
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
                "skipping PostgreSQL contract test: TEST_DATABASE_URL is not set; \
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

    // Append-only evidence: corrections must be new records, not updates.
    let update_error = client
        .execute(
            "UPDATE evidence_records SET rationale = 'rewritten' WHERE id = $1::text::uuid",
            &[&seed.evidence],
        )
        .await
        .expect_err("evidence updates must be rejected");
    assert_eq!(
        update_error.code(),
        Some(&SqlState::RESTRICT_VIOLATION),
        "unexpected update error: {update_error}"
    );

    let delete_error = client
        .execute(
            "DELETE FROM evidence_records WHERE id = $1::text::uuid",
            &[&seed.evidence],
        )
        .await
        .expect_err("evidence deletes must be rejected");
    assert_eq!(
        delete_error.code(),
        Some(&SqlState::RESTRICT_VIOLATION),
        "unexpected delete error: {delete_error}"
    );

    // A submitted response is immutable.
    let response_error = client
        .execute(
            "UPDATE responses SET response_text = 'changed' WHERE id = $1::text::uuid",
            &[&seed.response],
        )
        .await
        .expect_err("submitted responses must be immutable");
    assert_eq!(
        response_error.code(),
        Some(&SqlState::RESTRICT_VIOLATION),
        "unexpected response error: {response_error}"
    );

    // One observation cannot become an identified gap.
    let gap_error = insert_evidence(
        &client,
        &seed,
        "identified_gap",
        "contradicts",
        "single_observation",
        "deterministically_validated",
    )
    .await
    .expect_err("a single observation must not be a gap");
    assert_eq!(
        gap_error.code(),
        Some(&SqlState::CHECK_VIOLATION),
        "unexpected gap error: {gap_error}"
    );

    // A verified CDG mapping needs explicit confidence.
    let unverified_confidence_error = client
        .execute(
            "INSERT INTO curriculum_external_refs (
                id, source_id, external_entity_type, external_id,
                learning_objective_id, mapping_status, confidence
             ) VALUES (
                $1::text::uuid, $2::text::uuid, 'KnowledgeComponent', $3,
                $4::text::uuid, 'verified', NULL
             )",
            &[
                &id(),
                &seed.source,
                &format!("kc-verified-{}", seed.objective),
                &seed.objective,
            ],
        )
        .await
        .expect_err("verified mappings need confidence");
    assert_eq!(
        unverified_confidence_error.code(),
        Some(&SqlState::CHECK_VIOLATION),
        "unexpected mapping error: {unverified_confidence_error}"
    );

    // Exactly one local curriculum entity may be referenced.
    let ambiguous_error = client
        .execute(
            "INSERT INTO curriculum_external_refs (
                id, source_id, external_entity_type, external_id,
                topic_id, learning_objective_id, mapping_status, confidence
             ) VALUES (
                $1::text::uuid, $2::text::uuid, 'KnowledgeComponent', $3,
                $4::text::uuid, $5::text::uuid, 'inferred', 0.6
             )",
            &[
                &id(),
                &seed.source,
                &format!("kc-ambiguous-{}", seed.objective),
                &seed.topic,
                &seed.objective,
            ],
        )
        .await
        .expect_err("a mapping must name exactly one local entity");
    assert_eq!(
        ambiguous_error.code(),
        Some(&SqlState::CHECK_VIOLATION),
        "unexpected ambiguous mapping error: {ambiguous_error}"
    );

    // Conflicting validated evidence is surfaced, not resolved automatically.
    insert_evidence(
        &client,
        &seed,
        "demonstrated_competence",
        "supports",
        "multiple_observations",
        "deterministically_validated",
    )
    .await
    .expect("supporting evidence should insert");

    let standing: String = client
        .query_one(
            "SELECT standing::text
               FROM v_objective_evidence_summary
              WHERE learner_id = $1::text::uuid AND objective_id = $2::text::uuid",
            &[&seed.learner, &seed.objective],
        )
        .await
        .expect("summary view")
        .get(0);
    assert_eq!(standing, "conflicting_evidence");

    // Nullable CHECK expressions must not be bypassable through SQL NULL.
    let transfer_context_error = client
        .execute(
            "INSERT INTO assessment_sessions (
                id, learning_session_id, purpose, transfer_context
             ) VALUES ($1::text::uuid, $2::text::uuid, 'transfer', NULL)",
            &[&id(), &seed.session],
        )
        .await
        .expect_err("a transfer assessment needs a transfer context");
    assert_eq!(
        transfer_context_error.code(),
        Some(&SqlState::CHECK_VIOLATION),
        "unexpected transfer context error: {transfer_context_error}"
    );

    let void_reason_error = client
        .execute(
            "INSERT INTO responses (
                id, learner_id, learning_session_id, question_version_id,
                attempt_number, status, client_mutation_id, void_reason
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3::text::uuid, $4::text::uuid, 2, 'voided', $5, NULL
             )",
            &[
                &id(),
                &seed.learner,
                &seed.session,
                &seed.version,
                &format!("void-mutation-{}", seed.response),
            ],
        )
        .await
        .expect_err("a voided response needs a reason");
    assert_eq!(
        void_reason_error.code(),
        Some(&SqlState::CHECK_VIOLATION),
        "unexpected void reason error: {void_reason_error}"
    );

    let transfer_evidence_error = client
        .execute(
            "INSERT INTO evidence_records (
                id, learner_id, objective_id, learning_session_id, response_id,
                dimension, classification, direction, basis, validation_status,
                transfer_context, rationale, origin, contract_version, recorded_at
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3::text::uuid, $4::text::uuid, $5::text::uuid,
                'transfer', 'insufficient_evidence', 'inconclusive',
                'multiple_observations', 'unvalidated', NULL,
                'Transfer evidence without a context.', 'deterministic',
                'quira.evidence.v1', now()
             )",
            &[
                &id(),
                &seed.learner,
                &seed.objective,
                &seed.session,
                &seed.response,
            ],
        )
        .await
        .expect_err("transfer evidence needs a transfer context");
    assert_eq!(
        transfer_evidence_error.code(),
        Some(&SqlState::CHECK_VIOLATION),
        "unexpected transfer evidence error: {transfer_evidence_error}"
    );

    let outcome_notes_error = client
        .execute(
            "INSERT INTO interventions (
                id, learner_id, objective_id, intervention_type, status,
                rationale, origin, contract_version, planned_at, completed_at,
                outcome, outcome_notes
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3::text::uuid, 'explanation', 'completed',
                'Worked example.', 'deterministic', 'quira.intervention.v1',
                now(), now(), 'improved', NULL
             )",
            &[&id(), &seed.learner, &seed.objective],
        )
        .await
        .expect_err("a completed intervention needs outcome notes");
    assert_eq!(
        outcome_notes_error.code(),
        Some(&SqlState::CHECK_VIOLATION),
        "unexpected outcome notes error: {outcome_notes_error}"
    );

    let provider_error = client
        .execute(
            "INSERT INTO response_interpretations (
                id, response_id, interpretation_type, outcome, rationale,
                is_ai_generated, provider, model, contract_version
             ) VALUES (
                $1::text::uuid, $2::text::uuid, 'answer_correctness', 'incorrect',
                'The answer is incorrect.', true, 'provider', NULL,
                'quira.interpretation.v1'
             )",
            &[&id(), &seed.response],
        )
        .await
        .expect_err("AI interpretations need both provider and model");
    assert_eq!(
        provider_error.code(),
        Some(&SqlState::CHECK_VIOLATION),
        "unexpected provider identity error: {provider_error}"
    );

    // A confirmed diagnosis cannot rest on one supporting observation.
    let finding_id = id();
    client
        .execute(
            "INSERT INTO diagnostic_findings (
                id, learner_id, objective_id, finding_type, status, summary,
                rationale, validation_status, origin, contract_version
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3::text::uuid, 'execution_error', 'provisional',
                'A procedural slip.', 'The method needs checking.',
                'human_validated', 'deterministic', 'quira.diagnosis.v1'
             )",
            &[&finding_id, &seed.learner, &seed.objective],
        )
        .await
        .expect("provisional finding fixture");

    let finding_evidence_id = id();
    client
        .execute(
            "INSERT INTO evidence_records (
                id, learner_id, objective_id, learning_session_id, response_id,
                dimension, classification, direction, basis, validation_status,
                rationale, origin, contract_version, recorded_at
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3::text::uuid, $4::text::uuid, $5::text::uuid,
                'procedural_competence', 'insufficient_evidence', 'inconclusive',
                'multiple_observations', 'human_validated',
                'Reviewed attempt.', 'deterministic', 'quira.evidence.v1', now()
             )",
            &[
                &finding_evidence_id,
                &seed.learner,
                &seed.objective,
                &seed.session,
                &seed.response,
            ],
        )
        .await
        .expect("reviewed evidence fixture");

    client
        .execute(
            "INSERT INTO diagnostic_finding_evidence (
                finding_id, evidence_id, learner_id, objective_id, stance
             ) VALUES ($1::text::uuid, $2::text::uuid, $3::text::uuid, $4::text::uuid, 'supports')",
            &[
                &finding_id,
                &finding_evidence_id,
                &seed.learner,
                &seed.objective,
            ],
        )
        .await
        .expect("supporting evidence link");

    let diagnosis_error = client
        .execute(
            "UPDATE diagnostic_findings
                SET status = 'confirmed', confirmed_at = now()
              WHERE id = $1::text::uuid",
            &[&finding_id],
        )
        .await
        .expect_err("one observation cannot confirm a diagnosis");
    assert_eq!(
        diagnosis_error.code(),
        Some(&SqlState::CHECK_VIOLATION),
        "unexpected diagnosis confirmation error: {diagnosis_error}"
    );

    // Mastery evidence must belong to the evaluation's learner and objective.
    let mastery_id = id();
    client
        .execute(
            "INSERT INTO mastery_evaluations (
                id, learner_id, objective_id, status, rationale,
                policy_version, evaluated_at
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3::text::uuid, 'insufficient_evidence',
                'No criterion is met yet.', 'test.v1', now()
             )",
            &[&mastery_id, &seed.learner, &seed.objective],
        )
        .await
        .expect("mastery evaluation fixture");

    client
        .execute(
            "INSERT INTO mastery_dimension_evaluations (
                id, mastery_evaluation_id, objective_id, dimension, status,
                evidence_count, distinct_session_count, rationale
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3::text::uuid, 'procedural_competence',
                'insufficient_evidence', 1, 1, 'One reviewed observation.'
             )",
            &[&id(), &mastery_id, &seed.objective],
        )
        .await
        .expect("mastery dimension fixture");

    let other_learner = id();
    client
        .execute(
            "INSERT INTO learner_profiles (id) VALUES ($1::text::uuid)",
            &[&other_learner],
        )
        .await
        .expect("second learner fixture");

    let cross_learner_error = client
        .execute(
            "INSERT INTO mastery_evidence (
                mastery_evaluation_id, evidence_id, learner_id, objective_id,
                dimension
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3::text::uuid, $4::text::uuid, 'procedural_competence'
             )",
            &[&mastery_id, &seed.evidence, &other_learner, &seed.objective],
        )
        .await
        .expect_err("mastery evidence must belong to the evaluated learner");
    assert_eq!(
        cross_learner_error.code(),
        Some(&SqlState::FOREIGN_KEY_VIOLATION),
        "unexpected cross-learner mastery error: {cross_learner_error}"
    );
}
