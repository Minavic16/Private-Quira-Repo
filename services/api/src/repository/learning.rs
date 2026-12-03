//! PostgreSQL adapter for the Learning Engine runtime.
//!
//! Session state, response interpretations, evidence and deterministic feedback
//! are written transactionally. The adapter never mutates historical evidence.

use async_trait::async_trait;
use deadpool_postgres::{Pool, Transaction};
use serde_json::json;
use tokio_postgres::Row;

use crate::{
    domain::{content::StepType, ids::EntityId, learning::LearningSessionKind},
    learning::{
        AdaptationRecord, BaselineRecord, BaselineResult, BaselineStatus, LearningError,
        LearningRepository, LessonSessionRecord, NewLessonSession, NewSubmission,
        ObjectiveProgress, ProgressRecord, RuntimeStatus, StepStateRecord, StepStateStatus,
        StoredSubmission,
    },
};

#[derive(Clone)]
pub struct PostgresLearningRepository {
    pool: Pool,
}

impl PostgresLearningRepository {
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }

    async fn client(&self) -> Result<deadpool_postgres::Client, LearningError> {
        self.pool
            .get()
            .await
            .map_err(|error| LearningError::Unavailable(error.to_string()))
    }
}

fn storage(error: impl std::fmt::Display) -> LearningError {
    LearningError::Storage(error.to_string())
}

fn parse_id(value: String, field: &str) -> Result<EntityId, LearningError> {
    EntityId::parse(value)
        .map_err(|error| LearningError::Storage(format!("stored {field} is invalid: {error}")))
}

fn parse_step_type(value: &str) -> Result<StepType, LearningError> {
    Ok(match value {
        "orient" => StepType::Orient,
        "activate" => StepType::Activate,
        "explain" => StepType::Explain,
        "visual" => StepType::Visual,
        "worked_example" => StepType::WorkedExample,
        "guided_practice" => StepType::GuidedPractice,
        "check" => StepType::Check,
        "independent_practice" => StepType::IndependentPractice,
        "reflect" => StepType::Reflect,
        "retrieval" => StepType::Retrieval,
        other => {
            return Err(LearningError::Storage(format!(
                "unknown stored step type: {other}"
            )));
        }
    })
}

fn parse_kind(value: &str) -> Result<LearningSessionKind, LearningError> {
    Ok(match value {
        "study" => LearningSessionKind::Study,
        "practice" => LearningSessionKind::Practice,
        "assessment" => LearningSessionKind::Assessment,
        "retention" => LearningSessionKind::Retention,
        "transfer" => LearningSessionKind::Transfer,
        other => {
            return Err(LearningError::Storage(format!(
                "unknown stored learning session kind: {other}"
            )));
        }
    })
}

