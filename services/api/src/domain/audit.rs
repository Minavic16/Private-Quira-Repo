use serde::{Deserialize, Serialize};

use super::{
    DomainError,
    error::{require_max_chars, require_non_empty},
    ids::EntityId,
    time::validate_rfc3339_utc,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorType {
    Learner,
    System,
    ContentAuthor,
    Reviewer,
    Administrator,
    Ai,
}

impl ActorType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Learner => "learner",
            Self::System => "system",
            Self::ContentAuthor => "content_author",
            Self::Reviewer => "reviewer",
            Self::Administrator => "administrator",
            Self::Ai => "ai",
        }
    }
}

/// An append-only record of a consequential action. It exists so an educational
/// decision can be reconstructed without turning the whole application into an
/// event-sourced system.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditEvent {
    pub id: EntityId,
    pub occurred_at: String,
    pub actor_type: ActorType,
    pub actor_id: Option<String>,
    pub action: String,
    pub entity_type: String,
    pub entity_id: String,
    pub request_id: Option<String>,
    pub summary: String,
    pub details: serde_json::Value,
}

impl AuditEvent {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: EntityId,
        occurred_at: impl Into<String>,
        actor_type: ActorType,
        actor_id: Option<String>,
        action: impl Into<String>,
        entity_type: impl Into<String>,
        entity_id: impl Into<String>,
        request_id: Option<String>,
        summary: impl Into<String>,
        details: serde_json::Value,
    ) -> Result<Self, DomainError> {
        let occurred_at = occurred_at.into();
        let action = action.into();
        let entity_type = entity_type.into();
        let entity_id = entity_id.into();
        let summary = summary.into();
        validate_rfc3339_utc(&occurred_at)?;
        require_non_empty("action", &action)?;
        require_non_empty("entity_type", &entity_type)?;
        require_non_empty("entity_id", &entity_id)?;
        require_non_empty("summary", &summary)?;
        require_max_chars("summary", &summary, 1_000)?;
        if !details.is_object() && !details.is_null() {
            return Err(DomainError::Invalid {
                field: "details",
                reason: "audit details must be a JSON object or null".to_owned(),
            });
        }
        Ok(Self {
            id,
            occurred_at,
            actor_type,
            actor_id,
            action,
            entity_type,
            entity_id,
            request_id,
            summary,
            details,
        })
    }
}

/// A status change recorded separately from the mutable entity. This gives
/// hypotheses, findings, interventions and sessions a readable history without
/// event-sourcing their current state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusTransition {
    pub id: EntityId,
    pub entity_type: String,
    pub entity_id: EntityId,
    pub from_status: String,
    pub to_status: String,
    pub reason: String,
    pub actor_type: ActorType,
    pub actor_id: Option<String>,
    pub occurred_at: String,
}

impl StatusTransition {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: EntityId,
        entity_type: impl Into<String>,
        entity_id: EntityId,
        from_status: impl Into<String>,
        to_status: impl Into<String>,
        reason: impl Into<String>,
        actor_type: ActorType,
        actor_id: Option<String>,
        occurred_at: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let entity_type = entity_type.into();
        let from_status = from_status.into();
        let to_status = to_status.into();
        let reason = reason.into();
        let occurred_at = occurred_at.into();
        require_non_empty("entity_type", &entity_type)?;
        require_non_empty("from_status", &from_status)?;
        require_non_empty("to_status", &to_status)?;
        require_non_empty("reason", &reason)?;
        validate_rfc3339_utc(&occurred_at)?;
        Ok(Self {
            id,
            entity_type,
            entity_id,
            from_status,
            to_status,
            reason,
            actor_type,
            actor_id,
            occurred_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audit_details_must_be_structured() {
        let error = AuditEvent::new(
            EntityId::generate(),
            "2026-10-30T12:00:00Z",
            ActorType::System,
            None,
            "evidence.created",
            "evidence_record",
            EntityId::generate().to_string(),
            None,
            "Evidence recorded.",
            serde_json::json!(["not", "an", "object"]),
        )
        .expect_err("array details must fail");

        assert!(matches!(
            error,
            DomainError::Invalid {
                field: "details",
                ..
            }
        ));
    }

    #[test]
    fn status_transitions_require_a_reason() {
        let error = StatusTransition::new(
            EntityId::generate(),
            "intervention",
            EntityId::generate(),
            "planned",
            "active",
            " ",
            ActorType::System,
            None,
            "2026-10-30T12:00:00Z",
        )
        .expect_err("blank reason must fail");

        assert!(matches!(error, DomainError::Required { field: "reason" }));
    }
}
