use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use super::{
    DomainError,
    error::{require_max_chars, require_non_empty},
    ids::EntityId,
    provenance::{Confidence, OriginKind, Provenance, ValidationStatus},
    time::validate_rfc3339_utc,
};

/// What a response is being interpreted for. Correctness is only one possible
/// reading of a response; reasoning, misconceptions and execution errors are
/// distinct interpretive claims.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterpretationType {
    AnswerCorrectness,
    ReasoningQuality,
    MisconceptionSignal,
    PrerequisiteGap,
    ExecutionError,
    Forgetting,
    InterpretationDifficulty,
    Other,
}

impl InterpretationType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AnswerCorrectness => "answer_correctness",
            Self::ReasoningQuality => "reasoning_quality",
            Self::MisconceptionSignal => "misconception_signal",
            Self::PrerequisiteGap => "prerequisite_gap",
            Self::ExecutionError => "execution_error",
            Self::Forgetting => "forgetting",
            Self::InterpretationDifficulty => "interpretation_difficulty",
            Self::Other => "other",
        }
    }
}

/// An immutable interpretation of one response. It is not evidence by itself:
/// evidence records cite an interpretation (or a response) and decide how it
/// bears on an objective.
///
/// Corrections are new interpretations with `supersedes_id` set. AI-origin
/// interpretations can be structurally validated and stored, but they cannot be
/// treated as a conclusive conclusion until a human validates them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ResponseInterpretation {
    pub id: EntityId,
    pub response_id: EntityId,
    pub interpretation_type: InterpretationType,
    pub outcome: String,
    pub confidence: Option<Confidence>,
    pub rationale: String,
    pub cited_evidence_ids: Vec<EntityId>,
    pub provenance: Provenance,
    pub validation_status: ValidationStatus,
    pub validation_notes: Option<String>,
    pub supersedes_id: Option<EntityId>,
    pub created_at: String,
}

impl ResponseInterpretation {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: EntityId,
        response_id: EntityId,
        interpretation_type: InterpretationType,
        outcome: impl Into<String>,
        confidence: Option<Confidence>,
        rationale: impl Into<String>,
        cited_evidence_ids: Vec<EntityId>,
        provenance: Provenance,
        validation_status: ValidationStatus,
        validation_notes: Option<String>,
        supersedes_id: Option<EntityId>,
        created_at: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let outcome = outcome.into();
        let rationale = rationale.into();
        let created_at = created_at.into();

        require_non_empty("outcome", &outcome)?;
        require_max_chars("outcome", &outcome, 120)?;
        require_non_empty("rationale", &rationale)?;
        validate_rfc3339_utc(&created_at)?;
        provenance.validate()?;

        if let Some(notes) = &validation_notes {
            require_max_chars("validation_notes", notes, 2_000)?;
        }
        if cited_evidence_ids.len() > 100 {
            return Err(DomainError::Invalid {
                field: "cited_evidence_ids",
                reason: "must contain at most 100 evidence references".to_owned(),
            });
        }
        let unique: HashSet<&EntityId> = cited_evidence_ids.iter().collect();
        if unique.len() != cited_evidence_ids.len() {
            return Err(DomainError::Invalid {
                field: "cited_evidence_ids",
                reason: "duplicate evidence references would overstate the basis".to_owned(),
            });
        }

        // A deterministic validator may conclude on a deterministic output. An
        // AI interpretation becomes conclusive only through human validation.
        if provenance.origin == OriginKind::Ai
            && validation_status.is_conclusive()
            && validation_status != ValidationStatus::HumanValidated
        {
            return Err(DomainError::UnvalidatedAiConclusion);
        }