const SESSION_SELECT: &str = "
    SELECT ls.learning_session_id::text AS learning_session_id,
           s.learner_id::text AS learner_id,
           ls.package_id::text AS package_id,
           ls.package_version,
           ls.package_content_hash,
           ls.lesson_id,
           ls.lesson_version,
           s.kind,
           ls.policy_version,
           ls.runtime_status,
           ls.current_step_id,
           ls.baseline_status,
           to_char(ls.started_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS started_at,
           to_char(ls.paused_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS paused_at,
           to_char(ls.completed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS completed_at,
           to_char(ls.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
      FROM lesson_sessions ls
      JOIN learning_sessions s ON s.id = ls.learning_session_id";

fn session_from_row(row: &Row) -> Result<LessonSessionRecord, LearningError> {
    let runtime: String = row.get("runtime_status");
    let baseline: String = row.get("baseline_status");
    let kind: String = row.get("kind");
    Ok(LessonSessionRecord {
        learning_session_id: parse_id(row.get("learning_session_id"), "learning_session_id")?,
        learner_id: parse_id(row.get("learner_id"), "learner_id")?,
        package_id: row.get("package_id"),
        package_version: row.get("package_version"),
        package_content_hash: row.get("package_content_hash"),
        lesson_id: row.get("lesson_id"),
        lesson_version: row.get("lesson_version"),
        kind: parse_kind(&kind)?,
        policy_version: row.get("policy_version"),
        runtime_status: RuntimeStatus::parse(&runtime).ok_or_else(|| {
            LearningError::Storage(format!("unknown stored runtime status: {runtime}"))
        })?,
        current_step_id: row.get("current_step_id"),
        baseline_status: BaselineStatus::parse(&baseline).ok_or_else(|| {
            LearningError::Storage(format!("unknown stored baseline status: {baseline}"))
        })?,
        started_at: row.get("started_at"),
        paused_at: row.get("paused_at"),
        completed_at: row.get("completed_at"),
        created_at: row.get("created_at"),
    })
}

fn step_from_row(row: &Row) -> Result<StepStateRecord, LearningError> {
    let step_type: String = row.get("step_type");
    let status: String = row.get("status");
    let attempt_count: i32 = row.get("attempt_count");
    let hint_level: i16 = row.get("hint_level");
    Ok(StepStateRecord {
        lesson_session_id: parse_id(row.get("lesson_session_id"), "lesson_session_id")?,
        step_id: row.get("step_id"),
        step_index: row.get("step_index"),
        step_type: parse_step_type(&step_type)?,
        required: row.get("required"),
        status: StepStateStatus::parse(&status).ok_or_else(|| {
            LearningError::Storage(format!("unknown stored step status: {status}"))
        })?,
        attempt_count: attempt_count.max(0) as u32,
        hint_level: hint_level.max(0) as u16,
        last_feedback_id: row
            .get::<_, Option<String>>("last_feedback_id")
            .map(|value| parse_id(value, "last_feedback_id"))
            .transpose()?,
        started_at: row.get("started_at"),
        completed_at: row.get("completed_at"),
    })
}

const STEP_SELECT: &str = "
    SELECT lesson_session_id::text AS lesson_session_id,
           step_id,
           step_index,
           step_type,
           required,
           status,
           attempt_count,
           hint_level,
           last_feedback_id::text AS last_feedback_id,
           to_char(started_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS started_at,
           to_char(completed_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS completed_at
      FROM lesson_step_states";

#[async_trait]
impl LearningRepository for PostgresLearningRepository {
    async fn create_session(
        &self,
        session: &NewLessonSession,
    ) -> Result<LessonSessionRecord, LearningError> {
        let mut client = self.client().await?;
        let transaction = client.transaction().await.map_err(storage)?;
        let record = &session.record;
        transaction
            .execute(
                "INSERT INTO learning_sessions (
                    id, learner_id, primary_objective_id, kind, status,
                    started_at, created_at, updated_at
                 ) VALUES ($1::text::uuid, $2::text::uuid, NULL, $3, 'active',
                           $4::text::timestamptz, $4::text::timestamptz, now())",
                &[
                    &record.learning_session_id.as_str(),
                    &record.learner_id.as_str(),
                    &record.kind.as_str(),
                    &record.started_at,
                ],
            )
            .await
            .map_err(storage)?;
        transaction
            .execute(
                "INSERT INTO lesson_sessions (
                    learning_session_id, package_id, package_version,
                    package_content_hash, lesson_id, lesson_version, policy_version,
                    runtime_status, current_step_id, baseline_status,
                    started_at, paused_at, completed_at, created_at
                 ) VALUES (
                    $1::text::uuid, $2::text::uuid, $3, $4, $5, $6, $7,
                    $8, $9, $10, $11::text::timestamptz, NULL, NULL,
                    $11::text::timestamptz
                 )",
                &[
                    &record.learning_session_id.as_str(),
                    &record.package_id,
                    &record.package_version,
                    &record.package_content_hash,
                    &record.lesson_id,
                    &record.lesson_version,
                    &record.policy_version,
                    &record.runtime_status.as_str(),
                    &record.current_step_id,
                    &record.baseline_status.as_str(),
                    &record.started_at,
                ],
            )
            .await
            .map_err(storage)?;
        for step in &session.steps {
            insert_step(&transaction, step).await?;
        }
        transaction.commit().await.map_err(storage)?;
        Ok(record.clone())
    }

    async fn get_session(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
    ) -> Result<Option<LessonSessionRecord>, LearningError> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                &format!(
                    "{SESSION_SELECT} WHERE ls.learning_session_id = $1::text::uuid AND s.learner_id = $2::text::uuid"
                ),
                &[&session_id.as_str(), &learner_id.as_str()],
            )
            .await
            .map_err(storage)?;
        row.as_ref().map(session_from_row).transpose()
    }

    async fn update_session(
        &self,
        session: &LessonSessionRecord,
        expected: RuntimeStatus,
    ) -> Result<bool, LearningError> {
        let client = self.client().await?;
        let changed = client
            .execute(
                "UPDATE lesson_sessions
                    SET runtime_status = $2,
                        current_step_id = $3,
                        baseline_status = $4,
                        paused_at = $5::text::timestamptz,
                        completed_at = $6::text::timestamptz,
                        updated_at = now()
                  WHERE learning_session_id = $1::text::uuid
                    AND runtime_status = $7",
                &[
                    &session.learning_session_id.as_str(),
                    &session.runtime_status.as_str(),
                    &session.current_step_id,
                    &session.baseline_status.as_str(),
                    &session.paused_at,
                    &session.completed_at,
                    &expected.as_str(),
                ],
            )
            .await
            .map_err(storage)?;
        Ok(changed == 1)
    }

    async fn transition_outer_session(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
        expected: &str,
        next: &str,
        ended_at: Option<&str>,
    ) -> Result<bool, LearningError> {
        let client = self.client().await?;
        let changed = client
            .execute(
                "UPDATE learning_sessions
                    SET status = $4,
                        started_at = COALESCE(started_at, $5::text::timestamptz),
                        ended_at = CASE
                            WHEN $4 IN ('completed', 'abandoned')
                                THEN COALESCE($5::text::timestamptz, ended_at, now())
                            ELSE ended_at
                        END,
                        updated_at = now()
                  WHERE id = $1::text::uuid
                    AND learner_id = $2::text::uuid
                    AND status = $3",
                &[
                    &session_id.as_str(),
                    &learner_id.as_str(),
                    &expected,
                    &next,
                    &ended_at,
                ],
            )
            .await
            .map_err(storage)?;
        Ok(changed == 1)
    }

    async fn list_steps(
        &self,
        session_id: &EntityId,
    ) -> Result<Vec<StepStateRecord>, LearningError> {
        let client = self.client().await?;
        let rows = client
            .query(
                &format!(
                    "{STEP_SELECT} WHERE lesson_session_id = $1::text::uuid ORDER BY step_index"
                ),
                &[&session_id.as_str()],
            )
            .await
            .map_err(storage)?;
        rows.iter().map(step_from_row).collect()
    }

    async fn update_step(
        &self,
        step: &StepStateRecord,
        expected: StepStateStatus,
    ) -> Result<bool, LearningError> {
        let client = self.client().await?;
        let changed = client
            .execute(
                "UPDATE lesson_step_states
                    SET status = $3,
                        attempt_count = $4,
                        hint_level = $5,
                        last_feedback_id = $6::text::uuid,
                        started_at = COALESCE(started_at, $7::text::timestamptz),
                        completed_at = $8::text::timestamptz,
                        updated_at = now()
                  WHERE lesson_session_id = $1::text::uuid
                    AND step_id = $2
                    AND status = $9",
                &[
                    &step.lesson_session_id.as_str(),
                    &step.step_id,
                    &step.status.as_str(),
                    &(step.attempt_count as i32),
                    &(step.hint_level as i16),
                    &step.last_feedback_id.as_ref().map(EntityId::as_str),
                    &step.started_at,
                    &step.completed_at,
                    &expected.as_str(),
                ],
            )
            .await
            .map_err(storage)?;
        Ok(changed == 1)
    }

    async fn insert_baseline(&self, baseline: &BaselineRecord) -> Result<(), LearningError> {
        let client = self.client().await?;
        let objective_ids = baseline
            .objective_ids
            .iter()
            .map(EntityId::as_str)
            .collect::<Vec<_>>()
            .join(",");
        let question_version_ids = baseline
            .question_version_ids
            .iter()
            .map(EntityId::as_str)
            .collect::<Vec<_>>()
            .join(",");
        client
            .execute(
                "INSERT INTO lesson_baseline_records (
                    id, lesson_session_id, objective_ids, question_version_ids,
                    result, rationale, created_at
                 ) VALUES (
                    $1::text::uuid, $2::text::uuid,
                    CASE WHEN $3 = '' THEN '{}'::uuid[] ELSE string_to_array($3, ',')::uuid[] END,
                    CASE WHEN $4 = '' THEN '{}'::uuid[] ELSE string_to_array($4, ',')::uuid[] END,
                    $5, $6, $7::text::timestamptz
                 )",
                &[
                    &baseline.id.as_str(),
                    &baseline.lesson_session_id.as_str(),
                    &objective_ids,
                    &question_version_ids,
                    &baseline.result.as_str(),
                    &baseline.rationale,
                    &baseline.created_at,
                ],
            )
            .await
            .map_err(storage)?;
        Ok(())
    }

    async fn get_baseline(
        &self,
        session_id: &EntityId,
    ) -> Result<Option<BaselineRecord>, LearningError> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id::text AS id,
                        lesson_session_id::text AS lesson_session_id,
                        array_to_string(objective_ids, ',') AS objective_ids,
                        array_to_string(question_version_ids, ',') AS question_version_ids,
                        result,
                        rationale,
                        to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
                   FROM lesson_baseline_records
                  WHERE lesson_session_id = $1::text::uuid",
                &[&session_id.as_str()],
            )
            .await
            .map_err(storage)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let result: String = row.get("result");
        Ok(Some(BaselineRecord {
            id: parse_id(row.get("id"), "baseline.id")?,
            lesson_session_id: parse_id(
                row.get("lesson_session_id"),
                "baseline.lesson_session_id",
            )?,
            objective_ids: parse_id_list(row.get("objective_ids"), "baseline.objective_ids")?,
            question_version_ids: parse_id_list(
                row.get("question_version_ids"),
                "baseline.question_version_ids",
            )?,
            result: BaselineResult::parse(&result).ok_or_else(|| {
                LearningError::Storage(format!("unknown stored baseline result: {result}"))
            })?,
            rationale: row.get("rationale"),
            created_at: row.get("created_at"),
        }))
    }

    async fn insert_adaptation(&self, decision: &AdaptationRecord) -> Result<(), LearningError> {
        let client = self.client().await?;
        let evidence_ids = decision
            .evidence_ids
            .iter()
            .map(EntityId::as_str)
            .collect::<Vec<_>>()
            .join(",");
        client
            .execute(
                "INSERT INTO lesson_adaptation_decisions (
                    id, lesson_session_id, from_step_id, to_step_id, reason_code,
                    evidence_ids, policy_version, created_at
                 ) VALUES (
                    $1::text::uuid, $2::text::uuid, $3, $4, $5,
                    CASE WHEN $6 = '' THEN '{}'::uuid[] ELSE string_to_array($6, ',')::uuid[] END,
                    $7, $8::text::timestamptz
                 )",
                &[
                    &decision.id.as_str(),
                    &decision.lesson_session_id.as_str(),
                    &decision.from_step_id,
                    &decision.to_step_id,
                    &decision.reason_code,
                    &evidence_ids,
                    &decision.policy_version,
                    &decision.created_at,
                ],
            )
            .await
            .map_err(storage)?;
        Ok(())
    }

    async fn latest_adaptation(
        &self,
        session_id: &EntityId,
    ) -> Result<Option<AdaptationRecord>, LearningError> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT id::text AS id,
                        lesson_session_id::text AS lesson_session_id,
                        from_step_id,
                        to_step_id,
                        reason_code,
                        array_to_string(evidence_ids, ',') AS evidence_ids,
                        policy_version,
                        to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at
                   FROM lesson_adaptation_decisions
                  WHERE lesson_session_id = $1::text::uuid
                  ORDER BY created_at DESC, id DESC
                  LIMIT 1",
                &[&session_id.as_str()],
            )
            .await
            .map_err(storage)?;
        let Some(row) = row else {
            return Ok(None);
        };
        Ok(Some(AdaptationRecord {
            id: parse_id(row.get("id"), "adaptation.id")?,
            lesson_session_id: parse_id(
                row.get("lesson_session_id"),
                "adaptation.lesson_session_id",
            )?,
            from_step_id: row.get("from_step_id"),
            to_step_id: row.get("to_step_id"),
            reason_code: row.get("reason_code"),
            evidence_ids: parse_id_list(row.get("evidence_ids"), "adaptation.evidence_ids")?,
            policy_version: row.get("policy_version"),
            created_at: row.get("created_at"),
        }))
    }

    async fn find_submission(
        &self,
        learner_id: &EntityId,
        client_mutation_id: &str,
    ) -> Result<Option<StoredSubmission>, LearningError> {
        let client = self.client().await?;
        let row = client
            .query_opt(
                "SELECT f.response_id::text AS response_id,
                        f.id::text AS feedback_id,
                        e.id::text AS evidence_id,
                        f.step_id,
                        f.answer_class,
                        f.message AS feedback_message,
                        to_char(r.submitted_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS submitted_at
                   FROM responses r
                   JOIN lesson_feedback_records f ON f.response_id = r.id
                   LEFT JOIN LATERAL (
                       SELECT id FROM evidence_records
                        WHERE response_id = r.id
                        ORDER BY created_at
                        LIMIT 1
                   ) e ON true
                  WHERE r.learner_id = $1::text::uuid
                    AND r.client_mutation_id = $2
                  LIMIT 1",
                &[&learner_id.as_str(), &client_mutation_id],
            )
            .await
            .map_err(storage)?;
        let Some(row) = row else {
            return Ok(None);
        };
        Ok(Some(StoredSubmission {
            response_id: parse_id(row.get("response_id"), "submission.response_id")?,
            feedback_id: parse_id(row.get("feedback_id"), "submission.feedback_id")?,
            evidence_id: parse_id(row.get("evidence_id"), "submission.evidence_id")?,
            step_id: row.get("step_id"),
            answer_class: row.get("answer_class"),
            feedback_message: row.get("feedback_message"),
            submitted_at: row.get("submitted_at"),
        }))
    }

    async fn next_attempt_number(
        &self,
        session_id: &EntityId,
        question_version_id: &EntityId,
    ) -> Result<u32, LearningError> {
        let client = self.client().await?;
        let row = client
            .query_one(
                "SELECT count(*)::bigint AS attempts
                   FROM responses
                  WHERE learning_session_id = $1::text::uuid
                    AND question_version_id = $2::text::uuid",
                &[&session_id.as_str(), &question_version_id.as_str()],
            )
            .await
            .map_err(storage)?;
        let attempts: i64 = row.get("attempts");
        Ok(attempts.max(0) as u32 + 1)
    }

    async fn insert_submission(
        &self,
        submission: &NewSubmission,
    ) -> Result<StoredSubmission, LearningError> {
        let mut client = self.client().await?;
        let transaction = client.transaction().await.map_err(storage)?;
        let selected = json!(submission.selected_options);
        let confidence = submission.confidence.map(|value| value as i16);
        transaction
            .execute(
                "INSERT INTO responses (
                    id, learner_id, learning_session_id, assessment_session_id,
                    question_version_id, attempt_number, response_text, selected_options,
                    self_reported_confidence, status, client_mutation_id, submitted_at,
                    created_at, updated_at
                 ) VALUES (
                    $1::text::uuid, $2::text::uuid, $3::text::uuid, NULL,
                    $4::text::uuid, $5, $6, $7::jsonb,
                    $8, 'submitted', $9, $10::text::timestamptz,
                    $10::text::timestamptz, $10::text::timestamptz
                 )",
                &[
                    &submission.response_id.as_str(),
                    &submission.session.learner_id.as_str(),
                    &submission.session.learning_session_id.as_str(),
                    &submission.question_version_id.as_str(),
                    &(submission.attempt_number as i32),
                    &submission.response_text,
                    &selected,
                    &confidence,
                    &submission.client_mutation_id,
                    &submission.submitted_at,
                ],
            )
            .await
            .map_err(storage)?;
        transaction
            .execute(
                "INSERT INTO response_interpretations (
                    id, response_id, interpretation_type, outcome, confidence,
                    rationale, is_ai_generated, contract_version, validation_status,
                    created_at
                 ) VALUES (
                    $1::text::uuid, $2::text::uuid, 'answer_correctness', $3, 0.500,
                    $4, false, $5, 'deterministically_validated', $6::text::timestamptz
                 )",
                &[
                    &submission.interpretation_id.as_str(),
                    &submission.response_id.as_str(),
                    &submission.answer_class,
                    &submission.rationale,
                    &crate::learning::LEARNING_CONTRACT_VERSION,
                    &submission.submitted_at,
                ],
            )
            .await
            .map_err(storage)?;
        transaction
            .execute(
                "INSERT INTO evidence_records (
                    id, learner_id, objective_id, learning_session_id, response_id,
                    interpretation_id, dimension, classification, direction, basis,
                    validation_status, confidence, conditions, rationale, origin,
                    contract_version, activity_id, recorded_at, created_at
                 ) VALUES (
                    $1::text::uuid, $2::text::uuid, $3::text::uuid, $4::text::uuid,
                    $5::text::uuid, $6::text::uuid, $7, $8, $9, 'single_observation',
                    'deterministically_validated', NULL, '{}'::jsonb, $10, 'deterministic',
                    $11, $12, $13::text::timestamptz, $13::text::timestamptz
                 )",
                &[
                    &submission.evidence_id.as_str(),
                    &submission.session.learner_id.as_str(),
                    &submission.objective_id.as_str(),
                    &submission.session.learning_session_id.as_str(),
                    &submission.response_id.as_str(),
                    &submission.interpretation_id.as_str(),
                    &submission.dimension,
                    &submission.classification,
                    &submission.direction,
                    &submission.rationale,
                    &crate::learning::LEARNING_CONTRACT_VERSION,
                    &submission.step_id,
                    &submission.submitted_at,
                ],
            )
            .await
            .map_err(storage)?;
        transaction
            .execute(
                "INSERT INTO lesson_feedback_records (
                    id, lesson_session_id, response_id, step_id, answer_class, message,
                    source, created_at
                 ) VALUES (
                    $1::text::uuid, $2::text::uuid, $3::text::uuid, $4, $5, $6,
                    'deterministic', $7::text::timestamptz
                 )",
                &[
                    &submission.feedback_id.as_str(),
                    &submission.session.learning_session_id.as_str(),
                    &submission.response_id.as_str(),
                    &submission.step_id,
                    &submission.answer_class,
                    &submission.feedback_message,
                    &submission.submitted_at,
                ],
            )
            .await
            .map_err(storage)?;
        transaction
            .execute(
                "UPDATE lesson_step_states
                    SET status = $3,
                        attempt_count = $4,
                        hint_level = $5,
                        last_feedback_id = $6::text::uuid,
                        completed_at = $7::text::timestamptz,
                        updated_at = now()
                  WHERE lesson_session_id = $1::text::uuid
                    AND step_id = $2",
                &[
                    &submission.session.learning_session_id.as_str(),
                    &submission.step_id,
                    &submission.updated_step.status.as_str(),
                    &(submission.updated_step.attempt_count as i32),
                    &(submission.updated_step.hint_level as i16),
                    &submission.feedback_id.as_str(),
                    &submission.updated_step.completed_at,
                ],
            )
            .await
            .map_err(storage)?;
        transaction
            .execute(
                "UPDATE lesson_sessions
                    SET current_step_id = $2, updated_at = now()
                  WHERE learning_session_id = $1::text::uuid",
                &[
                    &submission.session.learning_session_id.as_str(),
                    &submission.next_step_id,
                ],
            )
            .await
            .map_err(storage)?;
        transaction.commit().await.map_err(storage)?;
        Ok(StoredSubmission {
            response_id: submission.response_id.clone(),
            feedback_id: submission.feedback_id.clone(),
            evidence_id: submission.evidence_id.clone(),
            step_id: submission.step_id.clone(),
            answer_class: submission.answer_class.clone(),
            feedback_message: submission.feedback_message.clone(),
            submitted_at: submission.submitted_at.clone(),
        })
    }

    async fn progress(&self, learner_id: &EntityId) -> Result<ProgressRecord, LearningError> {
        let client = self.client().await?;
        let rows = client
            .query(
                "SELECT objective_id::text AS objective_id,
                        count(*) FILTER (WHERE direction = 'supports')::bigint AS supporting,
                        count(*) FILTER (WHERE direction = 'contradicts')::bigint AS contradicting,
                        count(*) FILTER (WHERE direction NOT IN ('supports', 'contradicts'))::bigint AS inconclusive,
                        count(DISTINCT learning_session_id)::bigint AS distinct_sessions
                   FROM evidence_records
                  WHERE learner_id = $1::text::uuid
                  GROUP BY objective_id
                  ORDER BY objective_id",
                &[&learner_id.as_str()],
            )
            .await
            .map_err(storage)?;
        let mastery_rows = client
            .query(
                "SELECT DISTINCT ON (objective_id)
                        objective_id::text AS objective_id,
                        status
                   FROM mastery_evaluations
                  WHERE learner_id = $1::text::uuid
                  ORDER BY objective_id, evaluated_at DESC",
                &[&learner_id.as_str()],
            )
            .await
            .map_err(storage)?;
        let mastery: std::collections::HashMap<String, String> = mastery_rows
            .into_iter()
            .map(|row| (row.get("objective_id"), row.get("status")))
            .collect();
        let objectives = rows
            .into_iter()
            .map(|row| {
                let objective = row.get::<_, String>("objective_id");
                Ok(ObjectiveProgress {
                    mastery_status: mastery.get(&objective).cloned(),
                    objective_id: parse_id(objective, "progress.objective_id")?,
                    supporting_evidence: row.get::<_, i64>("supporting") as u64,
                    contradicting_evidence: row.get::<_, i64>("contradicting") as u64,
                    inconclusive_evidence: row.get::<_, i64>("inconclusive") as u64,
                    distinct_sessions: row.get::<_, i64>("distinct_sessions") as u64,
                })
            })
            .collect::<Result<Vec<_>, LearningError>>()?;
        Ok(ProgressRecord {
            objectives,
            note: "Evidence is shown by direction and objective. A single response is not mastery; insufficient evidence remains an explicit result."
                .to_owned(),
        })
    }
}

