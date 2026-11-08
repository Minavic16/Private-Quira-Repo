//! Versioned operational contracts for domain interactions.
//!
//! These types describe what the software accepts and produces. Educational
//! constraints remain in the domain constructors and policies; a structurally
//! valid payload is not automatically an educationally sound conclusion.

use serde::{Deserialize, Serialize};

use super::{
    DomainError,
    curriculum::CognitiveDemand,
    dimension::MasteryDimension,
    error::{require_non_empty, require_range},
    ids::{EntityId, IdempotencyKey},
    provenance::Provenance,
    response::QuestionResponse,
};

pub const DOMAIN_CONTRACT_VERSION: &str = "quira.domain.v1";
pub const EVIDENCE_CONTRACT_VERSION: &str = "quira.evidence.v1";
pub const ASSESSMENT_CONTRACT_VERSION: &str = "quira.assessment.v1";
pub const DIAGNOSIS_CONTRACT_VERSION: &str = "quira.diagnosis.v1";
pub const MASTERY_CONTRACT_VERSION: &str = "quira.mastery.v1";
pub const AI_INTERPRETATION_CONTRACT_VERSION: &str = "quira.ai.interpretation.v1";

/// A versioned envelope for an AI or human interpretation. It keeps provider
/// identity and contract version beside the payload rather than inside it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContractEnvelope<T> {
    pub contract_version: String,
    pub provenance: Provenance,
    pub payload: T,
}

impl<T> ContractEnvelope<T> {
    pub fn new(
        contract_version: impl Into<String>,
        provenance: Provenance,
        payload: T,
    ) -> Result<Self, DomainError> {
        let contract_version = contract_version.into();
        require_non_empty("contract_version", &contract_version)?;
        provenance.validate()?;
        Ok(Self {
            contract_version,
            provenance,
            payload,
        })
    }
}

/// Operational input for recording a response. It validates shape and
/// idempotency before a response entity is created.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordResponseInput {
    pub learner_id: EntityId,
    pub learning_session_id: EntityId,
    pub assessment_session_id: Option<EntityId>,
    pub question_version_id: EntityId,
    pub attempt_number: u32,
    pub response_text: Option<String>,
    pub selected_options: Vec<String>,
    pub self_reported_confidence: Option<u8>,
    pub client_mutation_id: String,
}

impl RecordResponseInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        require_range("attempt_number", self.attempt_number, 1, 100)?;
        if let Some(confidence) = self.self_reported_confidence {
            require_range("self_reported_confidence", confidence, 1, 5)?;
        }
        if self.selected_options.len() > 100 {
            return Err(DomainError::Invalid {
                field: "selected_options",
                reason: "must contain at most 100 options".to_owned(),
            });
        }
        IdempotencyKey::parse(self.client_mutation_id.clone())?;
        Ok(())
    }

    pub fn into_draft(self) -> Result<QuestionResponse, DomainError> {
        self.validate()?;
        QuestionResponse::new_draft(
            EntityId::generate(),
            self.learner_id,
            self.learning_session_id,
            self.assessment_session_id,
            self.question_version_id,
            self.attempt_number,
            self.response_text,
            self.selected_options,
            self.self_reported_confidence,
            IdempotencyKey::parse(self.client_mutation_id)?,
            None,
        )
    }
}

/// Operational input for evaluating mastery. Criteria and evidence are loaded
/// by the application layer; the command never accepts a caller-supplied
/// mastery status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvaluateMasteryInput {
    pub learner_id: EntityId,
    pub objective_id: EntityId,
    pub policy_version: String,
    pub criteria_ids: Vec<EntityId>,
    pub evidence_ids: Vec<EntityId>,
}

impl EvaluateMasteryInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        require_non_empty("policy_version", &self.policy_version)?;
        if self.criteria_ids.is_empty() {
            return Err(DomainError::Required {
                field: "criteria_ids",
            });
        }
        Ok(())
    }
}

/// Input for proposing a misconception hypothesis. Status is deliberately not
/// accepted from the caller; a new hypothesis always starts as proposed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProposeHypothesisInput {
    pub learner_id: EntityId,
    pub objective_id: EntityId,
    pub misconception_id: Option<EntityId>,
    pub label: String,
    pub rationale: String,
    pub confidence: Option<f32>,
    pub source_interpretation_id: Option<EntityId>,
    pub contract_version: String,
}

impl ProposeHypothesisInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        require_non_empty("label", &self.label)?;
        require_non_empty("rationale", &self.rationale)?;
        require_non_empty("contract_version", &self.contract_version)?;
        if let Some(confidence) = self.confidence {
            super::provenance::Confidence::new(confidence)?;
        }
        Ok(())
    }
}

/// Input for planning an intervention. Completion and outcome are separate
/// operations because a planned action is not evidence that learning improved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanInterventionInput {
    pub learner_id: EntityId,
    pub objective_id: EntityId,
    pub finding_id: Option<EntityId>,
    pub intervention_type: String,
    pub rationale: String,
    pub contract_version: String,
}

impl PlanInterventionInput {
    pub fn validate(&self) -> Result<(), DomainError> {
        require_non_empty("intervention_type", &self.intervention_type)?;
        require_non_empty("rationale", &self.rationale)?;
        require_non_empty("contract_version", &self.contract_version)?;
        Ok(())
    }
}

/// Educational criteria attached to a question version. This is a contract, not
/// a score: every criterion names the mastery dimension it can evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionEvidenceRequirement {
    pub dimension: MasteryDimension,
    pub expected_evidence: String,
    pub cognitive_demand: CognitiveDemand,
}

impl QuestionEvidenceRequirement {
    pub fn validate(&self) -> Result<(), DomainError> {
        require_non_empty("expected_evidence", &self.expected_evidence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::provenance::OriginKind;

    #[test]
    fn envelopes_require_a_versioned_contract() {
        let error = ContractEnvelope::new(
            " ",
            Provenance::human("quira.domain.v1", "2026-10-30T12:00:00Z"),
            serde_json::json!({"ok": true}),
        )
        .expect_err("empty contract version must fail");

        assert!(matches!(
            error,
            DomainError::Required {
                field: "contract_version"
            }
        ));
    }

    #[test]
    fn ai_envelopes_require_provider_identity() {
        let error = Provenance::new(
            OriginKind::Ai,
            None,
            Some("model".to_owned()),
            "quira.ai.interpretation.v1",
            None,
            None,
            "2026-10-30T12:00:00Z",
        )
        .expect_err("provider is required");

        assert!(matches!(
            error,
            DomainError::Invalid {
                field: "provider/model",
                ..
            }
        ));
    }

    #[test]
    fn response_inputs_require_idempotency_keys() {
        let input = RecordResponseInput {
            learner_id: EntityId::generate(),
            learning_session_id: EntityId::generate(),
            assessment_session_id: None,
            question_version_id: EntityId::generate(),
            attempt_number: 1,
            response_text: Some("Answer".to_owned()),
            selected_options: Vec::new(),
            self_reported_confidence: Some(3),
            client_mutation_id: "short".to_owned(),
        };

        assert!(input.validate().is_err());
    }
}
