use serde::{Deserialize, Serialize};

use super::{
    DomainError,
    error::{require_max_chars, require_non_empty},
    evidence::EvidenceRecord,
    ids::EntityId,
    provenance::{Confidence, OriginKind, Provenance, ValidationStatus},
    time::validate_rfc3339_utc,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HypothesisStatus {
    Proposed,
    UnderInvestigation,
    Supported,
    Rejected,
    Inconclusive,
}

impl HypothesisStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::UnderInvestigation => "under_investigation",
            Self::Supported => "supported",
            Self::Rejected => "rejected",
            Self::Inconclusive => "inconclusive",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Supported | Self::Rejected | Self::Inconclusive)
    }
}

/// A possible explanation for a pattern of performance. A hypothesis is not a
/// confirmed finding, and AI-generated hypotheses remain explicitly uncertain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MisconceptionHypothesis {
    pub id: EntityId,
    pub learner_id: EntityId,
    pub objective_id: EntityId,
    pub misconception_id: Option<EntityId>,
    pub label: String,
    pub status: HypothesisStatus,
    pub confidence: Option<Confidence>,
    pub rationale: String,
    pub source_interpretation_id: Option<EntityId>,
    pub provenance: Provenance,
    pub created_at: String,
    pub updated_at: String,
    pub resolved_at: Option<String>,
    pub supersedes_id: Option<EntityId>,
}

impl MisconceptionHypothesis {
    #[allow(clippy::too_many_arguments)]
    pub fn propose(
        id: EntityId,
        learner_id: EntityId,
        objective_id: EntityId,
        misconception_id: Option<EntityId>,
        label: impl Into<String>,
        confidence: Option<Confidence>,
        rationale: impl Into<String>,
        source_interpretation_id: Option<EntityId>,
        provenance: Provenance,
        created_at: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let label = label.into();
        let rationale = rationale.into();
        let created_at = created_at.into();
        require_non_empty("label", &label)?;
        require_non_empty("rationale", &rationale)?;
        require_max_chars("label", &label, 240)?;
        provenance.validate()?;
        validate_rfc3339_utc(&created_at)?;
        if provenance.origin == OriginKind::Ai && confidence.is_none() {
            return Err(DomainError::Invalid {
                field: "confidence",
                reason: "an AI-generated hypothesis must state its uncertainty".to_owned(),
            });
        }
        Ok(Self {
            id,
            learner_id,
            objective_id,
            misconception_id,
            label,
            status: HypothesisStatus::Proposed,
            confidence,
            rationale,
            source_interpretation_id,
            provenance,
            created_at: created_at.clone(),
            updated_at: created_at,
            resolved_at: None,
            supersedes_id: None,
        })
    }