        Ok(Self {
            id,
            response_id,
            interpretation_type,
            outcome,
            confidence,
            rationale,
            cited_evidence_ids,
            provenance,
            validation_status,
            validation_notes,
            supersedes_id,
            created_at,
        })
    }

    /// Whether this interpretation may be used as a conclusive basis for a
    /// competence, gap or finding. `structurally_validated` is deliberately not
    /// enough.
    pub fn is_conclusive(&self) -> bool {
        self.validation_status.is_conclusive()
    }

    pub fn is_ai_generated(&self) -> bool {
        self.provenance.origin == OriginKind::Ai
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ai_provenance() -> Provenance {
        Provenance::ai(
            "provider-a",
            "model-b",
            "quira.ai.interpretation.v1",
            Some("prompt-v1".to_owned()),
            "2026-10-30T12:00:00Z",
        )
        .expect("AI provenance needs provider and model")
    }

    fn interpretation(
        provenance: Provenance,
        validation_status: ValidationStatus,
    ) -> Result<ResponseInterpretation, DomainError> {
        ResponseInterpretation::new(
            EntityId::generate(),
            EntityId::generate(),
            InterpretationType::ReasoningQuality,
            "The reasoning is partly correct but misses a sign change.",
            Some(Confidence::new(0.6).expect("confidence")),
            "The conclusion follows from the visible working.",
            vec![EntityId::generate()],
            provenance,
            validation_status,
            None,
            None,
            "2026-10-30T12:00:00Z",
        )
    }

    #[test]
    fn structurally_valid_ai_output_is_still_provisional() {
        let record = interpretation(ai_provenance(), ValidationStatus::StructurallyValidated)
            .expect("a provisional AI interpretation may be stored");

        assert!(record.is_ai_generated());
        assert!(!record.is_conclusive());
    }

    #[test]
    fn ai_output_cannot_become_conclusive_without_human_validation() {
        let error = interpretation(
            ai_provenance(),
            ValidationStatus::DeterministicallyValidated,
        )
        .expect_err("deterministic validation must not certify an AI interpretation");
        assert_eq!(error, DomainError::UnvalidatedAiConclusion);

        let validated = interpretation(ai_provenance(), ValidationStatus::HumanValidated)
            .expect("a human may validate an AI interpretation");
        assert!(validated.is_conclusive());
        assert_eq!(validated.provenance.provider.as_deref(), Some("provider-a"));
    }

    #[test]
    fn duplicate_citations_are_rejected() {
        let evidence_id = EntityId::generate();
        let error = ResponseInterpretation::new(
            EntityId::generate(),
            EntityId::generate(),
            InterpretationType::AnswerCorrectness,
            "Correct.",
            None,
            "The answer matches the acceptable answer.",
            vec![evidence_id.clone(), evidence_id],
            Provenance::deterministic("quira.interpretation.v1", "2026-10-30T12:00:00Z"),
            ValidationStatus::DeterministicallyValidated,
            None,
            None,
            "2026-10-30T12:00:00Z",
        )
        .expect_err("duplicate citations must fail");

        assert!(matches!(
            error,
            DomainError::Invalid {
                field: "cited_evidence_ids",
                ..
            }
        ));
    }

    #[test]
    fn a_correction_supersedes_without_rewriting_the_original() {
        let response_id = EntityId::generate();
        let original = ResponseInterpretation::new(
            EntityId::generate(),
            response_id.clone(),
            InterpretationType::AnswerCorrectness,
            "Incorrect.",
            Some(Confidence::new(0.9).expect("confidence")),
            "The first reviewer read the sign incorrectly.",
            Vec::new(),
            Provenance::human("quira.interpretation.v1", "2026-10-30T12:00:00Z"),
            ValidationStatus::HumanValidated,
            None,
            None,
            "2026-10-30T12:00:00Z",
        )
        .expect("original interpretation");

        let correction = ResponseInterpretation::new(
            EntityId::generate(),
            response_id,
            InterpretationType::AnswerCorrectness,
            "Correct.",
            Some(Confidence::new(0.95).expect("confidence")),
            "A second reviewer confirmed the sign convention.",
            Vec::new(),
            Provenance::human("quira.interpretation.v1", "2026-10-30T12:10:00Z"),
            ValidationStatus::HumanValidated,
            Some("Reviewed against the published marking scheme.".to_owned()),
            Some(original.id.clone()),
            "2026-10-30T12:10:00Z",
        )
        .expect("correction interpretation");

        assert_eq!(original.outcome, "Incorrect.");
        assert_eq!(correction.supersedes_id, Some(original.id.clone()));
        assert_ne!(correction.id, original.id);
    }
}
