use serde::{Deserialize, Serialize};

use super::{
    DomainError,
    curriculum::CognitiveDemand,
    dimension::MasteryDimension,
    error::{require_max_chars, require_non_empty, require_range},
    ids::EntityId,
    time::validate_rfc3339_utc,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssessmentPurpose {
    Diagnostic,
    Formative,
    Summative,
    Retention,
    Transfer,
}

impl AssessmentPurpose {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Diagnostic => "diagnostic",
            Self::Formative => "formative",
            Self::Summative => "summative",
            Self::Retention => "retention",
            Self::Transfer => "transfer",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionType {
    SingleChoice,
    MultipleChoice,
    ShortAnswer,
    ExtendedResponse,
    Numeric,
    Other,
}

impl QuestionType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SingleChoice => "single_choice",
            Self::MultipleChoice => "multiple_choice",
            Self::ShortAnswer => "short_answer",
            Self::ExtendedResponse => "extended_response",
            Self::Numeric => "numeric",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionStatus {
    Draft,
    InReview,
    Published,
    Retired,
}

impl QuestionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::InReview => "in_review",
            Self::Published => "published",
            Self::Retired => "retired",
        }
    }
}

/// A structured acceptable answer. Rubrics are for constructed responses;
/// exact and numeric forms are for deterministic grading. All forms remain
/// visible to a future AI interpreter as evidence of the intended answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AcceptableAnswer {
    Exact { value: String },
    OneOf { values: Vec<String> },
    Numeric { value: f64, tolerance: f64 },
    Rubric { description: String },
}