    pub fn transition(
        &mut self,
        next: HypothesisStatus,
        reason: impl Into<String>,
        at: impl Into<String>,
    ) -> Result<(), DomainError> {
        let reason = reason.into();
        let at = at.into();
        require_non_empty("transition_reason", &reason)?;
        validate_rfc3339_utc(&at)?;
        let allowed = matches!(
            (self.status, next),
            (
                HypothesisStatus::Proposed,
                HypothesisStatus::UnderInvestigation
            ) | (HypothesisStatus::Proposed, HypothesisStatus::Rejected)
                | (HypothesisStatus::Proposed, HypothesisStatus::Inconclusive)
                | (
                    HypothesisStatus::UnderInvestigation,
                    HypothesisStatus::Supported
                )
                | (
                    HypothesisStatus::UnderInvestigation,
                    HypothesisStatus::Rejected
                )
                | (
                    HypothesisStatus::UnderInvestigation,
                    HypothesisStatus::Inconclusive
                )
                | (
                    HypothesisStatus::Supported,
                    HypothesisStatus::UnderInvestigation
                )
                | (
                    HypothesisStatus::Rejected,
                    HypothesisStatus::UnderInvestigation
                )
                | (
                    HypothesisStatus::Inconclusive,
                    HypothesisStatus::UnderInvestigation
                )
        );
        if !allowed {
            return Err(DomainError::InvalidTransition {
                entity: "misconception_hypothesis",
                from: self.status.as_str().to_owned(),
                to: next.as_str().to_owned(),
            });
        }
        self.status = next;
        self.updated_at = at.clone();
        self.resolved_at = if next.is_terminal() { Some(at) } else { None };
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingType {
    Misconception,
    PrerequisiteGap,
    ExecutionError,
    Forgetting,
    InterpretationDifficulty,
    InsufficientEvidence,
    Other,
}

impl FindingType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Misconception => "misconception",
            Self::PrerequisiteGap => "prerequisite_gap",
            Self::ExecutionError => "execution_error",
            Self::Forgetting => "forgetting",
            Self::InterpretationDifficulty => "interpretation_difficulty",
            Self::InsufficientEvidence => "insufficient_evidence",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingStatus {
    Provisional,
    Confirmed,
    Rejected,
    Inconclusive,
}

impl FindingStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Provisional => "provisional",
            Self::Confirmed => "confirmed",
            Self::Rejected => "rejected",
            Self::Inconclusive => "inconclusive",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DiagnosticFinding {
    pub id: EntityId,
    pub learner_id: EntityId,
    pub objective_id: EntityId,
    pub hypothesis_id: Option<EntityId>,
    pub finding_type: FindingType,
    pub status: FindingStatus,
    pub summary: String,
    pub rationale: String,
    pub confidence: Option<Confidence>,
    pub validation_status: ValidationStatus,
    pub provenance: Provenance,
    pub evidence_ids: Vec<EntityId>,
    pub created_at: String,
    pub confirmed_at: Option<String>,
    pub supersedes_id: Option<EntityId>,
}

impl DiagnosticFinding {
    #[allow(clippy::too_many_arguments)]
    pub fn provisional(
        id: EntityId,
        learner_id: EntityId,
        objective_id: EntityId,
        hypothesis_id: Option<EntityId>,
        finding_type: FindingType,
        summary: impl Into<String>,
        rationale: impl Into<String>,
        confidence: Option<Confidence>,
        validation_status: ValidationStatus,
        provenance: Provenance,
        created_at: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let summary = summary.into();
        let rationale = rationale.into();
        let created_at = created_at.into();
        require_non_empty("summary", &summary)?;
        require_non_empty("rationale", &rationale)?;
        require_max_chars("summary", &summary, 500)?;
        provenance.validate()?;
        validate_rfc3339_utc(&created_at)?;
        if provenance.origin == OriginKind::Ai && validation_status.is_conclusive() {
            return Err(DomainError::UnvalidatedAiConclusion);
        }
        Ok(Self {
            id,
            learner_id,
            objective_id,
            hypothesis_id,
            finding_type,
            status: FindingStatus::Provisional,
            summary,
            rationale,
            confidence,
            validation_status,
            provenance,
            evidence_ids: Vec::new(),
            created_at,
            confirmed_at: None,
            supersedes_id: None,
        })
    }

    /// Confirmation requires conclusive validation and at least two independent
    /// evidence records for the same objective. AI-origin findings additionally
    /// require human validation.
    pub fn confirm(
        &mut self,
        validation_status: ValidationStatus,
        evidence: &[EvidenceRecord],
        at: impl Into<String>,
    ) -> Result<(), DomainError> {
        if self.status != FindingStatus::Provisional {
            return Err(DomainError::InvalidTransition {
                entity: "diagnostic_finding",
                from: self.status.as_str().to_owned(),
                to: FindingStatus::Confirmed.as_str().to_owned(),
            });
        }
        if !validation_status.is_conclusive() {
            return Err(DomainError::Invalid {
                field: "validation_status",
                reason: "a confirmed finding requires conclusive validation".to_owned(),
            });
        }
        if self.provenance.origin == OriginKind::Ai
            && validation_status != ValidationStatus::HumanValidated
        {
            return Err(DomainError::UnvalidatedAiConclusion);
        }
        let usable: Vec<&EvidenceRecord> = evidence
            .iter()
            .filter(|record| {
                record.learner_id == self.learner_id
                    && record.objective_id == self.objective_id
                    && record.validation_status.is_conclusive()
            })
            .collect();
        if usable.len() < 2 {
            return Err(DomainError::InsufficientEvidence {
                context: "diagnostic_finding",
            });
        }
        let at = at.into();
        validate_rfc3339_utc(&at)?;
        self.status = FindingStatus::Confirmed;
        self.validation_status = validation_status;
        self.evidence_ids = usable.iter().map(|record| record.id.clone()).collect();
        self.confirmed_at = Some(at);
        Ok(())
    }

    pub fn reject(
        &mut self,
        reason: impl Into<String>,
        at: impl Into<String>,
    ) -> Result<(), DomainError> {
        self.close(FindingStatus::Rejected, reason, at)
    }

    pub fn mark_inconclusive(
        &mut self,
        reason: impl Into<String>,
        at: impl Into<String>,
    ) -> Result<(), DomainError> {
        self.close(FindingStatus::Inconclusive, reason, at)
    }

    fn close(
        &mut self,
        next: FindingStatus,
        reason: impl Into<String>,
        at: impl Into<String>,
    ) -> Result<(), DomainError> {
        if !matches!(
            self.status,
            FindingStatus::Provisional | FindingStatus::Inconclusive
        ) {
            return Err(DomainError::InvalidTransition {
                entity: "diagnostic_finding",
                from: self.status.as_str().to_owned(),
                to: next.as_str().to_owned(),
            });
        }
        let reason = reason.into();
        require_non_empty("transition_reason", &reason)?;
        let at = at.into();
        validate_rfc3339_utc(&at)?;
        self.status = next;
        self.rationale = reason;
        self.confirmed_at = Some(at);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        evidence::{
            EvidenceBasis, EvidenceClassification, EvidenceConditions, EvidenceDirection,
            EvidenceRecord, EvidenceSpec,
        },
        mastery::MasteryDimension,
    };

    fn human_provenance() -> Provenance {
        Provenance::human("quira.diagnosis.v1", "2026-10-30T12:00:00Z")
    }

    fn finding() -> DiagnosticFinding {
        DiagnosticFinding::provisional(
            EntityId::generate(),
            EntityId::generate(),
            EntityId::generate(),
            None,
            FindingType::Misconception,
            "Sign error in factorisation.",
            "Two responses show the same pattern.",
            Some(Confidence::new(0.5).expect("confidence")),
            ValidationStatus::StructurallyValidated,
            human_provenance(),
            "2026-10-30T12:00:00Z",
        )
        .expect("finding should be valid")
    }

    fn evidence(
        learner_id: &EntityId,
        objective_id: &EntityId,
        classification: EvidenceClassification,
        direction: EvidenceDirection,
    ) -> EvidenceRecord {
        EvidenceRecord::new(EvidenceSpec {
            id: EntityId::generate(),
            learner_id: learner_id.clone(),
            objective_id: objective_id.clone(),
            learning_session_id: Some(EntityId::generate()),
            response_id: Some(EntityId::generate()),
            interpretation_id: None,
            dimension: MasteryDimension::ProceduralCompetence,
            classification,
            direction,
            basis: EvidenceBasis::MultipleObservations,
            validation_status: ValidationStatus::HumanValidated,
            confidence: None,
            conditions: EvidenceConditions::default(),
            delay_since_instruction_seconds: None,
            transfer_context: None,
            rationale: "Reviewed evidence.".to_owned(),
            provenance: human_provenance(),
            recorded_at: "2026-10-30T12:00:00Z".to_owned(),
            supersedes_id: None,
        })
        .expect("evidence")
    }

    #[test]
    fn ai_hypotheses_remain_distinct_from_confirmed_findings() {
        let provenance = Provenance::ai(
            "provider",
            "model",
            "quira.diagnosis.hypothesis.v1",
            Some("prompt-v1".to_owned()),
            "2026-10-30T12:00:00Z",
        )
        .expect("AI provenance");
        let hypothesis = MisconceptionHypothesis::propose(
            EntityId::generate(),
            EntityId::generate(),
            EntityId::generate(),
            None,
            "Possible sign error.",
            Some(Confidence::new(0.4).expect("confidence")),
            "The response pattern may indicate a sign error.",
            Some(EntityId::generate()),
            provenance,
            "2026-10-30T12:00:00Z",
        )
        .expect("hypothesis");

        assert_eq!(hypothesis.status, HypothesisStatus::Proposed);
        assert!(matches!(hypothesis.provenance.origin, OriginKind::Ai));
    }

    #[test]
    fn one_evidence_record_cannot_confirm_a_finding() {
        let mut finding = finding();
        let evidence = evidence(
            &finding.learner_id,
            &finding.objective_id,
            EvidenceClassification::IdentifiedGap,
            EvidenceDirection::Contradicts,
        );

        let error = finding
            .confirm(
                ValidationStatus::HumanValidated,
                &[evidence],
                "2026-10-30T13:00:00Z",
            )
            .expect_err("one record must not confirm");

        assert!(matches!(error, DomainError::InsufficientEvidence { .. }));
    }

    #[test]
    fn two_validated_records_can_confirm_a_finding() {
        let mut finding = finding();
        let first = evidence(
            &finding.learner_id,
            &finding.objective_id,
            EvidenceClassification::IdentifiedGap,
            EvidenceDirection::Contradicts,
        );
        let second = evidence(
            &finding.learner_id,
            &finding.objective_id,
            EvidenceClassification::IdentifiedGap,
            EvidenceDirection::Contradicts,
        );

        finding
            .confirm(
                ValidationStatus::HumanValidated,
                &[first, second],
                "2026-10-30T13:00:00Z",
            )
            .expect("confirmation");

        assert_eq!(finding.status, FindingStatus::Confirmed);
        assert_eq!(finding.evidence_ids.len(), 2);
    }

    #[test]
    fn ai_findings_require_human_validation_even_with_evidence() {
        let learner_id = EntityId::generate();
        let objective_id = EntityId::generate();
        let mut finding = DiagnosticFinding::provisional(
            EntityId::generate(),
            learner_id.clone(),
            objective_id.clone(),
            None,
            FindingType::Misconception,
            "Possible misconception.",
            "AI hypothesis.",
            Some(Confidence::new(0.4).expect("confidence")),
            ValidationStatus::StructurallyValidated,
            Provenance::ai(
                "provider",
                "model",
                "quira.diagnosis.v1",
                Some("prompt-v1".to_owned()),
                "2026-10-30T12:00:00Z",
            )
            .expect("AI provenance"),
            "2026-10-30T12:00:00Z",
        )
        .expect("finding");
        let first = evidence(
            &learner_id,
            &objective_id,
            EvidenceClassification::IdentifiedGap,
            EvidenceDirection::Contradicts,
        );
        let second = evidence(
            &learner_id,
            &objective_id,
            EvidenceClassification::IdentifiedGap,
            EvidenceDirection::Contradicts,
        );

        let error = finding
            .confirm(
                ValidationStatus::DeterministicallyValidated,
                &[first, second],
                "2026-10-30T13:00:00Z",
            )
            .expect_err("AI finding needs human validation");

        assert_eq!(error, DomainError::UnvalidatedAiConclusion);
    }

    #[test]
    fn hypothesis_transitions_are_explicit() {
        let mut hypothesis = MisconceptionHypothesis::propose(
            EntityId::generate(),
            EntityId::generate(),
            EntityId::generate(),
            None,
            "Possible sign error.",
            Some(Confidence::new(0.4).expect("confidence")),
            "Pattern observed.",
            None,
            human_provenance(),
            "2026-10-30T12:00:00Z",
        )
        .expect("hypothesis");

        assert!(
            hypothesis
                .transition(
                    HypothesisStatus::Supported,
                    "Jumped to a conclusion.",
                    "2026-10-30T13:00:00Z"
                )
                .is_err()
        );
        hypothesis
            .transition(
                HypothesisStatus::UnderInvestigation,
                "Follow-up needed.",
                "2026-10-30T13:00:00Z",
            )
            .expect("investigation");
        hypothesis
            .transition(
                HypothesisStatus::Supported,
                "Two follow-ups support the pattern.",
                "2026-10-30T14:00:00Z",
            )
            .expect("support");
        assert_eq!(hypothesis.status, HypothesisStatus::Supported);
    }
}
