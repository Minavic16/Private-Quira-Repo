use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::{
    DomainError,
    dimension::MasteryDimension,
    error::{require_max_chars, require_non_empty, require_range},
    ids::EntityId,
    provenance::{Confidence, OriginKind, Provenance, ValidationStatus},
    time::validate_rfc3339_utc,
};

/// The three foundational evidence classifications. A raw response is an
/// observation, not automatically a classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceClassification {
    DemonstratedCompetence,
    IdentifiedGap,
    InsufficientEvidence,
}

impl EvidenceClassification {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DemonstratedCompetence => "demonstrated_competence",
            Self::IdentifiedGap => "identified_gap",
            Self::InsufficientEvidence => "insufficient_evidence",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceDirection {
    Supports,
    Contradicts,
    Inconclusive,
}

impl EvidenceDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Supports => "supports",
            Self::Contradicts => "contradicts",
            Self::Inconclusive => "inconclusive",
        }
    }
}

/// How much investigation stands behind a conclusion. A single observation can
/// never be the basis of a competence or gap classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceBasis {
    SingleObservation,
    MultipleObservations,
    DiagnosticInvestigation,
    HumanReview,
    ImportedVerified,
}

impl EvidenceBasis {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SingleObservation => "single_observation",
            Self::MultipleObservations => "multiple_observations",
            Self::DiagnosticInvestigation => "diagnostic_investigation",
            Self::HumanReview => "human_review",
            Self::ImportedVerified => "imported_verified",
        }
    }
}

/// Structured assessment context. It is deliberately descriptive rather than a
/// score: it lets a later reader understand why two performances differed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceConditions {
    pub timed: Option<bool>,
    pub supervised: Option<bool>,
    pub notes_allowed: Option<bool>,
    pub environment: Option<String>,
    /// Short, stable description of the context in which the observation
    /// occurred, such as `routine_symbolic` or `unfamiliar_word_problem`.
    /// Contexts are kept separate rather than averaged into one performance
    /// figure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_label: Option<String>,
    pub observed_factors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceSpec {
    pub id: EntityId,
    pub learner_id: EntityId,
    pub objective_id: EntityId,
    pub learning_session_id: Option<EntityId>,
    pub response_id: Option<EntityId>,
    pub interpretation_id: Option<EntityId>,
    pub dimension: MasteryDimension,
    pub classification: EvidenceClassification,
    pub direction: EvidenceDirection,
    pub basis: EvidenceBasis,
    pub validation_status: ValidationStatus,
    pub confidence: Option<Confidence>,
    pub conditions: EvidenceConditions,
    pub delay_since_instruction_seconds: Option<i64>,
    pub transfer_context: Option<String>,
    pub rationale: String,
    pub provenance: Provenance,
    pub recorded_at: String,
    pub supersedes_id: Option<EntityId>,
}

/// An immutable interpreted observation. Corrections are new records that point
/// at the record they supersede; historical evidence is never rewritten.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceRecord {
    pub id: EntityId,
    pub learner_id: EntityId,
    pub objective_id: EntityId,
    pub learning_session_id: Option<EntityId>,
    pub response_id: Option<EntityId>,
    pub interpretation_id: Option<EntityId>,
    pub dimension: MasteryDimension,
    pub classification: EvidenceClassification,
    pub direction: EvidenceDirection,
    pub basis: EvidenceBasis,
    pub validation_status: ValidationStatus,
    pub confidence: Option<Confidence>,
    pub conditions: EvidenceConditions,
    pub delay_since_instruction_seconds: Option<i64>,
    pub transfer_context: Option<String>,
    pub rationale: String,
    pub provenance: Provenance,
    pub recorded_at: String,
    pub supersedes_id: Option<EntityId>,
}

