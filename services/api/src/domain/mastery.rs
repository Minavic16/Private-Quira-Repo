use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::{
    DomainError,
    error::{require_non_empty, require_range},
    evidence::{EvidenceClassification, EvidenceRecord},
    ids::EntityId,
    time::validate_rfc3339_utc,
};

pub use super::dimension::MasteryDimension;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MasteryCriterion {
    pub objective_id: EntityId,
    pub dimension: MasteryDimension,
    pub criterion: String,
    pub required_evidence_count: u32,
    pub required_distinct_sessions: u32,
    pub minimum_delay_seconds: Option<i64>,
    pub requires_transfer_context: bool,
    pub policy_version: String,
}

impl MasteryCriterion {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        objective_id: EntityId,
        dimension: MasteryDimension,
        criterion: impl Into<String>,
        required_evidence_count: u32,
        required_distinct_sessions: u32,
        minimum_delay_seconds: Option<i64>,
        requires_transfer_context: bool,
        policy_version: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let criterion = criterion.into();
        let policy_version = policy_version.into();
        require_non_empty("criterion", &criterion)?;
        require_non_empty("policy_version", &policy_version)?;
        require_range("required_evidence_count", required_evidence_count, 1, 100)?;
        require_range(
            "required_distinct_sessions",
            required_distinct_sessions,
            1,
            100,
        )?;
        if required_distinct_sessions > required_evidence_count {
            return Err(DomainError::Invalid {
                field: "required_distinct_sessions",
                reason: "cannot exceed the required evidence count".to_owned(),
            });
        }
        if dimension == MasteryDimension::Retention {
            match minimum_delay_seconds {
                Some(delay) if delay > 0 => {}
                _ => {
                    return Err(DomainError::Invalid {
                        field: "minimum_delay_seconds",
                        reason: "retention criteria require a positive minimum delay".to_owned(),
                    });
                }
            }
        }
        if dimension == MasteryDimension::Transfer && !requires_transfer_context {
            return Err(DomainError::Invalid {
                field: "requires_transfer_context",
                reason: "transfer criteria must require a different context".to_owned(),
            });
        }

        Ok(Self {
            objective_id,
            dimension,
            criterion,
            required_evidence_count,
            required_distinct_sessions,
            minimum_delay_seconds,
            requires_transfer_context,
            policy_version,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MasteryStatus {
    Mastered,
    NotMastered,
    InsufficientEvidence,
    ConflictingEvidence,
}

impl MasteryStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mastered => "mastered",
            Self::NotMastered => "not_mastered",
            Self::InsufficientEvidence => "insufficient_evidence",
            Self::ConflictingEvidence => "conflicting_evidence",
        }
    }

