use serde::{Deserialize, Serialize};

use super::{
    error::{DomainError, require_non_empty},
    time::validate_rfc3339_utc,
};

/// Where an interpretation, hypothesis or finding came from. AI output is never
/// treated as a verified fact merely because it is structurally valid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OriginKind {
    Human,
    Ai,
    Deterministic,
    Imported,
}

impl OriginKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Human => "human",
            Self::Ai => "ai",
            Self::Deterministic => "deterministic",
            Self::Imported => "imported",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValidationStatus {
    Unvalidated,
    StructurallyValidated,
    HumanValidated,
    DeterministicallyValidated,
    Rejected,
}

impl ValidationStatus {
    pub fn is_conclusive(self) -> bool {
        matches!(
            self,
            Self::HumanValidated | Self::DeterministicallyValidated
        )
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unvalidated => "unvalidated",
            Self::StructurallyValidated => "structurally_validated",
            Self::HumanValidated => "human_validated",
            Self::DeterministicallyValidated => "deterministically_validated",
            Self::Rejected => "rejected",
        }
    }
}

/// The minimum provenance carried by every AI-influenced educational record.
/// Contract and prompt versions are independent of the provider and model.
///
/// Deserialization is routed through [`Provenance::new`] so a wire payload
/// cannot bypass the validation that constructors enforce.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "ProvenanceWire")]
pub struct Provenance {
    pub origin: OriginKind,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub contract_version: String,
    pub prompt_version: Option<String>,
    pub activity_id: Option<String>,
    pub created_at: String,
}

#[derive(Deserialize)]
struct ProvenanceWire {
    origin: OriginKind,
    provider: Option<String>,
    model: Option<String>,
    contract_version: String,
    prompt_version: Option<String>,
    activity_id: Option<String>,
    created_at: String,
}

impl TryFrom<ProvenanceWire> for Provenance {
    type Error = DomainError;

    fn try_from(wire: ProvenanceWire) -> Result<Self, Self::Error> {
        Self::new(
            wire.origin,
            wire.provider,
            wire.model,
            wire.contract_version,
            wire.prompt_version,
            wire.activity_id,
            wire.created_at,
        )
    }
}

impl Provenance {
    pub fn new(
        origin: OriginKind,
        provider: Option<String>,
        model: Option<String>,
        contract_version: impl Into<String>,
        prompt_version: Option<String>,
        activity_id: Option<String>,
        created_at: impl Into<String>,
    ) -> Result<Self, DomainError> {
        let contract_version = contract_version.into();
        let created_at = created_at.into();
        require_non_empty("contract_version", &contract_version)?;
        validate_rfc3339_utc(&created_at)?;

        if origin == OriginKind::Ai
            && (provider.as_deref().unwrap_or("").trim().is_empty()
                || model.as_deref().unwrap_or("").trim().is_empty())
        {
            return Err(DomainError::Invalid {
                field: "provider/model",
                reason: "AI provenance requires both provider and model identity".to_owned(),
            });
        }

        Ok(Self {
            origin,
            provider: provider.map(|value| value.trim().to_owned()),
            model: model.map(|value| value.trim().to_owned()),
            contract_version,
            prompt_version: prompt_version.map(|value| value.trim().to_owned()),
            activity_id: activity_id.map(|value| value.trim().to_owned()),
            created_at,
        })
    }

    pub fn human(contract_version: impl Into<String>, created_at: impl Into<String>) -> Self {
        Self {
            origin: OriginKind::Human,
            provider: None,
            model: None,
            contract_version: contract_version.into(),
            prompt_version: None,
            activity_id: None,
            created_at: created_at.into(),
        }
    }

    pub fn deterministic(
        contract_version: impl Into<String>,
        created_at: impl Into<String>,
    ) -> Self {
        Self {
            origin: OriginKind::Deterministic,
            provider: None,
            model: None,
            contract_version: contract_version.into(),
            prompt_version: None,
            activity_id: None,
            created_at: created_at.into(),
        }
    }