impl EvidenceRecord {
    pub fn new(spec: EvidenceSpec) -> Result<Self, DomainError> {
        require_non_empty("rationale", &spec.rationale)?;
        validate_rfc3339_utc(&spec.recorded_at)?;
        spec.provenance.validate()?;
        if let Some(label) = &spec.conditions.context_label {
            require_non_empty("context_label", label)?;
            require_max_chars("context_label", label, 160)?;
        }

        match spec.classification {
            EvidenceClassification::DemonstratedCompetence => {
                if spec.direction != EvidenceDirection::Supports {
                    return Err(DomainError::Invalid {
                        field: "direction",
                        reason: "demonstrated competence must support the objective".to_owned(),
                    });
                }
            }
            EvidenceClassification::IdentifiedGap => {
                if spec.direction != EvidenceDirection::Contradicts {
                    return Err(DomainError::Invalid {
                        field: "direction",
                        reason: "an identified gap must contradict the objective".to_owned(),
                    });
                }
            }
            EvidenceClassification::InsufficientEvidence => {}
        }

        if spec.classification != EvidenceClassification::InsufficientEvidence {
            if spec.basis == EvidenceBasis::SingleObservation {
                return Err(DomainError::Invalid {
                    field: "basis",
                    reason: "a single observation cannot establish competence or a gap".to_owned(),
                });
            }
            if spec.provenance.origin == OriginKind::Ai
                && spec.validation_status != ValidationStatus::HumanValidated
            {
                return Err(DomainError::UnvalidatedAiConclusion);
            }
            if !spec.validation_status.is_conclusive() {
                return Err(DomainError::Invalid {
                    field: "validation_status",
                    reason: "competence and gap conclusions must be validated".to_owned(),
                });
            }
        }

        if spec.response_id.is_none()
            && spec.interpretation_id.is_none()
            && !matches!(
                spec.basis,
                EvidenceBasis::HumanReview | EvidenceBasis::ImportedVerified
            )
        {
            return Err(DomainError::Invalid {
                field: "source",
                reason:
                    "evidence must cite a response, an interpretation, or an explicit review basis"
                        .to_owned(),
            });
        }

        if let Some(delay) = spec.delay_since_instruction_seconds {
            require_range("delay_since_instruction_seconds", delay, 0, i64::MAX)?;
        }
        if spec.dimension == MasteryDimension::Retention
            && spec.delay_since_instruction_seconds.is_none()
        {
            return Err(DomainError::Invalid {
                field: "delay_since_instruction_seconds",
                reason: "retention evidence requires a measured delay".to_owned(),
            });
        }
        if spec.dimension == MasteryDimension::Transfer {
            match spec.transfer_context.as_deref() {
                Some(value) if !value.trim().is_empty() => {}
                _ => {
                    return Err(DomainError::Invalid {
                        field: "transfer_context",
                        reason: "transfer evidence requires a description of the different context"
                            .to_owned(),
                    });
                }
            }
        }

        Ok(Self {
            id: spec.id,
            learner_id: spec.learner_id,
            objective_id: spec.objective_id,
            learning_session_id: spec.learning_session_id,
            response_id: spec.response_id,
            interpretation_id: spec.interpretation_id,
            dimension: spec.dimension,
            classification: spec.classification,
            direction: spec.direction,
            basis: spec.basis,
            validation_status: spec.validation_status,
            confidence: spec.confidence,
            conditions: spec.conditions,
            delay_since_instruction_seconds: spec.delay_since_instruction_seconds,
            transfer_context: spec.transfer_context,
            rationale: spec.rationale,
            provenance: spec.provenance,
            recorded_at: spec.recorded_at,
            supersedes_id: spec.supersedes_id,
        })
    }

