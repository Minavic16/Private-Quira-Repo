use thiserror::Error;

/// Validation and invariant failures raised by the domain. These are not HTTP
/// errors; the transport layer maps them to stable Problem Details codes.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DomainError {
    #[error("{field} is required")]
    Required { field: &'static str },

    #[error("{field}: {reason}")]
    Invalid { field: &'static str, reason: String },

    #[error("invalid {entity} transition from {from} to {to}")]
    InvalidTransition {
        entity: &'static str,
        from: String,
        to: String,
    },

    #[error("insufficient evidence for {context}")]
    InsufficientEvidence { context: &'static str },

    #[error("conflicting evidence for {context}")]
    ConflictingEvidence { context: &'static str },

    #[error("an AI-generated conclusion requires human validation")]
    UnvalidatedAiConclusion,

    #[error("at least two independent evidence records are required for mastery")]
    InsufficientMasteryEvidence,

    #[error("mastery criteria are required for an objective")]
    MissingMasteryCriteria,
}

pub(crate) fn require_non_empty(field: &'static str, value: &str) -> Result<(), DomainError> {
    if value.trim().is_empty() {
        return Err(DomainError::Required { field });
    }
    Ok(())
}

pub(crate) fn require_max_chars(
    field: &'static str,
    value: &str,
    max: usize,
) -> Result<(), DomainError> {
    if value.chars().count() > max {
        return Err(DomainError::Invalid {
            field,
            reason: format!("must contain at most {max} characters"),
        });
    }
    Ok(())
}

pub(crate) fn require_range<T>(
    field: &'static str,
    value: T,
    minimum: T,
    maximum: T,
) -> Result<(), DomainError>
where
    T: PartialOrd + Copy + std::fmt::Display,
{
    if value < minimum || value > maximum {
        return Err(DomainError::Invalid {
            field,
            reason: format!("must be between {minimum} and {maximum}"),
        });
    }
    Ok(())
}