async fn insert_step(
    transaction: &Transaction<'_>,
    step: &StepStateRecord,
) -> Result<(), LearningError> {
    transaction
        .execute(
            "INSERT INTO lesson_step_states (
                lesson_session_id, step_id, step_index, step_type, required, status,
                attempt_count, hint_level, last_feedback_id, started_at, completed_at
             ) VALUES (
                $1::text::uuid, $2, $3, $4, $5, $6, $7, $8, $9::text::uuid,
                $10::text::timestamptz, $11::text::timestamptz
             )",
            &[
                &step.lesson_session_id.as_str(),
                &step.step_id,
                &step.step_index,
                &step.step_type.as_str(),
                &step.required,
                &step.status.as_str(),
                &(step.attempt_count as i32),
                &(step.hint_level as i16),
                &step.last_feedback_id.as_ref().map(EntityId::as_str),
                &step.started_at,
                &step.completed_at,
            ],
        )
        .await
        .map_err(storage)?;
    Ok(())
}

fn parse_id_list(value: String, field: &str) -> Result<Vec<EntityId>, LearningError> {
    if value.trim().is_empty() {
        return Ok(Vec::new());
    }
    value
        .split(',')
        .map(|part| {
            EntityId::parse(part.to_owned()).map_err(|error| {
                LearningError::Storage(format!("stored {field} is invalid: {error}"))
            })
        })
        .collect()
}
