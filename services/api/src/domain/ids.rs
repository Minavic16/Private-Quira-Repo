use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::error::DomainError;

/// Opaque server identifier. The canonical representation is UUIDv7, but
/// clients must treat it as an opaque string and never parse or sort it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EntityId(String);

impl EntityId {
    /// Generates a time-ordered UUIDv7 identifier.
    pub fn generate() -> Self {
        Self(Uuid::now_v7().to_string())
    }

    pub fn parse(value: impl Into<String>) -> Result<Self, DomainError> {
        let value = value.into();
        let parsed = Uuid::parse_str(value.trim()).map_err(|_| DomainError::Invalid {
            field: "id",
            reason: "expected a UUID".to_owned(),
        })?;
        Ok(Self(parsed.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Display for EntityId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Client-generated key used to make offline mutations idempotent. It is not an
/// entity ID and must never be used as one.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    pub fn parse(value: impl Into<String>) -> Result<Self, DomainError> {
        let value = value.into();
        let trimmed = value.trim();
        if !(8..=200).contains(&trimmed.len()) {
            return Err(DomainError::Invalid {
                field: "client_mutation_id",
                reason: "must contain between 8 and 200 characters".to_owned(),
            });
        }
        Ok(Self(trimmed.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_ids_are_valid_uuid_v7() {
        let id = EntityId::generate();
        let parsed = Uuid::parse_str(id.as_str()).expect("generated ID must parse");

        assert_eq!(parsed.get_version_num(), 7);
        assert_eq!(EntityId::parse(id.as_str()).expect("ID must parse"), id);
    }

    #[test]
    fn malformed_ids_are_rejected() {
        assert!(EntityId::parse("not-an-id").is_err());
        assert!(EntityId::parse("").is_err());
    }

    #[test]
    fn idempotency_keys_are_length_bounded() {
        assert!(IdempotencyKey::parse("short").is_err());
        assert!(IdempotencyKey::parse("client-mutation-0001").is_ok());
    }
}
