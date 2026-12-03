//! Content lifecycle and package comparison.
//!
//! Lifecycle transitions are pure functions so the CLI, HTTP layer and future
//! staff UI cannot disagree about which moves are legal. Persistence must still
//! enforce the same rules with database triggers; application checks alone are
//! not sufficient for published immutability.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::domain::{DomainError, error::require_non_empty};

use super::model::{ActorRole, ContentPackage, is_sha256_hex};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageStatus {
    Draft,
    Validated,
    Approved,
    Published,
    Deprecated,
}

impl PackageStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Validated => "validated",
            Self::Approved => "approved",
            Self::Published => "published",
            Self::Deprecated => "deprecated",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "draft" => Some(Self::Draft),
            "validated" => Some(Self::Validated),
            "approved" => Some(Self::Approved),
            "published" => Some(Self::Published),
            "deprecated" => Some(Self::Deprecated),
            _ => None,
        }
    }

    pub fn can_transition_to(self, target: Self) -> bool {
        if self == target {
            return true;
        }
        matches!(
            (self, target),
            (Self::Draft, Self::Validated)
                | (Self::Validated, Self::Approved)
                | (Self::Validated, Self::Draft)
                | (Self::Approved, Self::Published)
                | (Self::Published, Self::Deprecated)
        )
    }

    pub fn is_immutable(self) -> bool {
        matches!(self, Self::Approved | Self::Published | Self::Deprecated)
    }

    pub fn accepts_content_edits(self) -> bool {
        self == Self::Draft
    }

    pub fn is_deliverable(self) -> bool {
        self == Self::Published
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorKind {
    Human,
    Ai,
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentActor {
    pub actor_id: String,
    pub role: ActorRole,
    pub kind: ActorKind,
}

impl ContentActor {
    pub fn human(actor_id: impl Into<String>, role: ActorRole) -> Result<Self, DomainError> {
        let actor = Self {
            actor_id: actor_id.into(),
            role,
            kind: ActorKind::Human,
        };
        actor.validate()?;
        Ok(actor)
    }

    pub fn ai(actor_id: impl Into<String>) -> Result<Self, DomainError> {
        let actor = Self {
            actor_id: actor_id.into(),
            role: ActorRole::Author,
            kind: ActorKind::Ai,
        };
        actor.validate()?;
        Ok(actor)
    }

    pub fn system(actor_id: impl Into<String>) -> Result<Self, DomainError> {
        let actor = Self {
            actor_id: actor_id.into(),
            role: ActorRole::Administrator,
            kind: ActorKind::System,
        };
        actor.validate()?;
        Ok(actor)
    }

    fn validate(&self) -> Result<(), DomainError> {
        require_non_empty("actor_id", &self.actor_id)?;
        if self.actor_id.chars().count() > 200 {
            return Err(DomainError::Invalid {
                field: "actor_id",
                reason: "must contain at most 200 characters".to_owned(),
            });
        }
        Ok(())
    }

    pub fn can_author(&self) -> bool {
        self.kind == ActorKind::Human
            && matches!(
                self.role,
                ActorRole::Author | ActorRole::Reviewer | ActorRole::Administrator
            )
    }

    pub fn can_review(&self) -> bool {
        self.kind == ActorKind::Human
            && matches!(self.role, ActorRole::Reviewer | ActorRole::Administrator)
    }

    pub fn can_publish(&self) -> bool {
        self.kind == ActorKind::Human
            && matches!(self.role, ActorRole::Publisher | ActorRole::Administrator)
    }

    pub fn can_administer(&self) -> bool {
        self.kind == ActorKind::Human && self.role == ActorRole::Administrator
    }
}

pub fn ensure_transition(from: PackageStatus, to: PackageStatus) -> Result<(), DomainError> {
    if from.can_transition_to(to) {
        Ok(())
    } else {
        Err(DomainError::InvalidTransition {
            entity: "content_package",
            from: from.as_str().to_owned(),
            to: to.as_str().to_owned(),
        })
    }
}

pub fn ensure_approvable(
    status: PackageStatus,
    declared_hash: &str,
    expected_hash: &str,
    actor: &ContentActor,
) -> Result<(), DomainError> {
    if status != PackageStatus::Validated {
        return Err(DomainError::InvalidTransition {
            entity: "content_package",
            from: status.as_str().to_owned(),
            to: PackageStatus::Approved.as_str().to_owned(),
        });
    }
    if !actor.can_review() {
        return Err(DomainError::Invalid {
            field: "actor",
            reason: "approval requires a human reviewer or administrator".to_owned(),
        });
    }
    if !is_sha256_hex(expected_hash) {
        return Err(DomainError::Invalid {
            field: "content_hash",
            reason: "expected a lowercase SHA-256 digest".to_owned(),
        });
    }
    if declared_hash != expected_hash {
        return Err(DomainError::Invalid {
            field: "content_hash",
            reason: format!(
                "the package hash changed: expected {expected_hash}, found {declared_hash}"
            ),
        });
    }
    Ok(())
}

pub fn ensure_publishable(status: PackageStatus, actor: &ContentActor) -> Result<(), DomainError> {
    if status != PackageStatus::Approved {
        return Err(DomainError::InvalidTransition {
            entity: "content_package",
            from: status.as_str().to_owned(),
            to: PackageStatus::Published.as_str().to_owned(),
        });
    }
    if !actor.can_publish() {
        return Err(DomainError::Invalid {
            field: "actor",
            reason: "publication requires a human publisher or administrator".to_owned(),
        });
    }
    Ok(())
}

pub fn ensure_deprecatable(
    status: PackageStatus,
    actor: &ContentActor,
    reason: &str,
) -> Result<(), DomainError> {
    if status != PackageStatus::Published {
        return Err(DomainError::InvalidTransition {
            entity: "content_package",
            from: status.as_str().to_owned(),
            to: PackageStatus::Deprecated.as_str().to_owned(),
        });
    }
    if !actor.can_publish() {
        return Err(DomainError::Invalid {
            field: "actor",
            reason: "deprecation requires a human publisher or administrator".to_owned(),
        });
    }
    require_non_empty("reason", reason)?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Removed,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldChange {
    pub path: String,
    pub kind: ChangeKind,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageDiff {
    pub from_content_hash: String,
    pub to_content_hash: String,
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    pub changes: Vec<FieldChange>,
}

impl PackageDiff {
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
    }
}

pub fn diff_packages(
    from: &ContentPackage,
    to: &ContentPackage,
) -> Result<PackageDiff, DomainError> {
    let before = from.canonical_value()?;
    let after = to.canonical_value()?;
    let mut changes = Vec::new();
    diff_values("", &before, &after, &mut changes);
    changes.sort_by(|left, right| left.path.cmp(&right.path));
    let added = changes
        .iter()
        .filter(|change| change.kind == ChangeKind::Added)
        .count();
    let removed = changes
        .iter()
        .filter(|change| change.kind == ChangeKind::Removed)
        .count();
    let changed = changes
        .iter()
        .filter(|change| change.kind == ChangeKind::Changed)
        .count();
    Ok(PackageDiff {
        from_content_hash: from.compute_content_hash()?,
        to_content_hash: to.compute_content_hash()?,
        added,
        removed,
        changed,
        changes,
    })
}

fn diff_values(path: &str, before: &Value, after: &Value, changes: &mut Vec<FieldChange>) {
    if before == after {
        return;
    }
    match (before, after) {
        (Value::Object(left), Value::Object(right)) => {
            let keys: BTreeSet<&String> = left.keys().chain(right.keys()).collect();
            for key in keys {
                let child_path = if path.is_empty() {
                    key.clone()
                } else {
                    format!("{path}.{key}")
                };
                match (left.get(key), right.get(key)) {
                    (Some(left), Some(right)) => diff_values(&child_path, left, right, changes),
                    (Some(left), None) => changes.push(FieldChange {
                        path: child_path,
                        kind: ChangeKind::Removed,
                        before: Some(left.clone()),
                        after: None,
                    }),
                    (None, Some(right)) => changes.push(FieldChange {
                        path: child_path,
                        kind: ChangeKind::Added,
                        before: None,
                        after: Some(right.clone()),
                    }),
                    (None, None) => {}
                }
            }
        }
        (Value::Array(left), Value::Array(right)) => {
            let max = left.len().max(right.len());
            for index in 0..max {
                let child_path = format!("{path}[{index}]");
                match (left.get(index), right.get(index)) {
                    (Some(left), Some(right)) => diff_values(&child_path, left, right, changes),
                    (Some(left), None) => changes.push(FieldChange {
                        path: child_path,
                        kind: ChangeKind::Removed,
                        before: Some(left.clone()),
                        after: None,
                    }),
                    (None, Some(right)) => changes.push(FieldChange {
                        path: child_path,
                        kind: ChangeKind::Added,
                        before: None,
                        after: Some(right.clone()),
                    }),
                    (None, None) => {}
                }
            }
        }
        _ => changes.push(FieldChange {
            path: path.to_owned(),
            kind: ChangeKind::Changed,
            before: Some(before.clone()),
            after: Some(after.clone()),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legal_lifecycle_path_is_enforced() {
        let path = [
            PackageStatus::Draft,
            PackageStatus::Validated,
            PackageStatus::Approved,
            PackageStatus::Published,
            PackageStatus::Deprecated,
        ];
        for pair in path.windows(2) {
            assert!(ensure_transition(pair[0], pair[1]).is_ok());
        }
        assert!(ensure_transition(PackageStatus::Published, PackageStatus::Draft).is_err());
        assert!(ensure_transition(PackageStatus::Deprecated, PackageStatus::Published).is_err());
        assert!(ensure_transition(PackageStatus::Draft, PackageStatus::Approved).is_err());
    }

    #[test]
    fn only_humans_can_approve_or_publish() {
        let ai = ContentActor::ai("agent-1").expect("AI actor");
        let reviewer =
            ContentActor::human("reviewer-1", ActorRole::Reviewer).expect("reviewer actor");
        let publisher =
            ContentActor::human("publisher-1", ActorRole::Publisher).expect("publisher actor");

        assert!(!ai.can_review());
        assert!(!ai.can_publish());
        assert!(reviewer.can_review());
        assert!(!reviewer.can_publish());
        assert!(publisher.can_publish());
        assert!(!publisher.can_review());
    }

    #[test]
    fn approval_is_bound_to_the_exact_hash() {
        let reviewer =
            ContentActor::human("reviewer-1", ActorRole::Reviewer).expect("reviewer actor");
        let hash = "a".repeat(64);
        assert!(ensure_approvable(PackageStatus::Validated, &hash, &hash, &reviewer).is_ok());
        assert!(
            ensure_approvable(PackageStatus::Validated, &hash, &"b".repeat(64), &reviewer).is_err()
        );
        assert!(ensure_approvable(PackageStatus::Approved, &hash, &hash, &reviewer).is_err());
    }

    #[test]
    fn statuses_have_the_expected_mutability() {
        assert!(PackageStatus::Draft.accepts_content_edits());
        for status in [
            PackageStatus::Validated,
            PackageStatus::Approved,
            PackageStatus::Published,
            PackageStatus::Deprecated,
        ] {
            assert!(!status.accepts_content_edits());
        }
        assert!(PackageStatus::Published.is_immutable());
        assert!(!PackageStatus::Validated.is_immutable());
    }
}
