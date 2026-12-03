//! Learning Engine runtime.
//!
//! The engine consumes an immutable, pinned published content package and
//! records learner-owned lesson state. It never exposes answer keys through the
//! learner API, never treats a single response as mastery, and never generates
//! curriculum at runtime.

use std::{collections::HashSet, sync::Arc};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    auth::{Clock, format_epoch},
    content::{ContentError, ContentRepository},
    domain::{
        DomainError,
        assessment::QuestionType,
        content::{
            ContentPackage, Lesson, LessonStep, PackageStatus, QuestionDefinition, StepType,
        },
        ids::EntityId,
        learning::LearningSessionKind,
    },
};

pub mod memory;

pub const LEARNING_POLICY_VERSION: &str = "learning-runtime-v1";
pub const LEARNING_CONTRACT_VERSION: &str = "learning-runtime-v1";
pub const MAX_BASELINE_QUESTIONS: usize = 3;
pub const MAX_STEP_ATTEMPTS: u32 = 3;

#[derive(Debug, Error)]
pub enum LearningError {
    #[error("learning store is unavailable: {0}")]
    Unavailable(String),
    #[error("learning store operation failed: {0}")]
    Storage(String),
    #[error("content operation failed: {0}")]
    Content(#[from] ContentError),
    #[error("lesson session not found")]
    SessionNotFound,
    #[error("content is unavailable: {0}")]
    ContentUnavailable(String),
    #[error("learning request is invalid: {field}: {reason}")]
    Invalid { field: &'static str, reason: String },
    #[error("learning conflict: {0}")]
    Conflict(String),
    #[error("learning session is not active")]
    NotActive,
    #[error("lesson step not found: {0}")]
    StepNotFound(String),
    #[error("lesson step is not ready: {0}")]
    StepNotReady(String),
    #[error("question answer keys are not available to the learner API")]
    AnswerKeyUnavailable,
    #[error("learning operation is not permitted")]
    Forbidden,
}

impl LearningError {
    fn invalid(field: &'static str, reason: impl Into<String>) -> Self {
        Self::Invalid {
            field,
            reason: reason.into(),
        }
    }
}

impl From<DomainError> for LearningError {
    fn from(error: DomainError) -> Self {
        Self::Invalid {
            field: "learning",
            reason: error.to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuntimeStatus {
    NotStarted,
    InProgress,
    Paused,
    Completed,
    Abandoned,
}

impl RuntimeStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotStarted => "not_started",
            Self::InProgress => "in_progress",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Abandoned => "abandoned",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "not_started" => Some(Self::NotStarted),
            "in_progress" => Some(Self::InProgress),
            "paused" => Some(Self::Paused),
            "completed" => Some(Self::Completed),
            "abandoned" => Some(Self::Abandoned),
            _ => None,
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Abandoned)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BaselineStatus {
    NotStarted,
    InProgress,
    Completed,
    Skipped,
    Unknown,
}

impl BaselineStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotStarted => "not_started",
            Self::InProgress => "in_progress",
            Self::Completed => "completed",
            Self::Skipped => "skipped",
            Self::Unknown => "unknown",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "not_started" => Some(Self::NotStarted),
            "in_progress" => Some(Self::InProgress),
            "completed" => Some(Self::Completed),
            "skipped" => Some(Self::Skipped),
            "unknown" => Some(Self::Unknown),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepStateStatus {
    Pending,
    Active,
    Completed,
    Skipped,
}

impl StepStateStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Active => "active",
            Self::Completed => "completed",
            Self::Skipped => "skipped",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "pending" => Some(Self::Pending),
            "active" => Some(Self::Active),
            "completed" => Some(Self::Completed),
            "skipped" => Some(Self::Skipped),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LessonSessionRecord {
    pub learning_session_id: EntityId,
    pub learner_id: EntityId,
    pub package_id: String,
    pub package_version: String,
    pub package_content_hash: String,
    pub lesson_id: String,
    pub lesson_version: String,
    pub kind: LearningSessionKind,
    pub policy_version: String,
    pub runtime_status: RuntimeStatus,
    pub current_step_id: Option<String>,
    pub baseline_status: BaselineStatus,
    pub started_at: Option<String>,
    pub paused_at: Option<String>,
    pub completed_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone)]
pub struct NewLessonSession {
    pub record: LessonSessionRecord,
    pub steps: Vec<StepStateRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StepStateRecord {
    pub lesson_session_id: EntityId,
    pub step_id: String,
    pub step_index: i32,
    pub step_type: StepType,
    pub required: bool,
    pub status: StepStateStatus,
    pub attempt_count: u32,
    pub hint_level: u16,
    pub last_feedback_id: Option<EntityId>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BaselineRecord {
    pub id: EntityId,
    pub lesson_session_id: EntityId,
    pub objective_ids: Vec<EntityId>,
    pub question_version_ids: Vec<EntityId>,
    pub result: BaselineResult,
    pub rationale: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BaselineResult {
    EstimatedStart,
    InsufficientEvidence,
    Skipped,
}

impl BaselineResult {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::EstimatedStart => "estimated_start",
            Self::InsufficientEvidence => "insufficient_evidence",
            Self::Skipped => "skipped",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "estimated_start" => Some(Self::EstimatedStart),
            "insufficient_evidence" => Some(Self::InsufficientEvidence),
            "skipped" => Some(Self::Skipped),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdaptationRecord {
    pub id: EntityId,
    pub lesson_session_id: EntityId,
    pub from_step_id: Option<String>,
    pub to_step_id: Option<String>,
    pub reason_code: String,
    pub evidence_ids: Vec<EntityId>,
    pub policy_version: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredSubmission {
    pub response_id: EntityId,
    pub feedback_id: EntityId,
    pub evidence_id: EntityId,
    pub step_id: String,
    pub answer_class: String,
    pub feedback_message: String,
    pub submitted_at: String,
}

#[derive(Debug, Clone)]
pub struct NewSubmission {
    pub session: LessonSessionRecord,
    pub response_id: EntityId,
    pub interpretation_id: EntityId,
    pub evidence_id: EntityId,
    pub feedback_id: EntityId,
    pub question_version_id: EntityId,
    pub objective_id: EntityId,
    pub dimension: String,
    pub step_id: String,
    pub attempt_number: u32,
    pub response_text: Option<String>,
    pub selected_options: Vec<String>,
    pub confidence: Option<u8>,
    pub client_mutation_id: String,
    pub answer_class: String,
    pub classification: String,
    pub direction: String,
    pub feedback_message: String,
    pub rationale: String,
    pub submitted_at: String,
    pub updated_step: StepStateRecord,
    pub next_step_id: Option<String>,
    pub runtime_status: RuntimeStatus,
    pub section_reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObjectiveProgress {
    pub objective_id: EntityId,
    pub supporting_evidence: u64,
    pub contradicting_evidence: u64,
    pub inconclusive_evidence: u64,
    pub distinct_sessions: u64,
    pub mastery_status: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressRecord {
    pub objectives: Vec<ObjectiveProgress>,
    pub note: String,
}

#[async_trait]
pub trait LearningRepository: Send + Sync {
    async fn create_session(
        &self,
        session: &NewLessonSession,
    ) -> Result<LessonSessionRecord, LearningError>;
    async fn get_session(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
    ) -> Result<Option<LessonSessionRecord>, LearningError>;
    async fn update_session(
        &self,
        session: &LessonSessionRecord,
        expected: RuntimeStatus,
    ) -> Result<bool, LearningError>;
    async fn transition_outer_session(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
        expected: &str,
        next: &str,
        ended_at: Option<&str>,
    ) -> Result<bool, LearningError>;
    async fn list_steps(
        &self,
        session_id: &EntityId,
    ) -> Result<Vec<StepStateRecord>, LearningError>;
    async fn update_step(
        &self,
        step: &StepStateRecord,
        expected: StepStateStatus,
    ) -> Result<bool, LearningError>;
    async fn insert_baseline(&self, baseline: &BaselineRecord) -> Result<(), LearningError>;
    async fn get_baseline(
        &self,
        session_id: &EntityId,
    ) -> Result<Option<BaselineRecord>, LearningError>;
    async fn insert_adaptation(&self, decision: &AdaptationRecord) -> Result<(), LearningError>;
    async fn latest_adaptation(
        &self,
        session_id: &EntityId,
    ) -> Result<Option<AdaptationRecord>, LearningError>;
    async fn find_submission(
        &self,
        learner_id: &EntityId,
        client_mutation_id: &str,
    ) -> Result<Option<StoredSubmission>, LearningError>;
    async fn next_attempt_number(
        &self,
        session_id: &EntityId,
        question_version_id: &EntityId,
    ) -> Result<u32, LearningError>;
    async fn insert_submission(
        &self,
        submission: &NewSubmission,
    ) -> Result<StoredSubmission, LearningError>;
    async fn progress(&self, learner_id: &EntityId) -> Result<ProgressRecord, LearningError>;
}

#[derive(Clone)]
pub struct LearningService {
    repository: Arc<dyn LearningRepository>,
    content: Arc<dyn ContentRepository>,
    clock: Arc<dyn Clock>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartLessonRequest {
    pub package_id: String,
    pub package_version: String,
    pub lesson_id: String,
    #[serde(default)]
    pub kind: Option<LearningSessionKind>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LessonSessionView {
    pub session_id: String,
    pub learner_id: String,
    pub package_id: String,
    pub package_version: String,
    pub package_content_hash: String,
    pub lesson_id: String,
    pub lesson_version: String,
    pub kind: String,
    pub runtime_status: String,
    pub baseline_status: String,
    pub current_step_id: Option<String>,
    pub started_at: Option<String>,
    pub paused_at: Option<String>,
    pub completed_at: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StepView {
    pub step_id: String,
    pub step_index: i32,
    pub step_type: String,
    pub purpose: String,
    pub objective_ids: Vec<String>,
    pub required: bool,
    pub status: String,
    pub attempt_count: u32,
    pub hint_level: u16,
    pub feedback_policy: String,
    pub asset_ids: Vec<String>,
    pub alt_text: Option<String>,
    pub transcript: Option<String>,
    pub question: Option<QuestionView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct QuestionView {
    pub question_version_id: Option<String>,
    pub question_type: String,
    pub stem: String,
    pub cognitive_demand: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct NextStepView {
    pub session: LessonSessionView,
    pub step: Option<StepView>,
    pub reason: String,
    pub next_action: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct FeedbackView {
    pub answer_class: String,
    pub message: String,
    pub source: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct SubmissionView {
    pub response_id: String,
    pub evidence_id: String,
    pub feedback: FeedbackView,
    pub step: StepStateView,
    pub next_step_id: Option<String>,
    pub session_status: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct StepStateView {
    pub step_id: String,
    pub status: String,
    pub attempt_count: u32,
    pub hint_level: u16,
}

#[derive(Debug, Clone, Serialize)]
pub struct BaselineView {
    pub result: String,
    pub baseline_status: String,
    pub objective_ids: Vec<String>,
    pub question_version_ids: Vec<String>,
    pub rationale: String,
}

impl LearningService {
    pub fn new(
        repository: Arc<dyn LearningRepository>,
        content: Arc<dyn ContentRepository>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            repository,
            content,
            clock,
        }
    }

    pub fn repository(&self) -> &Arc<dyn LearningRepository> {
        &self.repository
    }

    fn now(&self) -> String {
        format_epoch(self.clock.now_epoch_seconds())
    }

    pub async fn start(
        &self,
        learner_id: &EntityId,
        request: StartLessonRequest,
    ) -> Result<LessonSessionView, LearningError> {
        let package_id = EntityId::parse(request.package_id.clone())
            .map_err(|_| LearningError::invalid("package_id", "expected a UUID"))?;
        if request.lesson_id.trim().is_empty() {
            return Err(LearningError::invalid("lesson_id", "is required"));
        }
        let record = self
            .content
            .get_package(package_id.as_str(), &request.package_version)
            .await?
            .ok_or_else(|| {
                LearningError::ContentUnavailable(format!(
                    "{}@{} is not published",
                    request.package_id, request.package_version
                ))
            })?;
        if record.status != PackageStatus::Published {
            return Err(LearningError::ContentUnavailable(format!(
                "{}@{} is not published",
                request.package_id, request.package_version
            )));
        }
        let package = &record.package;
        let content_hash = package.content_hash.clone().ok_or_else(|| {
            LearningError::ContentUnavailable("published package has no content hash".to_owned())
        })?;
        let lesson = package
            .lessons
            .iter()
            .find(|lesson| lesson.lesson_id == request.lesson_id)
            .ok_or_else(|| {
                LearningError::ContentUnavailable(format!(
                    "lesson {} is not in the pinned package",
                    request.lesson_id
                ))
            })?
            .clone();
        validate_lesson(package, &lesson)?;

        let now = self.now();
        let session_id = EntityId::generate();
        let kind = request.kind.unwrap_or(LearningSessionKind::Study);
        let steps = lesson
            .steps
            .iter()
            .enumerate()
            .map(|(index, step)| StepStateRecord {
                lesson_session_id: session_id.clone(),
                step_id: step.step_id.clone(),
                step_index: index as i32,
                step_type: step.step_type,
                required: step.required,
                status: StepStateStatus::Pending,
                attempt_count: 0,
                hint_level: 0,
                last_feedback_id: None,
                started_at: None,
                completed_at: None,
            })
            .collect::<Vec<_>>();
        let first = steps
            .iter()
            .position(|step| step.required)
            .or(if steps.is_empty() { None } else { Some(0) })
            .map(|index| {
                let mut step = steps[index].clone();
                step.status = StepStateStatus::Active;
                step.started_at = Some(now.clone());
                step
            });
        let mut steps = steps;
        if let Some(first) = &first {
            if let Some(index) = steps.iter().position(|step| step.step_id == first.step_id) {
                steps[index] = first.clone();
            }
        }
        let lesson_session = LessonSessionRecord {
            learning_session_id: session_id.clone(),
            learner_id: learner_id.clone(),
            package_id: package.package_id.as_str().to_owned(),
            package_version: package.package_version.clone(),
            package_content_hash: content_hash,
            lesson_id: lesson.lesson_id.clone(),
            lesson_version: package.package_version.clone(),
            kind,
            policy_version: LEARNING_POLICY_VERSION.to_owned(),
            runtime_status: RuntimeStatus::InProgress,
            current_step_id: first.as_ref().map(|step| step.step_id.clone()),
            baseline_status: BaselineStatus::NotStarted,
            started_at: Some(now.clone()),
            paused_at: None,
            completed_at: None,
            created_at: now,
        };
        let saved = self
            .repository
            .create_session(&NewLessonSession {
                record: lesson_session.clone(),
                steps,
            })
            .await?;
        self.repository
            .insert_adaptation(&AdaptationRecord {
                id: EntityId::generate(),
                lesson_session_id: saved.learning_session_id.clone(),
                from_step_id: None,
                to_step_id: saved.current_step_id.clone(),
                reason_code: "lesson_started".to_owned(),
                evidence_ids: Vec::new(),
                policy_version: LEARNING_POLICY_VERSION.to_owned(),
                created_at: self.now(),
            })
            .await?;
        self.view(&saved).await
    }

    async fn load_owned(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
    ) -> Result<LessonSessionRecord, LearningError> {
        let session = self
            .repository
            .get_session(learner_id, session_id)
            .await?
            .ok_or(LearningError::SessionNotFound)?;
        Ok(session)
    }

    pub async fn get(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
    ) -> Result<LessonSessionView, LearningError> {
        let session = self.load_owned(learner_id, session_id).await?;
        self.view(&session).await
    }

    async fn view(
        &self,
        session: &LessonSessionRecord,
    ) -> Result<LessonSessionView, LearningError> {
        Ok(LessonSessionView {
            session_id: session.learning_session_id.as_str().to_owned(),
            learner_id: session.learner_id.as_str().to_owned(),
            package_id: session.package_id.clone(),
            package_version: session.package_version.clone(),
            package_content_hash: session.package_content_hash.clone(),
            lesson_id: session.lesson_id.clone(),
            lesson_version: session.lesson_version.clone(),
            kind: session.kind.as_str().to_owned(),
            runtime_status: session.runtime_status.as_str().to_owned(),
            baseline_status: session.baseline_status.as_str().to_owned(),
            current_step_id: session.current_step_id.clone(),
            started_at: session.started_at.clone(),
            paused_at: session.paused_at.clone(),
            completed_at: session.completed_at.clone(),
        })
    }

    pub async fn baseline(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
        question_version_ids: Vec<String>,
        skipped: bool,
    ) -> Result<BaselineView, LearningError> {
        let session = self.load_owned(learner_id, session_id).await?;
        if session.runtime_status != RuntimeStatus::InProgress {
            return Err(LearningError::NotActive);
        }
        if session.baseline_status != BaselineStatus::NotStarted {
            return Err(LearningError::Conflict(
                "baseline has already been submitted for this session".to_owned(),
            ));
        }
        if skipped && !question_version_ids.is_empty() {
            return Err(LearningError::invalid(
                "question_version_ids",
                "must be empty when the baseline is skipped",
            ));
        }
        if !skipped && question_version_ids.is_empty() {
            return Err(LearningError::invalid(
                "question_version_ids",
                "submit answers or mark the baseline as skipped",
            ));
        }
        if question_version_ids.len() > MAX_BASELINE_QUESTIONS {
            return Err(LearningError::invalid(
                "question_version_ids",
                "a baseline may contain at most three questions",
            ));
        }
        let package = self
            .content
            .get_package(&session.package_id, &session.package_version)
            .await?
            .ok_or_else(|| {
                LearningError::ContentUnavailable(
                    "the pinned lesson package is no longer available".to_owned(),
                )
            })?;
        if package.package.content_hash.as_deref() != Some(&session.package_content_hash) {
            return Err(LearningError::ContentUnavailable(
                "the pinned lesson package content changed unexpectedly".to_owned(),
            ));
        }
        let mut objective_ids = Vec::new();
        let mut version_ids = Vec::new();
        for value in &question_version_ids {
            let question_id = EntityId::parse(value.clone())
                .map_err(|_| LearningError::invalid("question_version_ids", "expected UUIDs"))?;
            let question = package
                .package
                .questions
                .iter()
                .find(|question| question.question_version_id.as_ref() == Some(&question_id))
                .ok_or_else(|| {
                    LearningError::invalid(
                        "question_version_ids",
                        "question version is not part of the pinned package",
                    )
                })?;
            version_ids.push(question_id);
            if !objective_ids.contains(&question.objective_id) {
                objective_ids.push(question.objective_id.clone());
            }
        }
        let result = if skipped {
            BaselineResult::Skipped
        } else {
            BaselineResult::EstimatedStart
        };
        let record = BaselineRecord {
            id: EntityId::generate(),
            lesson_session_id: session_id.clone(),
            objective_ids: objective_ids.clone(),
            question_version_ids: version_ids.clone(),
            result,
            rationale: if skipped {
                "The learner skipped the baseline; starting knowledge is recorded as unknown."
                    .to_owned()
            } else {
                "A short baseline estimates a starting point only; it is not a mastery claim."
                    .to_owned()
            },
            created_at: self.now(),
        };
        self.repository.insert_baseline(&record).await?;
        let mut updated = session;
        updated.baseline_status = if skipped {
            BaselineStatus::Skipped
        } else {
            BaselineStatus::Completed
        };
        if !self
            .repository
            .update_session(&updated, RuntimeStatus::InProgress)
            .await?
        {
            return Err(LearningError::Conflict(
                "the session changed while recording the baseline".to_owned(),
            ));
        }
        Ok(BaselineView {
            result: record.result.as_str().to_owned(),
            baseline_status: updated.baseline_status.as_str().to_owned(),
            objective_ids: objective_ids
                .iter()
                .map(|id| id.as_str().to_owned())
                .collect(),
            question_version_ids: version_ids
                .iter()
                .map(|id| id.as_str().to_owned())
                .collect(),
            rationale: record.rationale,
        })
    }

    pub async fn next(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
    ) -> Result<NextStepView, LearningError> {
        let session = self.load_owned(learner_id, session_id).await?;
        let session_view = self.view(&session).await?;
        if session.runtime_status == RuntimeStatus::Paused {
            return Ok(NextStepView {
                session: session_view,
                step: None,
                reason: "session_paused".to_owned(),
                next_action: "resume".to_owned(),
            });
        }
        if session.runtime_status == RuntimeStatus::Completed {
            return Ok(NextStepView {
                session: session_view,
                step: None,
                reason: "session_completed".to_owned(),
                next_action: "review_progress".to_owned(),
            });
        }
        if session.runtime_status != RuntimeStatus::InProgress {
            return Err(LearningError::NotActive);
        }
        let steps = self.repository.list_steps(session_id).await?;
        let current = session
            .current_step_id
            .as_ref()
            .and_then(|step_id| steps.iter().find(|step| &step.step_id == step_id))
            .or_else(|| {
                steps.iter().find(|step| {
                    step.status == StepStateStatus::Active
                        || (step.status == StepStateStatus::Pending && step.required)
                })
            });
        let Some(current) = current else {
            return Ok(NextStepView {
                session: session_view,
                step: None,
                reason: "lesson_steps_exhausted".to_owned(),
                next_action: "complete".to_owned(),
            });
        };
        let package = self
            .content
            .get_package(&session.package_id, &session.package_version)
            .await?
            .ok_or_else(|| {
                LearningError::ContentUnavailable(
                    "the pinned lesson package is no longer available".to_owned(),
                )
            })?;
        if package.package.content_hash.as_deref() != Some(&session.package_content_hash) {
            return Err(LearningError::ContentUnavailable(
                "the pinned lesson package content changed unexpectedly".to_owned(),
            ));
        }
        let lesson = package
            .package
            .lessons
            .iter()
            .find(|lesson| lesson.lesson_id == session.lesson_id)
            .ok_or_else(|| {
                LearningError::ContentUnavailable("the pinned lesson is missing".to_owned())
            })?;
        let step = lesson
            .steps
            .iter()
            .find(|step| step.step_id == current.step_id)
            .ok_or_else(|| LearningError::StepNotFound(current.step_id.clone()))?;
        let reason = self
            .repository
            .latest_adaptation(session_id)
            .await?
            .map(|decision| decision.reason_code)
            .unwrap_or_else(|| "current_step".to_owned());
        Ok(NextStepView {
            session: session_view,
            step: Some(step_view(step, current, &package.package)?),
            reason,
            next_action: "continue".to_owned(),
        })
    }

    pub async fn complete_step(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
        step_id: &str,
    ) -> Result<NextStepView, LearningError> {
        let mut session = self.load_owned(learner_id, session_id).await?;
        if session.runtime_status != RuntimeStatus::InProgress {
            return Err(LearningError::NotActive);
        }
        let steps = self.repository.list_steps(session_id).await?;
        let mut current = steps
            .iter()
            .find(|step| step.step_id == step_id)
            .cloned()
            .ok_or_else(|| LearningError::StepNotFound(step_id.to_owned()))?;
        if current.status == StepStateStatus::Completed {
            return self.next(learner_id, session_id).await;
        }
        if current.status != StepStateStatus::Active {
            return Err(LearningError::StepNotReady(step_id.to_owned()));
        }
        let package = self
            .content
            .get_package(&session.package_id, &session.package_version)
            .await?
            .ok_or_else(|| {
                LearningError::ContentUnavailable(
                    "the pinned lesson package is no longer available".to_owned(),
                )
            })?;
        let lesson = package
            .package
            .lessons
            .iter()
            .find(|lesson| lesson.lesson_id == session.lesson_id)
            .ok_or_else(|| {
                LearningError::ContentUnavailable("the pinned lesson is missing".to_owned())
            })?;
        let step = lesson
            .steps
            .iter()
            .find(|step| step.step_id == step_id)
            .ok_or_else(|| LearningError::StepNotFound(step_id.to_owned()))?;
        if step.question_local_id.is_some() {
            return Err(LearningError::invalid(
                "step_id",
                "this step requires a submitted response",
            ));
        }
        let now = self.now();
        current.status = StepStateStatus::Completed;
        current.completed_at = Some(now.clone());
        if !self
            .repository
            .update_step(&current, StepStateStatus::Active)
            .await?
        {
            return Err(LearningError::Conflict(
                "the lesson step changed concurrently".to_owned(),
            ));
        }
        let next = steps
            .iter()
            .filter(|step| step.step_index > current.step_index)
            .find(|step| step.status == StepStateStatus::Pending)
            .cloned();
        if let Some(next) = &next {
            let mut active = next.clone();
            active.status = StepStateStatus::Active;
            active.started_at = Some(now.clone());
            self.repository
                .update_step(&active, StepStateStatus::Pending)
                .await?;
            session.current_step_id = Some(active.step_id.clone());
        } else {
            session.current_step_id = None;
        }
        self.repository
            .update_session(&session, RuntimeStatus::InProgress)
            .await?;
        self.repository
            .insert_adaptation(&AdaptationRecord {
                id: EntityId::generate(),
                lesson_session_id: session_id.clone(),
                from_step_id: Some(step_id.to_owned()),
                to_step_id: session.current_step_id.clone(),
                reason_code: "step_completed".to_owned(),
                evidence_ids: Vec::new(),
                policy_version: LEARNING_POLICY_VERSION.to_owned(),
                created_at: now,
            })
            .await?;
        self.next(learner_id, session_id).await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn submit_response(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
        step_id: &str,
        response_text: Option<String>,
        selected_options: Vec<String>,
        confidence: Option<u8>,
        idempotency_key: &str,
    ) -> Result<SubmissionView, LearningError> {
        if idempotency_key.trim().len() < 8 {
            return Err(LearningError::invalid(
                "idempotency_key",
                "must be at least 8 characters",
            ));
        }
        if let Some(existing) = self
            .repository
            .find_submission(learner_id, idempotency_key)
            .await?
        {
            let session = self.load_owned(learner_id, session_id).await?;
            return Ok(SubmissionView {
                response_id: existing.response_id.as_str().to_owned(),
                evidence_id: existing.evidence_id.as_str().to_owned(),
                feedback: FeedbackView {
                    answer_class: existing.answer_class,
                    message: existing.feedback_message,
                    source: "deterministic",
                },
                step: StepStateView {
                    step_id: existing.step_id,
                    status: "active".to_owned(),
                    attempt_count: 0,
                    hint_level: 0,
                },
                next_step_id: session.current_step_id,
                session_status: session.runtime_status.as_str().to_owned(),
            });
        }

        let mut session = self.load_owned(learner_id, session_id).await?;
        if session.runtime_status != RuntimeStatus::InProgress {
            return Err(LearningError::NotActive);
        }
        let steps = self.repository.list_steps(session_id).await?;
        let mut current = steps
            .iter()
            .find(|step| step.step_id == step_id)
            .cloned()
            .ok_or_else(|| LearningError::StepNotFound(step_id.to_owned()))?;
        if current.status != StepStateStatus::Active {
            return Err(LearningError::StepNotReady(step_id.to_owned()));
        }
        if response_text.as_deref().unwrap_or("").trim().is_empty()
            && selected_options.iter().all(|value| value.trim().is_empty())
        {
            return Err(LearningError::invalid(
                "response",
                "submit an answer or selected option",
            ));
        }
        if confidence.is_some_and(|value| !(1..=5).contains(&value)) {
            return Err(LearningError::invalid(
                "self_reported_confidence",
                "must be between 1 and 5",
            ));
        }
        let package = self
            .content
            .get_package(&session.package_id, &session.package_version)
            .await?
            .ok_or_else(|| {
                LearningError::ContentUnavailable(
                    "the pinned lesson package is no longer available".to_owned(),
                )
            })?;
        if package.package.content_hash.as_deref() != Some(&session.package_content_hash) {
            return Err(LearningError::ContentUnavailable(
                "the pinned lesson package content changed unexpectedly".to_owned(),
            ));
        }
        let lesson = package
            .package
            .lessons
            .iter()
            .find(|lesson| lesson.lesson_id == session.lesson_id)
            .ok_or_else(|| {
                LearningError::ContentUnavailable("the pinned lesson is missing".to_owned())
            })?;
        let step = lesson
            .steps
            .iter()
            .find(|step| step.step_id == step_id)
            .ok_or_else(|| LearningError::StepNotFound(step_id.to_owned()))?;
        let local_id = step.question_local_id.as_deref().ok_or_else(|| {
            LearningError::invalid("step_id", "this step does not accept a response")
        })?;
        let question = package
            .package
            .questions
            .iter()
            .find(|question| question.local_id == local_id)
            .ok_or_else(|| {
                LearningError::ContentUnavailable(format!(
                    "question {local_id} is not in the pinned package"
                ))
            })?;
        let question_version_id = question
            .question_version_id
            .clone()
            .ok_or(LearningError::AnswerKeyUnavailable)?;
        let objective_id = question.objective_id.clone();
        let dimension = question
            .criteria
            .first()
            .map(|criterion| criterion.dimension.as_str().to_owned())
            .unwrap_or_else(|| "conceptual_understanding".to_owned());

        let answer_class = classify_answer(question, response_text.as_deref(), &selected_options);
        let is_correct = answer_class == "correct";
        let evidence_classification = "insufficient_evidence";
        let direction = if is_correct {
            "supports"
        } else {
            "contradicts"
        };
        let feedback_message = feedback_message(question, &answer_class);
        let rationale = match answer_class.as_str() {
            "correct" => {
                "The submitted answer matched the pinned answer key. A single observation is insufficient evidence of mastery."
            }
            "partial" => {
                "The submitted answer matched part of the pinned answer key. The remaining uncertainty is preserved."
            }
            _ => {
                "The submitted answer did not match the pinned answer key. This is evidence to investigate, not a diagnosis."
            }
        };
        let now = self.now();
        let reached_limit = !is_correct && current.attempt_count + 1 >= MAX_STEP_ATTEMPTS;
        let advances = is_correct || reached_limit;
        let next_step = if advances {
            next_after_step(&steps, &current, step, &answer_class)
        } else {
            None
        };
        let mut next_step_id = next_step.clone();
        let mut reason = if next_step.is_some() {
            "step_completed".to_owned()
        } else if !advances {
            "retry_with_scaffold".to_owned()
        } else {
            "lesson_steps_exhausted".to_owned()
        };
        if is_correct {
            if let Some(branch) = branch_target(step, &answer_class) {
                next_step_id = Some(branch.clone());
                reason = format!("branch:{}", branch);
            }
        }
        if advances {
            current.status = StepStateStatus::Completed;
            current.completed_at = Some(now.clone());
            if reached_limit {
                reason = "attempt_limit_reached".to_owned();
            }
        } else {
            current.hint_level = current.hint_level.saturating_add(1).min(5);
        }
        current.attempt_count += 1;
        if let Some(target) = &next_step_id {
            if let Some(next) = steps.iter().find(|step| &step.step_id == target) {
                if next.status == StepStateStatus::Pending {
                    // The repository transition is applied below as part of
                    // the same logical step progression.
                    let mut active = next.clone();
                    active.status = StepStateStatus::Active;
                    active.started_at = Some(now.clone());
                    self.repository
                        .update_step(&active, StepStateStatus::Pending)
                        .await?;
                }
            }
        }
        if !self
            .repository
            .update_step(&current, StepStateStatus::Active)
            .await?
        {
            return Err(LearningError::Conflict(
                "the lesson step changed concurrently".to_owned(),
            ));
        }
        session.current_step_id = next_step_id.clone();
        if next_step_id.is_none() {
            session.current_step_id = None;
        }
        let attempt_number = self
            .repository
            .next_attempt_number(session_id, &question_version_id)
            .await?;
        let submission = NewSubmission {
            session: session.clone(),
            response_id: EntityId::generate(),
            interpretation_id: EntityId::generate(),
            evidence_id: EntityId::generate(),
            feedback_id: EntityId::generate(),
            question_version_id,
            objective_id,
            dimension,
            step_id: step_id.to_owned(),
            attempt_number,
            response_text: response_text.filter(|value| !value.trim().is_empty()),
            selected_options: selected_options
                .into_iter()
                .filter(|value| !value.trim().is_empty())
                .collect(),
            confidence,
            client_mutation_id: idempotency_key.to_owned(),
            answer_class: answer_class.clone(),
            classification: evidence_classification.to_owned(),
            direction: direction.to_owned(),
            feedback_message: feedback_message.clone(),
            rationale: rationale.to_owned(),
            submitted_at: now.clone(),
            updated_step: current.clone(),
            next_step_id: next_step_id.clone(),
            runtime_status: RuntimeStatus::InProgress,
            section_reason: reason.clone(),
        };
        let stored = self.repository.insert_submission(&submission).await?;
        self.repository
            .insert_adaptation(&AdaptationRecord {
                id: EntityId::generate(),
                lesson_session_id: session_id.clone(),
                from_step_id: Some(step_id.to_owned()),
                to_step_id: next_step_id.clone(),
                reason_code: reason,
                evidence_ids: vec![submission.evidence_id.clone()],
                policy_version: LEARNING_POLICY_VERSION.to_owned(),
                created_at: self.now(),
            })
            .await?;
        Ok(SubmissionView {
            response_id: stored.response_id.as_str().to_owned(),
            evidence_id: stored.evidence_id.as_str().to_owned(),
            feedback: FeedbackView {
                answer_class: stored.answer_class,
                message: stored.feedback_message,
                source: "deterministic",
            },
            step: StepStateView {
                step_id: current.step_id,
                status: current.status.as_str().to_owned(),
                attempt_count: current.attempt_count,
                hint_level: current.hint_level,
            },
            next_step_id,
            session_status: session.runtime_status.as_str().to_owned(),
        })
    }

    pub async fn pause(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
    ) -> Result<LessonSessionView, LearningError> {
        let mut session = self.load_owned(learner_id, session_id).await?;
        if session.runtime_status != RuntimeStatus::InProgress {
            return Err(LearningError::NotActive);
        }
        let now = self.now();
        if !self
            .repository
            .transition_outer_session(learner_id, session_id, "active", "paused", None)
            .await?
        {
            return Err(LearningError::Conflict(
                "the lesson session is no longer active".to_owned(),
            ));
        }
        session.runtime_status = RuntimeStatus::Paused;
        session.paused_at = Some(now);
        self.repository
            .update_session(&session, RuntimeStatus::InProgress)
            .await?;
        self.view(&session).await
    }

    pub async fn resume(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
    ) -> Result<LessonSessionView, LearningError> {
        let mut session = self.load_owned(learner_id, session_id).await?;
        if session.runtime_status != RuntimeStatus::Paused {
            return Err(LearningError::NotActive);
        }
        if !self
            .repository
            .transition_outer_session(learner_id, session_id, "paused", "active", None)
            .await?
        {
            return Err(LearningError::Conflict(
                "the lesson session is no longer paused".to_owned(),
            ));
        }
        session.runtime_status = RuntimeStatus::InProgress;
        session.paused_at = None;
        self.repository
            .update_session(&session, RuntimeStatus::Paused)
            .await?;
        self.view(&session).await
    }

    pub async fn complete(
        &self,
        learner_id: &EntityId,
        session_id: &EntityId,
    ) -> Result<LessonSessionView, LearningError> {
        let mut session = self.load_owned(learner_id, session_id).await?;
        if session.runtime_status != RuntimeStatus::InProgress {
            return Err(LearningError::NotActive);
        }
        let steps = self.repository.list_steps(session_id).await?;
        if steps
            .iter()
            .any(|step| step.required && step.status != StepStateStatus::Completed)
        {
            return Err(LearningError::Conflict(
                "required lesson steps are not complete".to_owned(),
            ));
        }
        let now = self.now();
        if !self
            .repository
            .transition_outer_session(learner_id, session_id, "active", "completed", Some(&now))
            .await?
        {
            return Err(LearningError::Conflict(
                "the lesson session changed concurrently".to_owned(),
            ));
        }
        session.runtime_status = RuntimeStatus::Completed;
        session.completed_at = Some(now);
        self.repository
            .update_session(&session, RuntimeStatus::InProgress)
            .await?;
        self.view(&session).await
    }

    pub async fn progress(&self, learner_id: &EntityId) -> Result<ProgressRecord, LearningError> {
        self.repository.progress(learner_id).await
    }
}

fn validate_lesson(package: &ContentPackage, lesson: &Lesson) -> Result<(), LearningError> {
    if lesson.steps.is_empty() {
        return Err(LearningError::ContentUnavailable(
            "the lesson has no instructional steps".to_owned(),
        ));
    }
    if lesson.objective_ids.is_empty() {
        return Err(LearningError::ContentUnavailable(
            "the lesson does not name a learning objective".to_owned(),
        ));
    }
    let package_objectives: HashSet<&str> =
        package.objective_ids.iter().map(EntityId::as_str).collect();
    for objective in &lesson.objective_ids {
        if !package_objectives.contains(objective.as_str()) {
            return Err(LearningError::ContentUnavailable(
                "the lesson references an objective outside the package".to_owned(),
            ));
        }
    }
    Ok(())
}

fn step_view(
    step: &LessonStep,
    state: &StepStateRecord,
    package: &ContentPackage,
) -> Result<StepView, LearningError> {
    let question = match &step.question_local_id {
        Some(local_id) => {
            let question = package
                .questions
                .iter()
                .find(|question| &question.local_id == local_id)
                .ok_or_else(|| {
                    LearningError::ContentUnavailable(format!(
                        "question {local_id} is not in the pinned package"
                    ))
                })?;
            Some(QuestionView {
                question_version_id: question
                    .question_version_id
                    .as_ref()
                    .map(|id| id.as_str().to_owned()),
                question_type: question.question_type.as_str().to_owned(),
                stem: question.stem.clone(),
                cognitive_demand: question.cognitive_demand.as_str().to_owned(),
            })
        }
        None => None,
    };
    Ok(StepView {
        step_id: step.step_id.clone(),
        step_index: state.step_index,
        step_type: step.step_type.as_str().to_owned(),
        purpose: step.purpose.clone(),
        objective_ids: step
            .objective_ids
            .iter()
            .map(|id| id.as_str().to_owned())
            .collect(),
        required: step.required,
        status: state.status.as_str().to_owned(),
        attempt_count: state.attempt_count,
        hint_level: state.hint_level,
        feedback_policy: step.feedback_policy.as_str().to_owned(),
        asset_ids: step.asset_ids.clone(),
        alt_text: step.alt_text.clone(),
        transcript: step.transcript.clone(),
        question,
    })
}

fn classify_answer(
    question: &QuestionDefinition,
    response_text: Option<&str>,
    selected_options: &[String],
) -> String {
    let normalized_text = response_text.map(normalize_answer);
    let mut options = selected_options
        .iter()
        .map(|value| normalize_answer(value))
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>();
    options.sort();
    options.dedup();
    let keys = question
        .answer_key
        .iter()
        .map(|value| normalize_answer(value))
        .filter(|value| !value.is_empty())
        .collect::<Vec<_>>();
    if !options.is_empty() {
        let mut key_options = keys.clone();
        key_options.sort();
        key_options.dedup();
        if options == key_options {
            return "correct".to_owned();
        }
        if options.iter().any(|option| key_options.contains(option)) {
            return "partial".to_owned();
        }
        if question.question_type == QuestionType::MultipleChoice {
            return "incorrect".to_owned();
        }
    }
    if let Some(text) = &normalized_text {
        if keys.iter().any(|key| key == text) {
            return "correct".to_owned();
        }
        if question.question_type == QuestionType::MultipleChoice
            && keys
                .iter()
                .any(|key| text.split(',').any(|part| part.trim() == key))
        {
            return "partial".to_owned();
        }
    }
    "incorrect".to_owned()
}

fn normalize_answer(value: &str) -> String {
    value
        .trim()
        .trim_matches('"')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn feedback_message(question: &QuestionDefinition, answer_class: &str) -> String {
    let preferred = question
        .feedback
        .iter()
        .find(|rule| rule.answer_class == answer_class)
        .or_else(|| {
            question.feedback.iter().find(|rule| {
                (answer_class == "incorrect" && rule.answer_class == "incorrect")
                    || (answer_class == "partial" && rule.answer_class == "incorrect")
            })
        });
    if let Some(rule) = preferred {
        return rule.message.clone();
    }
    if answer_class == "correct" {
        "That answer matches the expected result. This single response is not yet evidence of mastery."
            .to_owned()
    } else {
        "That answer does not match the expected result yet. Review the reasoning and try a smaller step."
            .to_owned()
    }
}

fn next_after_step(
    steps: &[StepStateRecord],
    current: &StepStateRecord,
    _step: &LessonStep,
    _answer_class: &str,
) -> Option<String> {
    steps
        .iter()
        .filter(|candidate| candidate.step_index > current.step_index)
        .find(|candidate| candidate.status == StepStateStatus::Pending)
        .map(|candidate| candidate.step_id.clone())
}

fn branch_target(step: &LessonStep, answer_class: &str) -> Option<String> {
    step.branch_conditions
        .iter()
        .find(|branch| branch.condition == answer_class || branch.condition == "always")
        .map(|branch| branch.target_step_id.clone())
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::{
        auth::FixedClock,
        content::memory::MemoryContentRepository,
        domain::{content::ContentPackage, ids::EntityId},
        learning::memory::MemoryLearningRepository,
    };

    fn service() -> (
        LearningService,
        Arc<MemoryLearningRepository>,
        Arc<MemoryContentRepository>,
        EntityId,
        String,
        String,
    ) {
        let content = Arc::new(MemoryContentRepository::new());
        let mut package: ContentPackage = serde_json::from_str(include_str!(
            "../../tests/fixtures/content/valid_lesson.quira.json"
        ))
        .expect("synthetic package");
        package.seal().expect("seal synthetic package");
        content
            .seed_published(package.clone())
            .expect("seed published package");
        let repository = Arc::new(MemoryLearningRepository::new());
        let service = LearningService::new(
            repository.clone(),
            content.clone(),
            Arc::new(FixedClock::new(1_800_000_000)),
        );
        let learner = EntityId::parse("01920000-0000-7000-8000-000000000099").unwrap();
        (
            service,
            repository,
            content,
            learner,
            package.package_id.as_str().to_owned(),
            package.package_version.clone(),
        )
    }

    async fn start(
        service: &LearningService,
        learner: &EntityId,
        package: &str,
        version: &str,
    ) -> LessonSessionView {
        service
            .start(
                learner,
                StartLessonRequest {
                    package_id: package.to_owned(),
                    package_version: version.to_owned(),
                    lesson_id: "lesson-fractions-halves".to_owned(),
                    kind: None,
                },
            )
            .await
            .expect("start lesson")
    }

    #[tokio::test]
    async fn guided_lesson_advances_and_keeps_evidence_insufficient() {
        let (service, _, _, learner, package, version) = service();
        let session = start(&service, &learner, &package, &version).await;
        assert_eq!(session.runtime_status, "in_progress");
        assert_eq!(session.current_step_id.as_deref(), Some("orient-1"));

        let baseline = service
            .baseline(
                &learner,
                &EntityId::parse(session.session_id.clone()).unwrap(),
                vec![],
                true,
            )
            .await
            .expect("skip baseline");
        assert_eq!(baseline.result, "skipped");
        assert_eq!(baseline.baseline_status, "skipped");

        let next = service
            .next(
                &learner,
                &EntityId::parse(session.session_id.clone()).unwrap(),
            )
            .await
            .expect("next step");
        assert_eq!(next.step.as_ref().unwrap().step_id, "orient-1");

        service
            .complete_step(
                &learner,
                &EntityId::parse(session.session_id.clone()).unwrap(),
                "orient-1",
            )
            .await
            .expect("complete orient");
        service
            .complete_step(
                &learner,
                &EntityId::parse(session.session_id.clone()).unwrap(),
                "visual-1",
            )
            .await
            .expect("complete visual");
        service
            .complete_step(
                &learner,
                &EntityId::parse(session.session_id.clone()).unwrap(),
                "explain-1",
            )
            .await
            .expect("complete explain");

        let next = service
            .next(
                &learner,
                &EntityId::parse(session.session_id.clone()).unwrap(),
            )
            .await
            .expect("next check");
        let check = next.step.expect("check step");
        assert_eq!(check.step_id, "check-1");
        assert!(check.question.is_some());
        assert!(!serde_json::to_string(&check).unwrap().contains("1/2\""));
        assert!(
            !serde_json::to_string(&check)
                .unwrap()
                .contains("answer_key")
        );

        let wrong = service
            .submit_response(
                &learner,
                &EntityId::parse(session.session_id.clone()).unwrap(),
                "check-1",
                Some("2/3".to_owned()),
                vec![],
                Some(3),
                "mutation-check-wrong",
            )
            .await
            .expect("wrong answer");
        assert_eq!(wrong.feedback.answer_class, "incorrect");
        assert_eq!(wrong.step.status, "active");
        let after_wrong = service
            .next(
                &learner,
                &EntityId::parse(session.session_id.clone()).unwrap(),
            )
            .await
            .expect("still on check");
        assert_eq!(after_wrong.step.unwrap().step_id, "check-1");

        let correct = service
            .submit_response(
                &learner,
                &EntityId::parse(session.session_id.clone()).unwrap(),
                "check-1",
                Some("1/2".to_owned()),
                vec![],
                None,
                "mutation-check-correct",
            )
            .await
            .expect("correct answer");
        assert_eq!(correct.feedback.answer_class, "correct");
        assert_eq!(correct.step.status, "completed");
        assert_eq!(correct.next_step_id.as_deref(), Some("practice-1"));

        let replay = service
            .submit_response(
                &learner,
                &EntityId::parse(session.session_id.clone()).unwrap(),
                "check-1",
                Some("1/2".to_owned()),
                vec![],
                None,
                "mutation-check-correct",
            )
            .await
            .expect("idempotent replay");
        assert_eq!(replay.response_id, correct.response_id);

        service
            .submit_response(
                &learner,
                &EntityId::parse(session.session_id.clone()).unwrap(),
                "practice-1",
                Some("1/2".to_owned()),
                vec![],
                None,
                "mutation-practice-correct",
            )
            .await
            .expect("practice answer");
        service
            .complete_step(
                &learner,
                &EntityId::parse(session.session_id.clone()).unwrap(),
                "reflect-1",
            )
            .await
            .expect("complete reflect");

        let completed = service
            .complete(
                &learner,
                &EntityId::parse(session.session_id.clone()).unwrap(),
            )
            .await
            .expect("complete lesson");
        assert_eq!(completed.runtime_status, "completed");

        let progress = service.progress(&learner).await.expect("progress");
        assert_eq!(progress.objectives.len(), 1);
        assert_eq!(progress.objectives[0].supporting_evidence, 2);
        assert!(progress.objectives[0].mastery_status.is_none());
    }

    #[tokio::test]
    async fn another_learner_cannot_read_or_mutate_a_session() {
        let (service, _, _, learner, package, version) = service();
        let session = start(&service, &learner, &package, &version).await;
        let other = EntityId::generate();
        assert!(matches!(
            service
                .get(
                    &other,
                    &EntityId::parse(session.session_id.clone()).unwrap()
                )
                .await,
            Err(LearningError::SessionNotFound)
        ));
        assert!(matches!(
            service
                .pause(
                    &other,
                    &EntityId::parse(session.session_id.clone()).unwrap()
                )
                .await,
            Err(LearningError::SessionNotFound)
        ));
    }

    #[tokio::test]
    async fn baseline_is_bounded_and_cannot_be_repeated() {
        let (service, _, _, learner, package, version) = service();
        let session = start(&service, &learner, &package, &version).await;
        let session_id = EntityId::parse(session.session_id.clone()).unwrap();
        let error = service
            .baseline(
                &learner,
                &session_id,
                vec![
                    "01920000-0000-7000-8000-000000000014".to_owned(),
                    "01920000-0000-7000-8000-000000000014".to_owned(),
                    "01920000-0000-7000-8000-000000000014".to_owned(),
                    "01920000-0000-7000-8000-000000000014".to_owned(),
                ],
                false,
            )
            .await
            .expect_err("four questions are rejected");
        assert!(matches!(error, LearningError::Invalid { .. }));

        let baseline = service
            .baseline(
                &learner,
                &session_id,
                vec!["01920000-0000-7000-8000-000000000014".to_owned()],
                false,
            )
            .await
            .expect("baseline accepted");
        assert_eq!(baseline.result, "estimated_start");
        let repeated = service
            .baseline(&learner, &session_id, vec![], true)
            .await
            .expect_err("repeat rejected");
        assert!(matches!(repeated, LearningError::Conflict(_)));
    }
}