    pub fn is_mastered(self) -> bool {
        self == Self::Mastered
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DimensionEvaluationStatus {
    Met,
    NotMet,
    InsufficientEvidence,
    ConflictingEvidence,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MasteryDimensionEvaluation {
    pub dimension: MasteryDimension,
    pub status: DimensionEvaluationStatus,
    pub evidence_count: u32,
    pub distinct_session_count: u32,
    pub rationale: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MasteryEvaluation {
    pub id: EntityId,
    pub learner_id: EntityId,
    pub objective_id: EntityId,
    pub status: MasteryStatus,
    pub rationale: String,
    pub policy_version: String,
    pub evaluated_at: String,
    pub dimension_evaluations: Vec<MasteryDimensionEvaluation>,
    pub evidence_ids: Vec<EntityId>,
}

impl MasteryEvaluation {
    /// Evaluates an objective from immutable evidence and explicit criteria.
    ///
    /// A mastery claim requires at least two independent validated evidence
    /// records across at least two sessions, even when an individual criterion
    /// asks for only one. This is a deliberate educational invariant: one
    /// correct answer can never produce mastery.
    #[allow(clippy::too_many_arguments)]
    pub fn evaluate(
        id: EntityId,
        learner_id: EntityId,
        objective_id: EntityId,
        criteria: &[MasteryCriterion],
        evidence: &[EvidenceRecord],
        policy_version: impl Into<String>,
        evaluated_at: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let policy_version = policy_version.into();
        let evaluated_at = evaluated_at.into();
        require_non_empty("policy_version", &policy_version)?;
        validate_rfc3339_utc(&evaluated_at)?;

        if criteria.is_empty() {
            return Ok(Self {
                id,
                learner_id,
                objective_id,
                status: MasteryStatus::InsufficientEvidence,
                rationale: "No mastery criteria are defined for this objective.".to_owned(),
                policy_version,
                evaluated_at,
                dimension_evaluations: Vec::new(),
                evidence_ids: Vec::new(),
            });
        }

        if criteria
            .iter()
            .any(|criterion| criterion.objective_id != objective_id)
        {
            return Err(DomainError::Invalid {
                field: "criteria",
                reason: "every criterion must belong to the evaluated objective".to_owned(),
            });
        }

        let superseded: HashSet<&str> = evidence
            .iter()
            .filter_map(|record| record.supersedes_id.as_ref())
            .map(EntityId::as_str)
            .collect();
        let active: Vec<&EvidenceRecord> = evidence
            .iter()
            .filter(|record| {
                record.learner_id == learner_id
                    && record.objective_id == objective_id
                    && !superseded.contains(record.id.as_str())
                    && record.validation_status.is_conclusive()
            })
            .collect();

        let mut dimensions = Vec::with_capacity(criteria.len());
        let mut all_met = true;
        let mut any_conflict = false;
        let mut any_insufficient = false;
        let mut used_evidence: HashSet<EntityId> = HashSet::new();
        let mut all_supporting_sessions: HashSet<EntityId> = HashSet::new();
        let mut total_supporting = 0_u32;

        for criterion in criteria {
            let dimension_evidence: Vec<&EvidenceRecord> = active
                .iter()
                .copied()
                .filter(|record| record.dimension == criterion.dimension)
                .collect();

            let supporting: Vec<&EvidenceRecord> = dimension_evidence
                .iter()
                .copied()
                .filter(|record| {
                    record.classification == EvidenceClassification::DemonstratedCompetence
                })
                .filter(|record| {
                    if criterion.dimension == MasteryDimension::Retention {
                        record.delay_since_instruction_seconds.unwrap_or(-1)
                            >= criterion.minimum_delay_seconds.unwrap_or(0)
                    } else {
                        true
                    }
                })
                .filter(|record| {
                    !criterion.requires_transfer_context || record.transfer_context.is_some()
                })
                .collect();
            let contradicting: Vec<&EvidenceRecord> = dimension_evidence
                .iter()
                .copied()
                .filter(|record| record.classification == EvidenceClassification::IdentifiedGap)
                .collect();

            let distinct_sessions: HashSet<EntityId> = supporting
                .iter()
                .filter_map(|record| record.learning_session_id.clone())
                .collect();

            let status = if !supporting.is_empty() && !contradicting.is_empty() {
                any_conflict = true;
                DimensionEvaluationStatus::ConflictingEvidence
            } else if supporting.len() as u32 >= criterion.required_evidence_count
                && distinct_sessions.len() as u32 >= criterion.required_distinct_sessions
            {
                DimensionEvaluationStatus::Met
            } else if !contradicting.is_empty() && supporting.is_empty() {
                DimensionEvaluationStatus::NotMet
            } else {
                any_insufficient = true;
                DimensionEvaluationStatus::InsufficientEvidence
            };

            if status != DimensionEvaluationStatus::Met {
                all_met = false;
            }
            if status == DimensionEvaluationStatus::InsufficientEvidence {
                any_insufficient = true;
            }
            if status == DimensionEvaluationStatus::ConflictingEvidence {
                any_conflict = true;
            }

            for record in &supporting {
                used_evidence.insert(record.id.clone());
                if let Some(session_id) = &record.learning_session_id {
                    all_supporting_sessions.insert(session_id.clone());
                }
            }
            for record in &contradicting {
                used_evidence.insert(record.id.clone());
            }
            total_supporting += supporting.len() as u32;

            let rationale = match status {
                DimensionEvaluationStatus::Met => format!(
                    "{} supporting observations across {} distinct sessions.",
                    supporting.len(),
                    distinct_sessions.len()
                ),
                DimensionEvaluationStatus::NotMet => {
                    "Validated evidence contradicts this dimension.".to_owned()
                }
                DimensionEvaluationStatus::InsufficientEvidence => {
                    "The available evidence does not yet satisfy the criterion.".to_owned()
                }
                DimensionEvaluationStatus::ConflictingEvidence => {
                    "Supporting and contradicting evidence coexist; investigate before concluding."
                        .to_owned()
                }
            };

            dimensions.push(MasteryDimensionEvaluation {
                dimension: criterion.dimension,
                status,
                evidence_count: supporting.len() as u32,
                distinct_session_count: distinct_sessions.len() as u32,
                rationale,
            });
        }

        let status = if any_conflict {
            MasteryStatus::ConflictingEvidence
        } else if all_met {
            if total_supporting < 2 || all_supporting_sessions.len() < 2 {
                MasteryStatus::InsufficientEvidence
            } else {
                MasteryStatus::Mastered
            }
        } else if any_insufficient {
            MasteryStatus::InsufficientEvidence
        } else {
            MasteryStatus::NotMastered
        };

        let rationale = match status {
            MasteryStatus::Mastered => {
                "All required dimensions are supported by at least two independent validated observations."
                    .to_owned()
            }
            MasteryStatus::NotMastered => {
                "The evidence is sufficient to conclude that the objective is not yet met."
                    .to_owned()
            }
            MasteryStatus::InsufficientEvidence => {
                "The evidence is insufficient to make a mastery claim.".to_owned()
            }
            MasteryStatus::ConflictingEvidence => {
                "Conflicting evidence must be investigated before a mastery decision.".to_owned()
            }
        };

        Ok(Self {
            id,
            learner_id,
            objective_id,
            status,
            rationale,
            policy_version,
            evaluated_at,
            dimension_evaluations: dimensions,
            evidence_ids: used_evidence.into_iter().collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        evidence::{EvidenceBasis, EvidenceConditions, EvidenceDirection, EvidenceSpec},
        provenance::{Provenance, ValidationStatus},
    };

    fn criterion(objective_id: &EntityId, dimension: MasteryDimension) -> MasteryCriterion {
        MasteryCriterion::new(
            objective_id.clone(),
            dimension,
            "Two independent demonstrations.",
            2,
            2,
            None,
            false,
            "mastery-policy-v1",
        )
        .expect("criterion should be valid")
    }

    #[allow(clippy::too_many_arguments)]
    fn evidence(
        learner_id: &EntityId,
        objective_id: &EntityId,
        session_id: &EntityId,
        dimension: MasteryDimension,
        classification: EvidenceClassification,
        direction: EvidenceDirection,
        delay: Option<i64>,
        transfer_context: Option<String>,
    ) -> EvidenceRecord {
        EvidenceRecord::new(EvidenceSpec {
            id: EntityId::generate(),
            learner_id: learner_id.clone(),
            objective_id: objective_id.clone(),
            learning_session_id: Some(session_id.clone()),
            response_id: Some(EntityId::generate()),
            interpretation_id: None,
            dimension,
            classification,
            direction,
            basis: EvidenceBasis::MultipleObservations,
            validation_status: ValidationStatus::DeterministicallyValidated,
            confidence: None,
            conditions: EvidenceConditions::default(),
            delay_since_instruction_seconds: delay,
            transfer_context,
            rationale: "Validated observation.".to_owned(),
            provenance: Provenance::deterministic("quira.evidence.v1", "2026-10-30T12:00:00Z"),
            recorded_at: "2026-10-30T12:00:00Z".to_owned(),
            supersedes_id: None,
        })
        .expect("evidence should be valid")
    }

    #[test]
    fn one_correct_answer_cannot_award_mastery_even_if_criterion_says_one() {
        let learner_id = EntityId::generate();
        let objective_id = EntityId::generate();
        let session_id = EntityId::generate();
        let criterion = MasteryCriterion::new(
            objective_id.clone(),
            MasteryDimension::ConceptualUnderstanding,
            "One observation.",
            1,
            1,
            None,
            false,
            "mastery-policy-v1",
        )
        .expect("criterion");
        let record = evidence(
            &learner_id,
            &objective_id,
            &session_id,
            MasteryDimension::ConceptualUnderstanding,
            EvidenceClassification::DemonstratedCompetence,
            EvidenceDirection::Supports,
            None,
            None,
        );

        let evaluation = MasteryEvaluation::evaluate(
            EntityId::generate(),
            learner_id,
            objective_id,
            &[criterion],
            &[record],
            "mastery-policy-v1",
            "2026-10-30T13:00:00Z",
        )
        .expect("evaluation should run");

        assert_eq!(evaluation.status, MasteryStatus::InsufficientEvidence);
        assert!(!evaluation.status.is_mastered());
    }

    #[test]
    fn two_independent_observations_can_support_mastery() {
        let learner_id = EntityId::generate();
        let objective_id = EntityId::generate();
        let criterion = criterion(&objective_id, MasteryDimension::ConceptualUnderstanding);
        let first = evidence(
            &learner_id,
            &objective_id,
            &EntityId::generate(),
            MasteryDimension::ConceptualUnderstanding,
            EvidenceClassification::DemonstratedCompetence,
            EvidenceDirection::Supports,
            None,
            None,
        );
        let second = evidence(
            &learner_id,
            &objective_id,
            &EntityId::generate(),
            MasteryDimension::ConceptualUnderstanding,
            EvidenceClassification::DemonstratedCompetence,
            EvidenceDirection::Supports,
            None,
            None,
        );

        let evaluation = MasteryEvaluation::evaluate(
            EntityId::generate(),
            learner_id,
            objective_id,
            &[criterion],
            &[first, second],
            "mastery-policy-v1",
            "2026-10-30T13:00:00Z",
        )
        .expect("evaluation should run");

        assert_eq!(evaluation.status, MasteryStatus::Mastered);
        assert_eq!(
            evaluation.dimension_evaluations[0].status,
            DimensionEvaluationStatus::Met
        );
    }

    #[test]
    fn conflict_blocks_mastery() {
        let learner_id = EntityId::generate();
        let objective_id = EntityId::generate();
        let criterion = criterion(&objective_id, MasteryDimension::Application);
        let supporting = evidence(
            &learner_id,
            &objective_id,
            &EntityId::generate(),
            MasteryDimension::Application,
            EvidenceClassification::DemonstratedCompetence,
            EvidenceDirection::Supports,
            None,
            None,
        );
        let contradicting = evidence(
            &learner_id,
            &objective_id,
            &EntityId::generate(),
            MasteryDimension::Application,
            EvidenceClassification::IdentifiedGap,
            EvidenceDirection::Contradicts,
            None,
            None,
        );

        let evaluation = MasteryEvaluation::evaluate(
            EntityId::generate(),
            learner_id,
            objective_id,
            &[criterion],
            &[supporting, contradicting],
            "mastery-policy-v1",
            "2026-10-30T13:00:00Z",
        )
        .expect("evaluation should run");

        assert_eq!(evaluation.status, MasteryStatus::ConflictingEvidence);
    }

    #[test]
    fn an_objective_without_criteria_is_not_mastered() {
        let evaluation = MasteryEvaluation::evaluate(
            EntityId::generate(),
            EntityId::generate(),
            EntityId::generate(),
            &[],
            &[],
            "mastery-policy-v1",
            "2026-10-30T13:00:00Z",
        )
        .expect("evaluation should run");

        assert_eq!(evaluation.status, MasteryStatus::InsufficientEvidence);
        assert!(evaluation.dimension_evaluations.is_empty());
    }

    #[test]
    fn retention_requires_a_measured_delay() {
        let objective_id = EntityId::generate();
        let criterion = MasteryCriterion::new(
            objective_id,
            MasteryDimension::Retention,
            "Retain after a week.",
            2,
            2,
            Some(7 * 24 * 60 * 60),
            false,
            "mastery-policy-v1",
        )
        .expect("retention criterion");

        assert_eq!(criterion.dimension, MasteryDimension::Retention);
    }

    #[test]
    fn transfer_requires_a_context() {
        let objective_id = EntityId::generate();
        let criterion = MasteryCriterion::new(
            objective_id,
            MasteryDimension::Transfer,
            "Apply in a new representation.",
            2,
            2,
            None,
            true,
            "mastery-policy-v1",
        )
        .expect("transfer criterion");

        assert!(criterion.requires_transfer_context);
    }
}
