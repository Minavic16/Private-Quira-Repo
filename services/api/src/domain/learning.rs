use serde::{Deserialize, Serialize};

use super::{DomainError, ids::EntityId, time::validate_rfc3339_utc};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LearningSessionKind {
    Study,
    Practice,
    Assessment,
    Retention,
    Transfer,
}

impl LearningSessionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Study => "study",
            Self::Practice => "practice",
            Self::Assessment => "assessment",
            Self::Retention => "retention",
            Self::Transfer => "transfer",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LearningSessionStatus {
    Planned,
    Active,
    Paused,
    Completed,
    Abandoned,
}

impl LearningSessionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Abandoned => "abandoned",
        }
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Abandoned)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LearningSession {
    id: EntityId,
    learner_id: EntityId,
    primary_objective_id: Option<EntityId>,
    kind: LearningSessionKind,
    status: LearningSessionStatus,
    started_at: Option<String>,
    ended_at: Option<String>,
}

impl LearningSession {
    pub fn new(
        id: EntityId,
        learner_id: EntityId,
        primary_objective_id: Option<EntityId>,
        kind: LearningSessionKind,
    ) -> Self {
        Self {
            id,
            learner_id,
            primary_objective_id,
            kind,
            status: LearningSessionStatus::Planned,
            started_at: None,
            ended_at: None,
        }
    }

    pub fn id(&self) -> &EntityId {
        &self.id
    }

    pub fn learner_id(&self) -> &EntityId {
        &self.learner_id
    }

    pub fn primary_objective_id(&self) -> Option<&EntityId> {
        self.primary_objective_id.as_ref()
    }

    pub fn kind(&self) -> LearningSessionKind {
        self.kind
    }

    pub fn status(&self) -> LearningSessionStatus {
        self.status
    }

    pub fn started_at(&self) -> Option<&str> {
        self.started_at.as_deref()
    }

    pub fn ended_at(&self) -> Option<&str> {
        self.ended_at.as_deref()
    }

    pub fn start(&mut self, at: impl Into<String>) -> Result<(), DomainError> {
        let at = at.into();
        validate_rfc3339_utc(&at)?;
        self.transition(LearningSessionStatus::Active)?;
        self.started_at = Some(at);
        Ok(())
    }

    pub fn pause(&mut self) -> Result<(), DomainError> {
        self.transition(LearningSessionStatus::Paused)
    }

    pub fn resume(&mut self) -> Result<(), DomainError> {
        self.transition(LearningSessionStatus::Active)
    }

    pub fn complete(&mut self, at: impl Into<String>) -> Result<(), DomainError> {
        let at = at.into();
        validate_rfc3339_utc(&at)?;
        self.transition(LearningSessionStatus::Completed)?;
        self.ended_at = Some(at);
        Ok(())
    }

    pub fn abandon(&mut self, at: impl Into<String>) -> Result<(), DomainError> {
        let at = at.into();
        validate_rfc3339_utc(&at)?;
        self.transition(LearningSessionStatus::Abandoned)?;
        self.ended_at = Some(at);
        Ok(())
    }

    fn transition(&mut self, next: LearningSessionStatus) -> Result<(), DomainError> {
        let allowed = matches!(
            (self.status, next),
            (
                LearningSessionStatus::Planned,
                LearningSessionStatus::Active
            ) | (
                LearningSessionStatus::Planned,
                LearningSessionStatus::Abandoned
            ) | (LearningSessionStatus::Active, LearningSessionStatus::Paused)
                | (
                    LearningSessionStatus::Active,
                    LearningSessionStatus::Completed
                )
                | (
                    LearningSessionStatus::Active,
                    LearningSessionStatus::Abandoned
                )
                | (LearningSessionStatus::Paused, LearningSessionStatus::Active)
                | (
                    LearningSessionStatus::Paused,
                    LearningSessionStatus::Abandoned
                )
        );
        if !allowed {
            return Err(DomainError::InvalidTransition {
                entity: "learning_session",
                from: self.status.as_str().to_owned(),
                to: next.as_str().to_owned(),
            });
        }
        self.status = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> LearningSession {
        LearningSession::new(
            EntityId::generate(),
            EntityId::generate(),
            Some(EntityId::generate()),
            LearningSessionKind::Study,
        )
    }

    #[test]
    fn session_lifecycle_is_explicit() {
        let mut session = session();

        session.start("2026-10-30T12:00:00Z").expect("start");
        session.pause().expect("pause");
        session.resume().expect("resume");
        session.complete("2026-10-30T13:00:00Z").expect("complete");

        assert_eq!(session.status(), LearningSessionStatus::Completed);
        assert_eq!(session.ended_at(), Some("2026-10-30T13:00:00Z"));
        assert!(session.start("2026-10-30T14:00:00Z").is_err());
    }

    #[test]
    fn a_planned_session_can_be_abandoned() {
        let mut session = session();
        session
            .abandon("2026-10-30T12:00:00Z")
            .expect("abandon planned session");
        assert_eq!(session.status(), LearningSessionStatus::Abandoned);
    }

    #[test]
    fn completed_sessions_are_terminal() {
        let mut session = session();
        session.start("2026-10-30T12:00:00Z").expect("start");
        session.complete("2026-10-30T13:00:00Z").expect("complete");

        assert!(session.abandon("2026-10-30T14:00:00Z").is_err());
        assert!(session.pause().is_err());
    }
}