    /// Records a single raw observation without converting it into a conclusion.
    /// A correct answer supports the objective; an incorrect answer contradicts
    /// it. Neither establishes competence or a gap on its own.
    #[allow(clippy::too_many_arguments)]
    pub fn from_single_observation(
        id: EntityId,
        learner_id: EntityId,
        objective_id: EntityId,
        learning_session_id: EntityId,
        response_id: EntityId,
        dimension: MasteryDimension,
        correct: bool,
        conditions: EvidenceConditions,
        recorded_at: String,
    ) -> Result<Self, DomainError> {
        let provenance =
            Provenance::deterministic("quira.evidence.observation.v1", recorded_at.clone());
        Self::new(EvidenceSpec {
            id,
            learner_id,
            objective_id,
            learning_session_id: Some(learning_session_id),
            response_id: Some(response_id),
            interpretation_id: None,
            dimension,
            classification: EvidenceClassification::InsufficientEvidence,
            direction: if correct {
                EvidenceDirection::Supports
            } else {
                EvidenceDirection::Contradicts
            },
            basis: EvidenceBasis::SingleObservation,
            validation_status: ValidationStatus::Unvalidated,
            confidence: None,
            conditions,
            delay_since_instruction_seconds: None,
            transfer_context: None,
            rationale: if correct {
                "The response was correct, but one observation is insufficient for a conclusion."
                    .to_owned()
            } else {
                "The response was incorrect, but one observation is insufficient for a conclusion."
                    .to_owned()
            },
            provenance,
            recorded_at,
            supersedes_id: None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObjectiveStanding {
    DemonstratedCompetence,
    IdentifiedGap,
    InsufficientEvidence,
    ConflictingEvidence,
}

impl ObjectiveStanding {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DemonstratedCompetence => "demonstrated_competence",
            Self::IdentifiedGap => "identified_gap",
            Self::InsufficientEvidence => "insufficient_evidence",
            Self::ConflictingEvidence => "conflicting_evidence",
        }
    }

    pub fn is_mastery_claim(self) -> bool {
        matches!(self, Self::DemonstratedCompetence)
    }
}

/// A derived view over evidence. It is not stored as mutable learner state;
/// every reading is reconstructed from immutable records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceSummary {
    pub learner_id: EntityId,
    pub objective_id: EntityId,
    pub standing: ObjectiveStanding,
    pub demonstrated_count: u32,
    pub identified_gap_count: u32,
    pub insufficient_count: u32,
    pub supporting_count: u32,
    pub contradicting_count: u32,
    pub evidence_ids: Vec<EntityId>,
    pub last_recorded_at: Option<String>,
}

impl EvidenceSummary {
    pub fn summarize(
        learner_id: &EntityId,
        objective_id: &EntityId,
        records: &[EvidenceRecord],
    ) -> Self {
        let superseded: HashSet<&str> = records
            .iter()
            .filter_map(|record| record.supersedes_id.as_ref())
            .map(EntityId::as_str)
            .collect();

        let active: Vec<&EvidenceRecord> = records
            .iter()
            .filter(|record| {
                record.learner_id == *learner_id
                    && record.objective_id == *objective_id
                    && !superseded.contains(record.id.as_str())
            })
            .collect();

        let demonstrated_count = active
            .iter()
            .filter(|record| {
                record.classification == EvidenceClassification::DemonstratedCompetence
                    && record.validation_status.is_conclusive()
            })
            .count() as u32;
        let identified_gap_count = active
            .iter()
            .filter(|record| {
                record.classification == EvidenceClassification::IdentifiedGap
                    && record.validation_status.is_conclusive()
            })
            .count() as u32;
        let insufficient_count = active
            .iter()
            .filter(|record| record.classification == EvidenceClassification::InsufficientEvidence)
            .count() as u32;
        let supporting_count = active
            .iter()
            .filter(|record| record.direction == EvidenceDirection::Supports)
            .count() as u32;
        let contradicting_count = active
            .iter()
            .filter(|record| record.direction == EvidenceDirection::Contradicts)
            .count() as u32;

        let standing = if supporting_count > 0 && contradicting_count > 0 {
            ObjectiveStanding::ConflictingEvidence
        } else if demonstrated_count > 0 {
            ObjectiveStanding::DemonstratedCompetence
        } else if identified_gap_count > 0 {
            ObjectiveStanding::IdentifiedGap
        } else {
            ObjectiveStanding::InsufficientEvidence
        };

        let last_recorded_at = active.iter().map(|record| record.recorded_at.clone()).max();

        Self {
            learner_id: learner_id.clone(),
            objective_id: objective_id.clone(),
            standing,
            demonstrated_count,
            identified_gap_count,
            insufficient_count,
            supporting_count,
            contradicting_count,
            evidence_ids: active.iter().map(|record| record.id.clone()).collect(),
            last_recorded_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::provenance::OriginKind;

    fn base_spec() -> EvidenceSpec {
        EvidenceSpec {
            id: EntityId::generate(),
            learner_id: EntityId::generate(),
            objective_id: EntityId::generate(),
            learning_session_id: Some(EntityId::generate()),
            response_id: Some(EntityId::generate()),
            interpretation_id: None,
            dimension: MasteryDimension::ConceptualUnderstanding,
            classification: EvidenceClassification::InsufficientEvidence,
            direction: EvidenceDirection::Inconclusive,
            basis: EvidenceBasis::SingleObservation,
            validation_status: ValidationStatus::Unvalidated,
            confidence: None,
            conditions: EvidenceConditions::default(),
            delay_since_instruction_seconds: None,
            transfer_context: None,
            rationale: "Observed response.".to_owned(),
            provenance: Provenance::human("quira.evidence.v1", "2026-10-30T12:00:00Z"),
            recorded_at: "2026-10-30T12:00:00Z".to_owned(),
            supersedes_id: None,
        }
    }

    #[test]
    fn one_incorrect_answer_is_not_a_gap() {
        let record = EvidenceRecord::from_single_observation(
            EntityId::generate(),
            EntityId::generate(),
            EntityId::generate(),
            EntityId::generate(),
            EntityId::generate(),
            MasteryDimension::ProceduralCompetence,
            false,
            EvidenceConditions::default(),
            "2026-10-30T12:00:00Z".to_owned(),
        )
        .expect("observation should be valid");

        assert_eq!(
            record.classification,
            EvidenceClassification::InsufficientEvidence
        );
        assert_eq!(record.direction, EvidenceDirection::Contradicts);
    }

    #[test]
    fn a_single_observation_cannot_be_classified_as_a_gap() {
        let mut spec = base_spec();
        spec.classification = EvidenceClassification::IdentifiedGap;
        spec.direction = EvidenceDirection::Contradicts;
        spec.basis = EvidenceBasis::SingleObservation;
        spec.validation_status = ValidationStatus::DeterministicallyValidated;

        let error = EvidenceRecord::new(spec).expect_err("single observation gap must fail");
        assert!(matches!(error, DomainError::Invalid { field: "basis", .. }));
    }

    #[test]
    fn one_correct_answer_does_not_establish_demonstrated_competence() {
        let learner_id = EntityId::generate();
        let objective_id = EntityId::generate();
        let record = EvidenceRecord::from_single_observation(
            EntityId::generate(),
            learner_id.clone(),
            objective_id.clone(),
            EntityId::generate(),
            EntityId::generate(),
            MasteryDimension::ConceptualUnderstanding,
            true,
            EvidenceConditions::default(),
            "2026-10-30T12:00:00Z".to_owned(),
        )
        .expect("observation should be valid");

        let summary = EvidenceSummary::summarize(&learner_id, &objective_id, &[record]);
        assert_eq!(summary.standing, ObjectiveStanding::InsufficientEvidence);
        assert_eq!(summary.demonstrated_count, 0);
    }

    #[test]
    fn conflicting_observations_are_preserved_and_flagged() {
        let learner_id = EntityId::generate();
        let objective_id = EntityId::generate();
        let correct = EvidenceRecord::from_single_observation(
            EntityId::generate(),
            learner_id.clone(),
            objective_id.clone(),
            EntityId::generate(),
            EntityId::generate(),
            MasteryDimension::Application,
            true,
            EvidenceConditions::default(),
            "2026-10-30T12:00:00Z".to_owned(),
        )
        .expect("correct observation");
        let incorrect = EvidenceRecord::from_single_observation(
            EntityId::generate(),
            learner_id.clone(),
            objective_id.clone(),
            EntityId::generate(),
            EntityId::generate(),
            MasteryDimension::Application,
            false,
            EvidenceConditions::default(),
            "2026-10-30T13:00:00Z".to_owned(),
        )
        .expect("incorrect observation");

        let summary = EvidenceSummary::summarize(&learner_id, &objective_id, &[correct, incorrect]);
        assert_eq!(summary.standing, ObjectiveStanding::ConflictingEvidence);
        assert_eq!(summary.supporting_count, 1);
        assert_eq!(summary.contradicting_count, 1);
        assert_eq!(summary.evidence_ids.len(), 2);
    }

    #[test]
    fn ai_conclusions_require_human_validation() {
        let mut spec = base_spec();
        spec.classification = EvidenceClassification::DemonstratedCompetence;
        spec.direction = EvidenceDirection::Supports;
        spec.basis = EvidenceBasis::DiagnosticInvestigation;
        spec.validation_status = ValidationStatus::StructurallyValidated;
        spec.provenance = Provenance::ai(
            "provider",
            "model",
            "quira.evidence.interpretation.v1",
            Some("prompt-v1".to_owned()),
            "2026-10-30T12:00:00Z",
        )
        .expect("AI provenance");

        let error = EvidenceRecord::new(spec).expect_err("unvalidated AI conclusion must fail");
        assert_eq!(error, DomainError::UnvalidatedAiConclusion);
    }

    #[test]
    fn retention_and_transfer_require_their_conditions() {
        let mut retention = base_spec();
        retention.dimension = MasteryDimension::Retention;
        let error = EvidenceRecord::new(retention).expect_err("retention needs a delay");
        assert!(matches!(
            error,
            DomainError::Invalid {
                field: "delay_since_instruction_seconds",
                ..
            }
        ));

        let mut transfer = base_spec();
        transfer.dimension = MasteryDimension::Transfer;
        let error = EvidenceRecord::new(transfer).expect_err("transfer needs a context");
        assert!(matches!(
            error,
            DomainError::Invalid {
                field: "transfer_context",
                ..
            }
        ));
    }

    #[test]
    fn provenance_origin_is_explicit() {
        let spec = base_spec();
        assert_eq!(spec.provenance.origin, OriginKind::Human);
    }
}
