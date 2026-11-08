use serde::{Deserialize, Serialize};

use super::{
    DomainError, error::require_non_empty, ids::EntityId, provenance::Provenance,
    time::validate_rfc3339_utc,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterventionType {
    Explanation,
    Hint,
    Remediation,
    TargetedPractice,
    DiagnosticFollowUp,
    PrerequisiteRevisit,
    Other,
}

impl InterventionType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Explanation => "explanation",
            Self::Hint => "hint",
            Self::Remediation => "remediation",
            Self::TargetedPractice => "targeted_practice",
            Self::DiagnosticFollowUp => "diagnostic_follow_up",
            Self::PrerequisiteRevisit => "prerequisite_revisit",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterventionStatus {
    Planned,
    Active,
    Completed,
    Cancelled,
}

impl InterventionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Active => "active",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InterventionOutcome {
    Pending,
    Improved,
    NoChange,
    Worsened,
    Inconclusive,
}

impl InterventionOutcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Improved => "improved",
            Self::NoChange => "no_change",
            Self::Worsened => "worsened",
            Self::Inconclusive => "inconclusive",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Intervention {
    pub id: EntityId,
    pub learner_id: EntityId,
    pub objective_id: EntityId,
    pub finding_id: Option<EntityId>,
    pub intervention_type: InterventionType,
    pub status: InterventionStatus,
    pub rationale: String,
    pub provenance: Provenance,
    pub planned_at: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub outcome: InterventionOutcome,
    pub outcome_notes: Option<String>,
}

impl Intervention {
    #[allow(clippy::too_many_arguments)]
    pub fn plan(
        id: EntityId,
        learner_id: EntityId,
        objective_id: EntityId,
        finding_id: Option<EntityId>,
        intervention_type: InterventionType,
        rationale: impl Into<String>,
        provenance: Provenance,
        planned_at: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let rationale = rationale.into();
        let planned_at = planned_at.into();
        require_non_empty("rationale", &rationale)?;
        provenance.validate()?;
        validate_rfc3339_utc(&planned_at)?;
        Ok(Self {
            id,
            learner_id,
            objective_id,
            finding_id,
            intervention_type,
            status: InterventionStatus::Planned,
            rationale,
            provenance,
            planned_at,
            started_at: None,
            completed_at: None,
            outcome: InterventionOutcome::Pending,
            outcome_notes: None,
        })
    }

    pub fn start(&mut self, at: impl Into<String>) -> Result<(), DomainError> {
        if self.status != InterventionStatus::Planned {
            return Err(DomainError::InvalidTransition {
                entity: "intervention",
                from: self.status.as_str().to_owned(),
                to: InterventionStatus::Active.as_str().to_owned(),
            });
        }
        let at = at.into();
        validate_rfc3339_utc(&at)?;
        self.status = InterventionStatus::Active;
        self.started_at = Some(at);
        Ok(())
    }

    pub fn complete(
        &mut self,
        outcome: InterventionOutcome,
        notes: impl Into<String>,
        at: impl Into<String>,
    ) -> Result<(), DomainError> {
        if self.status != InterventionStatus::Active {
            return Err(DomainError::InvalidTransition {
                entity: "intervention",
                from: self.status.as_str().to_owned(),
                to: InterventionStatus::Completed.as_str().to_owned(),
            });
        }
        if outcome == InterventionOutcome::Pending {
            return Err(DomainError::Invalid {
                field: "outcome",
                reason: "a completed intervention must record an outcome".to_owned(),
            });
        }
        let notes = notes.into();
        require_non_empty("outcome_notes", &notes)?;
        let at = at.into();
        validate_rfc3339_utc(&at)?;
        self.status = InterventionStatus::Completed;
        self.outcome = outcome;
        self.outcome_notes = Some(notes);
        self.completed_at = Some(at);
        Ok(())
    }

    pub fn cancel(
        &mut self,
        reason: impl Into<String>,
        at: impl Into<String>,
    ) -> Result<(), DomainError> {
        if !matches!(
            self.status,
            InterventionStatus::Planned | InterventionStatus::Active
        ) {
            return Err(DomainError::InvalidTransition {
                entity: "intervention",
                from: self.status.as_str().to_owned(),
                to: InterventionStatus::Cancelled.as_str().to_owned(),
            });
        }
        let reason = reason.into();
        require_non_empty("cancellation_reason", &reason)?;
        let at = at.into();
        validate_rfc3339_utc(&at)?;
        self.status = InterventionStatus::Cancelled;
        self.outcome = InterventionOutcome::Inconclusive;
        self.outcome_notes = Some(reason);
        self.completed_at = Some(at);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn intervention() -> Intervention {
        Intervention::plan(
            EntityId::generate(),
            EntityId::generate(),
            EntityId::generate(),
            None,
            InterventionType::Explanation,
            "Address the observed sign error.",
            Provenance::human("quira.intervention.v1", "2026-10-30T12:00:00Z"),
            "2026-10-30T12:00:00Z",
        )
        .expect("intervention")
    }

    #[test]
    fn a_planned_intervention_cannot_be_completed_without_starting() {
        let mut intervention = intervention();
        assert!(
            intervention
                .complete(
                    InterventionOutcome::Improved,
                    "Follow-up improved.",
                    "2026-10-30T13:00:00Z"
                )
                .is_err()
        );
    }

    #[test]
    fn completion_requires_a_real_outcome() {
        let mut intervention = intervention();
        intervention.start("2026-10-30T12:30:00Z").expect("start");
        assert!(
            intervention
                .complete(
                    InterventionOutcome::Pending,
                    "No decision yet.",
                    "2026-10-30T13:00:00Z"
                )
                .is_err()
        );
        intervention
            .complete(
                InterventionOutcome::Improved,
                "The learner explained the step correctly.",
                "2026-10-30T13:00:00Z",
            )
            .expect("complete");
        assert_eq!(intervention.status, InterventionStatus::Completed);
    }

    #[test]
    fn cancellation_is_recorded_as_inconclusive() {
        let mut intervention = intervention();
        intervention
            .cancel(
                "Learner chose a different activity.",
                "2026-10-30T13:00:00Z",
            )
            .expect("cancel");
        assert_eq!(intervention.status, InterventionStatus::Cancelled);
        assert_eq!(intervention.outcome, InterventionOutcome::Inconclusive);
    }
}