    pub fn ai(
        provider: impl Into<String>,
        model: impl Into<String>,
        contract_version: impl Into<String>,
        prompt_version: Option<String>,
        created_at: impl Into<String>,
    ) -> Result<Self, DomainError> {
        Self::new(
            OriginKind::Ai,
            Some(provider.into()),
            Some(model.into()),
            contract_version,
            prompt_version,
            None,
            created_at,
        )
    }

    pub fn validate(&self) -> Result<(), DomainError> {
        require_non_empty("contract_version", &self.contract_version)?;
        validate_rfc3339_utc(&self.created_at)?;
        if self.origin == OriginKind::Ai
            && (self.provider.as_deref().unwrap_or("").trim().is_empty()
                || self.model.as_deref().unwrap_or("").trim().is_empty())
        {
            return Err(DomainError::Invalid {
                field: "provider/model",
                reason: "AI provenance requires both provider and model identity".to_owned(),
            });
        }
        Ok(())
    }
}

/// Confidence is a calibrated statement of uncertainty, not a score. It is
/// optional because many deterministic observations do not need one.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Confidence(f32);

impl<'de> Deserialize<'de> for Confidence {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = f32::deserialize(deserializer)?;
        Self::new(value).map_err(serde::de::Error::custom)
    }
}

impl Confidence {
    pub fn new(value: f32) -> Result<Self, DomainError> {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err(DomainError::Invalid {
                field: "confidence",
                reason: "must be a finite number between 0 and 1".to_owned(),
            });
        }
        Ok(Self(value))
    }

    pub fn value(self) -> f32 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ai_provenance_requires_provider_and_model() {
        let error = Provenance::new(
            OriginKind::Ai,
            Some("provider".to_owned()),
            None,
            "quira.interpretation.v1",
            None,
            None,
            "2026-10-30T10:00:00Z",
        )
        .expect_err("missing model must fail");

        assert!(matches!(
            error,
            DomainError::Invalid {
                field: "provider/model",
                ..
            }
        ));
    }

    #[test]
    fn confidence_is_bounded() {
        assert!(Confidence::new(0.0).is_ok());
        assert!(Confidence::new(1.0).is_ok());
        assert!(Confidence::new(1.1).is_err());
        assert!(Confidence::new(f32::NAN).is_err());
    }

    #[test]
    fn timestamps_must_be_utc() {
        let error = Provenance::new(
            OriginKind::Human,
            None,
            None,
            "quira.evidence.v1",
            None,
            None,
            "2026-10-30T10:00:00+01:00",
        )
        .expect_err("non-UTC timestamp must fail");

        assert!(matches!(
            error,
            DomainError::Invalid {
                field: "timestamp",
                ..
            }
        ));
    }

    #[test]
    fn deserialization_cannot_bypass_ai_provenance_validation() {
        let error = serde_json::from_str::<Provenance>(
            r#"{
                "origin": "ai",
                "provider": "provider",
                "model": null,
                "contract_version": "quira.interpretation.v1",
                "prompt_version": null,
                "activity_id": null,
                "created_at": "2026-10-30T10:00:00Z"
            }"#,
        )
        .expect_err("missing model must fail during deserialization");

        assert!(error.to_string().contains("provider/model"));
    }

    #[test]
    fn valid_provenance_round_trips_through_json() {
        let provenance = Provenance::ai(
            "provider",
            "model",
            "quira.interpretation.v1",
            Some("prompt.v1".to_owned()),
            "2026-10-30T10:00:00Z",
        )
        .expect("valid AI provenance");

        let encoded = serde_json::to_string(&provenance).expect("serialize");
        let decoded: Provenance = serde_json::from_str(&encoded).expect("deserialize");
        assert_eq!(decoded, provenance);
    }

    #[test]
    fn confidence_deserialization_cannot_bypass_bounds() {
        assert!(serde_json::from_str::<Confidence>("1.1").is_err());
        assert!(serde_json::from_str::<Confidence>("-0.1").is_err());
        assert!(serde_json::from_str::<Confidence>("0.4").is_ok());
    }
}