impl AcceptableAnswer {
    fn validate(&self) -> Result<(), DomainError> {
        match self {
            Self::Exact { value } => require_non_empty("acceptable_answer", value),
            Self::OneOf { values } => {
                if values.is_empty() {
                    return Err(DomainError::Required {
                        field: "acceptable_answers",
                    });
                }
                for value in values {
                    require_non_empty("acceptable_answer", value)?;
                }
                Ok(())
            }
            Self::Numeric { value, tolerance } => {
                if !value.is_finite() || !tolerance.is_finite() || *tolerance < 0.0 {
                    return Err(DomainError::Invalid {
                        field: "acceptable_answer",
                        reason:
                            "numeric answers require finite values and a non-negative tolerance"
                                .to_owned(),
                    });
                }
                Ok(())
            }
            Self::Rubric { description } => require_non_empty("acceptable_answer", description),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssessmentCriterion {
    pub dimension: MasteryDimension,
    pub criterion: String,
    pub required: bool,
    pub display_order: i32,
}

impl AssessmentCriterion {
    pub fn new(
        dimension: MasteryDimension,
        criterion: impl Into<String>,
        required: bool,
        display_order: i32,
    ) -> Result<Self, DomainError> {
        let criterion = criterion.into();
        require_non_empty("criterion", &criterion)?;
        require_max_chars("criterion", &criterion, 2_000)?;
        require_range("display_order", display_order, 0, 1_000_000)?;
        Ok(Self {
            dimension,
            criterion,
            required,
            display_order,
        })
    }
}

/// A published, immutable question version. Historical responses always point
/// at the exact version that was presented, even after the question changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuestionVersion {
    pub id: EntityId,
    pub question_id: EntityId,
    pub objective_id: EntityId,
    pub version_number: u32,
    pub stem: String,
    pub question_type: QuestionType,
    pub assessment_purpose: AssessmentPurpose,
    pub expected_evidence: String,
    pub criteria: Vec<AssessmentCriterion>,
    pub acceptable_answers: Vec<AcceptableAnswer>,
    pub cognitive_demand: CognitiveDemand,
    pub task_complexity: u8,
    pub complexity_rationale: String,
    pub published_at: String,
    pub content_hash: String,
    pub supersedes_version_id: Option<EntityId>,
}

impl QuestionVersion {
    #[allow(clippy::too_many_arguments)]
    pub fn publish(
        id: EntityId,
        question_id: EntityId,
        objective_id: EntityId,
        version_number: u32,
        stem: impl Into<String>,
        question_type: QuestionType,
        assessment_purpose: AssessmentPurpose,
        expected_evidence: impl Into<String>,
        criteria: Vec<AssessmentCriterion>,
        acceptable_answers: Vec<AcceptableAnswer>,
        cognitive_demand: CognitiveDemand,
        task_complexity: u8,
        complexity_rationale: impl Into<String>,
        published_at: impl Into<String>,
        content_hash: impl Into<String>,
        supersedes_version_id: Option<EntityId>,
    ) -> Result<Self, DomainError> {
        let stem = stem.into();
        let expected_evidence = expected_evidence.into();
        let complexity_rationale = complexity_rationale.into();
        let published_at = published_at.into();
        let content_hash = content_hash.into();

        require_non_empty("stem", &stem)?;
        require_non_empty("expected_evidence", &expected_evidence)?;
        require_non_empty("complexity_rationale", &complexity_rationale)?;
        require_range("version_number", version_number, 1, 1_000_000)?;
        require_range("task_complexity", task_complexity, 1, 5)?;
        validate_rfc3339_utc(&published_at)?;
        if content_hash.len() != 64
            || !content_hash
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        {
            return Err(DomainError::Invalid {
                field: "content_hash",
                reason: "expected a lowercase SHA-256 hex digest".to_owned(),
            });
        }
        if criteria.is_empty() || !criteria.iter().any(|criterion| criterion.required) {
            return Err(DomainError::Required { field: "criteria" });
        }
        if acceptable_answers.is_empty() {
            return Err(DomainError::Required {
                field: "acceptable_answers",
            });
        }
        for answer in &acceptable_answers {
            answer.validate()?;
        }
        let mut orders: Vec<i32> = criteria
            .iter()
            .map(|criterion| criterion.display_order)
            .collect();
        orders.sort_unstable();
        orders.dedup();
        if orders.len() != criteria.len() {
            return Err(DomainError::Invalid {
                field: "criteria",
                reason: "display_order values must be unique".to_owned(),
            });
        }

        Ok(Self {
            id,
            question_id,
            objective_id,
            version_number,
            stem,
            question_type,
            assessment_purpose,
            expected_evidence,
            criteria,
            acceptable_answers,
            cognitive_demand,
            task_complexity,
            complexity_rationale,
            published_at,
            content_hash,
            supersedes_version_id,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub id: EntityId,
    pub objective_id: EntityId,
    pub question_key: String,
    pub status: QuestionStatus,
    pub published_version_id: Option<EntityId>,
}

impl Question {
    pub fn new(
        id: EntityId,
        objective_id: EntityId,
        question_key: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let question_key = question_key.into();
        require_non_empty("question_key", &question_key)?;
        require_max_chars("question_key", &question_key, 160)?;
        Ok(Self {
            id,
            objective_id,
            question_key,
            status: QuestionStatus::Draft,
            published_version_id: None,
        })
    }

    pub fn submit_for_review(&mut self) -> Result<(), DomainError> {
        self.transition(QuestionStatus::InReview)
    }

    pub fn publish(&mut self, version_id: EntityId) -> Result<(), DomainError> {
        self.transition(QuestionStatus::Published)?;
        self.published_version_id = Some(version_id);
        Ok(())
    }

    pub fn retire(&mut self) -> Result<(), DomainError> {
        self.transition(QuestionStatus::Retired)
    }

    /// Reopens a published question so a new version can supersede the current
    /// one. Historical responses keep pointing at the version they were given.
    pub fn revise(&mut self) -> Result<(), DomainError> {
        self.transition(QuestionStatus::InReview)
    }

    fn transition(&mut self, next: QuestionStatus) -> Result<(), DomainError> {
        let allowed = matches!(
            (self.status, next),
            (QuestionStatus::Draft, QuestionStatus::InReview)
                | (QuestionStatus::InReview, QuestionStatus::Published)
                | (QuestionStatus::Published, QuestionStatus::InReview)
                | (QuestionStatus::Published, QuestionStatus::Retired)
                | (QuestionStatus::InReview, QuestionStatus::Retired)
        );
        if !allowed {
            return Err(DomainError::InvalidTransition {
                entity: "question",
                from: self.status.as_str().to_owned(),
                to: next.as_str().to_owned(),
            });
        }
        self.status = next;
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssessmentConditions {
    pub timed: bool,
    pub time_limit_seconds: Option<u32>,
    pub supervised: bool,
    pub notes_allowed: bool,
    pub environment_notes: Option<String>,
}

impl AssessmentConditions {
    pub fn new(
        timed: bool,
        time_limit_seconds: Option<u32>,
        supervised: bool,
        notes_allowed: bool,
        environment_notes: Option<String>,
    ) -> Result<Self, DomainError> {
        if timed {
            match time_limit_seconds {
                Some(limit) if limit > 0 => {}
                _ => {
                    return Err(DomainError::Invalid {
                        field: "time_limit_seconds",
                        reason: "a timed assessment requires a positive time limit".to_owned(),
                    });
                }
            }
        }
        Ok(Self {
            timed,
            time_limit_seconds,
            supervised,
            notes_allowed,
            environment_notes,
        })
    }
}

/// Assessment-specific extension of a learning session. The learning session
/// owns the lifecycle; this record owns the assessment conditions and purpose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssessmentSession {
    pub id: EntityId,
    pub learning_session_id: EntityId,
    pub purpose: AssessmentPurpose,
    pub conditions: AssessmentConditions,
    pub scheduled_for: Option<String>,
    pub completed_at: Option<String>,
    pub delay_since_instruction_seconds: Option<i64>,
    pub transfer_context: Option<String>,
}

impl AssessmentSession {
    pub fn new(
        id: EntityId,
        learning_session_id: EntityId,
        purpose: AssessmentPurpose,
        conditions: AssessmentConditions,
        scheduled_for: Option<String>,
        delay_since_instruction_seconds: Option<i64>,
        transfer_context: Option<String>,
    ) -> Result<Self, DomainError> {
        if let Some(value) = &scheduled_for {
            validate_rfc3339_utc(value)?;
        }
        if purpose == AssessmentPurpose::Retention
            && delay_since_instruction_seconds.unwrap_or(0) <= 0
        {
            return Err(DomainError::Invalid {
                field: "delay_since_instruction_seconds",
                reason: "retention assessments require a positive measured delay".to_owned(),
            });
        }
        if purpose == AssessmentPurpose::Transfer
            && transfer_context.as_deref().unwrap_or("").trim().is_empty()
        {
            return Err(DomainError::Invalid {
                field: "transfer_context",
                reason: "transfer assessments require a different context".to_owned(),
            });
        }
        Ok(Self {
            id,
            learning_session_id,
            purpose,
            conditions,
            scheduled_for,
            completed_at: None,
            delay_since_instruction_seconds,
            transfer_context,
        })
    }

    pub fn complete(&mut self, completed_at: impl Into<String>) -> Result<(), DomainError> {
        if self.completed_at.is_some() {
            return Err(DomainError::InvalidTransition {
                entity: "assessment_session",
                from: "completed".to_owned(),
                to: "completed".to_owned(),
            });
        }
        let completed_at = completed_at.into();
        validate_rfc3339_utc(&completed_at)?;
        self.completed_at = Some(completed_at);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::curriculum::CognitiveDemand;

    fn criteria() -> Vec<AssessmentCriterion> {
        vec![
            AssessmentCriterion::new(
                MasteryDimension::ConceptualUnderstanding,
                "Explains why the method works.",
                true,
                1,
            )
            .expect("criterion"),
        ]
    }

    fn answers() -> Vec<AcceptableAnswer> {
        vec![AcceptableAnswer::OneOf {
            values: vec!["x = 2".to_owned(), "x = 3".to_owned()],
        }]
    }

    fn version() -> QuestionVersion {
        QuestionVersion::publish(
            EntityId::generate(),
            EntityId::generate(),
            EntityId::generate(),
            1,
            "Solve x^2 - 5x + 6 = 0.",
            QuestionType::ShortAnswer,
            AssessmentPurpose::Formative,
            "Evidence of conceptual understanding.",
            criteria(),
            answers(),
            CognitiveDemand::Apply,
            3,
            "Requires factoring and interpreting both roots.",
            "2026-10-30T12:00:00Z",
            "a".repeat(64),
            None,
        )
        .expect("version should be valid")
    }

    #[test]
    fn a_question_version_requires_criteria_and_answers() {
        let error = QuestionVersion::publish(
            EntityId::generate(),
            EntityId::generate(),
            EntityId::generate(),
            1,
            "Solve.",
            QuestionType::ShortAnswer,
            AssessmentPurpose::Formative,
            "Evidence.",
            vec![],
            vec![],
            CognitiveDemand::Apply,
            2,
            "Simple task.",
            "2026-10-30T12:00:00Z",
            "a".repeat(64),
            None,
        )
        .expect_err("missing criteria and answers must fail");

        assert!(matches!(error, DomainError::Required { field: "criteria" }));
    }

    #[test]
    fn acceptable_answer_variations_are_preserved() {
        let version = version();
        assert_eq!(version.acceptable_answers.len(), 1);
        assert!(matches!(
            version.acceptable_answers[0],
            AcceptableAnswer::OneOf { .. }
        ));
    }

    #[test]
    fn cognitive_demand_and_task_complexity_are_separate() {
        let version = version();
        assert_eq!(version.cognitive_demand, CognitiveDemand::Apply);
        assert_eq!(version.task_complexity, 3);
    }

    #[test]
    fn question_publication_lifecycle_is_explicit() {
        let question_id = EntityId::generate();
        let version_id = EntityId::generate();
        let mut question = Question::new(question_id, EntityId::generate(), "quadratic-roots-1")
            .expect("question");

        assert!(question.publish(version_id.clone()).is_err());
        question.submit_for_review().expect("review");
        question.publish(version_id.clone()).expect("publish");
        assert_eq!(question.status, QuestionStatus::Published);
        assert_eq!(question.published_version_id, Some(version_id));
        question.retire().expect("retire");
        assert_eq!(question.status, QuestionStatus::Retired);
    }

    #[test]
    fn retention_and_transfer_assessments_require_conditions() {
        assert!(AssessmentConditions::new(true, None, false, false, None).is_err());

        let error = AssessmentSession::new(
            EntityId::generate(),
            EntityId::generate(),
            AssessmentPurpose::Retention,
            AssessmentConditions::default(),
            None,
            None,
            None,
        )
        .expect_err("retention without delay must fail");
        assert!(matches!(
            error,
            DomainError::Invalid {
                field: "delay_since_instruction_seconds",
                ..
            }
        ));

        let error = AssessmentSession::new(
            EntityId::generate(),
            EntityId::generate(),
            AssessmentPurpose::Transfer,
            AssessmentConditions::default(),
            None,
            None,
            None,
        )
        .expect_err("transfer without context must fail");
        assert!(matches!(
            error,
            DomainError::Invalid {
                field: "transfer_context",
                ..
            }
        ));
    }
}
