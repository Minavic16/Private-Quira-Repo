use serde::{Deserialize, Serialize};

use super::{
    DomainError,
    error::{require_non_empty, require_range},
    ids::{EntityId, IdempotencyKey},
    time::validate_rfc3339_utc,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResponseStatus {
    Draft,
    Submitted,
    Voided,
}

impl ResponseStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Submitted => "submitted",
            Self::Voided => "voided",
        }
    }
}

/// A learner's response to one exact question version. Submitted responses are
/// immutable; a correction is a new response that supersedes the old one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestionResponse {
    id: EntityId,
    learner_id: EntityId,
    learning_session_id: EntityId,
    assessment_session_id: Option<EntityId>,
    question_version_id: EntityId,
    attempt_number: u32,
    response_text: Option<String>,
    selected_options: Vec<String>,
    self_reported_confidence: Option<u8>,
    status: ResponseStatus,
    client_mutation_id: IdempotencyKey,
    submitted_at: Option<String>,
    void_reason: Option<String>,
    supersedes_response_id: Option<EntityId>,
}

impl QuestionResponse {
    #[allow(clippy::too_many_arguments)]
    pub fn new_draft(
        id: EntityId,
        learner_id: EntityId,
        learning_session_id: EntityId,
        assessment_session_id: Option<EntityId>,
        question_version_id: EntityId,
        attempt_number: u32,
        response_text: Option<String>,
        selected_options: Vec<String>,
        self_reported_confidence: Option<u8>,
        client_mutation_id: IdempotencyKey,
        supersedes_response_id: Option<EntityId>,
    ) -> Result<Self, DomainError> {
        require_range("attempt_number", attempt_number, 1, 100)?;
        if let Some(confidence) = self_reported_confidence {
            require_range("self_reported_confidence", confidence, 1, 5)?;
        }
        if let Some(text) = &response_text {
            if text.chars().count() > 20_000 {
                return Err(DomainError::Invalid {
                    field: "response_text",
                    reason: "must contain at most 20000 characters".to_owned(),
                });
            }
        }
        if selected_options.len() > 100 {
            return Err(DomainError::Invalid {
                field: "selected_options",
                reason: "must contain at most 100 options".to_owned(),
            });
        }

        Ok(Self {
            id,
            learner_id,
            learning_session_id,
            assessment_session_id,
            question_version_id,
            attempt_number,
            response_text,
            selected_options,
            self_reported_confidence,
            status: ResponseStatus::Draft,
            client_mutation_id,
            submitted_at: None,
            void_reason: None,
            supersedes_response_id,
        })
    }

    pub fn id(&self) -> &EntityId {
        &self.id
    }

    pub fn learner_id(&self) -> &EntityId {
        &self.learner_id
    }

    pub fn learning_session_id(&self) -> &EntityId {
        &self.learning_session_id
    }

    pub fn assessment_session_id(&self) -> Option<&EntityId> {
        self.assessment_session_id.as_ref()
    }

    pub fn question_version_id(&self) -> &EntityId {
        &self.question_version_id
    }

    pub fn attempt_number(&self) -> u32 {
        self.attempt_number
    }

    pub fn response_text(&self) -> Option<&str> {
        self.response_text.as_deref()
    }

    pub fn selected_options(&self) -> &[String] {
        &self.selected_options
    }

    pub fn self_reported_confidence(&self) -> Option<u8> {
        self.self_reported_confidence
    }

    pub fn status(&self) -> ResponseStatus {
        self.status
    }

    pub fn client_mutation_id(&self) -> &IdempotencyKey {
        &self.client_mutation_id
    }

    pub fn submitted_at(&self) -> Option<&str> {
        self.submitted_at.as_deref()
    }

    pub fn void_reason(&self) -> Option<&str> {
        self.void_reason.as_deref()
    }

    pub fn supersedes_response_id(&self) -> Option<&EntityId> {
        self.supersedes_response_id.as_ref()
    }

    pub fn submit(&mut self, at: impl Into<String>) -> Result<(), DomainError> {
        if self.status != ResponseStatus::Draft {
            return Err(DomainError::InvalidTransition {
                entity: "response",
                from: self.status.as_str().to_owned(),
                to: ResponseStatus::Submitted.as_str().to_owned(),
            });
        }
        let at = at.into();
        validate_rfc3339_utc(&at)?;
        let has_text = self
            .response_text
            .as_deref()
            .map(str::trim)
            .is_some_and(|text| !text.is_empty());
        if !has_text && self.selected_options.is_empty() {
            return Err(DomainError::Required { field: "response" });
        }
        self.status = ResponseStatus::Submitted;
        self.submitted_at = Some(at);
        Ok(())
    }

    pub fn void(&mut self, reason: impl Into<String>) -> Result<(), DomainError> {
        if self.status != ResponseStatus::Draft {
            return Err(DomainError::InvalidTransition {
                entity: "response",
                from: self.status.as_str().to_owned(),
                to: ResponseStatus::Voided.as_str().to_owned(),
            });
        }
        let reason = reason.into();
        require_non_empty("void_reason", &reason)?;
        self.status = ResponseStatus::Voided;
        self.void_reason = Some(reason);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn response() -> QuestionResponse {
        QuestionResponse::new_draft(
            EntityId::generate(),
            EntityId::generate(),
            EntityId::generate(),
            Some(EntityId::generate()),
            EntityId::generate(),
            1,
            Some("x = 2 or x = 3".to_owned()),
            Vec::new(),
            Some(3),
            IdempotencyKey::parse("client-mutation-0001").expect("idempotency key"),
            None,
        )
        .expect("response should be valid")
    }

    #[test]
    fn a_draft_cannot_be_submitted_without_an_answer() {
        let mut response = QuestionResponse::new_draft(
            EntityId::generate(),
            EntityId::generate(),
            EntityId::generate(),
            None,
            EntityId::generate(),
            1,
            None,
            Vec::new(),
            None,
            IdempotencyKey::parse("client-mutation-0002").expect("idempotency key"),
            None,
        )
        .expect("draft");

        assert!(response.submit("2026-10-30T12:00:00Z").is_err());
    }

    #[test]
    fn submitted_responses_are_immutable_through_the_domain_api() {
        let mut response = response();
        response
            .submit("2026-10-30T12:00:00Z")
            .expect("submit should succeed");

        assert_eq!(response.status(), ResponseStatus::Submitted);
        assert!(response.void("Changed my mind.").is_err());
        assert!(response.submit("2026-10-30T12:01:00Z").is_err());
    }

    #[test]
    fn the_exact_question_version_is_preserved() {
        let version_id = EntityId::generate();
        let response = QuestionResponse::new_draft(
            EntityId::generate(),
            EntityId::generate(),
            EntityId::generate(),
            None,
            version_id.clone(),
            1,
            Some("Answer".to_owned()),
            Vec::new(),
            None,
            IdempotencyKey::parse("client-mutation-0003").expect("idempotency key"),
            None,
        )
        .expect("draft");

        assert_eq!(response.question_version_id(), &version_id);
    }

    #[test]
    fn drafts_can_be_voided_with_a_reason() {
        let mut response = response();
        response
            .void("The learner restarted the question.")
            .expect("void");
        assert_eq!(response.status(), ResponseStatus::Voided);
        assert!(response.submit("2026-10-30T12:00:00Z").is_err());
    }
}
