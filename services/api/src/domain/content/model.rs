//! Canonical content-package contract.
//!
//! A package is the unit of authoring, validation, approval, publishing,
//! delivery and rollback. The same types are used by the validator, the CLI,
//! the PostgreSQL adapter and the future lesson runtime. Published packages are
//! content-addressed: the hash covers the canonical package payload and excludes
//! lifecycle metadata that is added after authoring.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::domain::{
    DomainError,
    assessment::{AssessmentPurpose, QuestionType},
    curriculum::{AlignmentStatus, CognitiveDemand},
    dimension::MasteryDimension,
    error::require_non_empty,
    ids::EntityId,
    provenance::OriginKind,
    time::validate_rfc3339_utc,
};

pub const CONTENT_PACKAGE_SCHEMA_VERSION: &str = "quira.content.package.v1";
pub const CONTENT_DELIVERY_SCHEMA_VERSION: &str = "quira.content.delivery.v1";
pub const CONTENT_VALIDATOR_VERSION: &str = "quira.content.validator.v1";
pub const CONTENT_CONTRACT_VERSION: &str = "quira.content.v1";

/// The authored package types. A package may contain more than one kind of
/// artefact, but its declared kind controls which artefacts are mandatory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackageKind {
    TopicMetadata,
    ObjectiveSet,
    Lesson,
    Assessment,
    Remediation,
    AssetManifest,
}

impl PackageKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TopicMetadata => "topic_metadata",
            Self::ObjectiveSet => "objective_set",
            Self::Lesson => "lesson",
            Self::Assessment => "assessment",
            Self::Remediation => "remediation",
            Self::AssetManifest => "asset_manifest",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "topic_metadata" => Some(Self::TopicMetadata),
            "objective_set" => Some(Self::ObjectiveSet),
            "lesson" => Some(Self::Lesson),
            "assessment" => Some(Self::Assessment),
            "remediation" => Some(Self::Remediation),
            "asset_manifest" => Some(Self::AssetManifest),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct License {
    pub identifier: String,
    pub note: String,
    pub redistribution_allowed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActorRole {
    Author,
    Reviewer,
    Publisher,
    Administrator,
}

impl ActorRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Author => "author",
            Self::Reviewer => "reviewer",
            Self::Publisher => "publisher",
            Self::Administrator => "administrator",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActorRef {
    pub actor_id: String,
    pub role: ActorRole,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceProvenance {
    pub source_id: EntityId,
    pub publisher: String,
    pub version: String,
    pub retrieved_at: String,
    pub content_hash: String,
    pub license_note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AiAssistance {
    pub provider: String,
    pub model: String,
    pub prompt_version: String,
    pub contract_version: String,
    pub human_reviewed: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalReference {
    pub system: String,
    pub external_id: String,
    pub mapping_status: AlignmentStatus,
    pub confidence: Option<f64>,
    pub evidence: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewDecision {
    Approved,
    ChangesRequested,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewRecord {
    pub actor_id: String,
    pub role: ActorRole,
    pub reviewed_at: String,
    pub decision: ReviewDecision,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageProvenance {
    pub sources: Vec<SourceProvenance>,
    pub authors: Vec<ActorRef>,
    pub reviewers: Vec<ActorRef>,
    #[serde(default)]
    pub ai_assistance: Vec<AiAssistance>,
    #[serde(default)]
    pub transformations: Vec<String>,
    pub redistribution_basis: String,
    #[serde(default)]
    pub external_references: Vec<ExternalReference>,
    #[serde(default)]
    pub review_history: Vec<ReviewRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DependencyKind {
    Package,
    Subject,
    Topic,
    Objective,
    QuestionVersion,
    Asset,
    Schema,
}

impl DependencyKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Package => "package",
            Self::Subject => "subject",
            Self::Topic => "topic",
            Self::Objective => "objective",
            Self::QuestionVersion => "question_version",
            Self::Asset => "asset",
            Self::Schema => "schema",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "package" => Some(Self::Package),
            "subject" => Some(Self::Subject),
            "topic" => Some(Self::Topic),
            "objective" => Some(Self::Objective),
            "question_version" => Some(Self::QuestionVersion),
            "asset" => Some(Self::Asset),
            "schema" => Some(Self::Schema),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dependency {
    pub kind: DependencyKind,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default = "default_true")]
    pub required: bool,
}

fn default_true() -> bool {
    true
}

impl Dependency {
    pub fn key(&self) -> String {
        format!(
            "{}:{}:{}",
            self.kind.as_str(),
            self.id,
            self.version.as_deref().unwrap_or("")
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepType {
    Orient,
    Activate,
    Explain,
    Visual,
    WorkedExample,
    GuidedPractice,
    Check,
    IndependentPractice,
    Reflect,
    Retrieval,
}

impl StepType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Orient => "orient",
            Self::Activate => "activate",
            Self::Explain => "explain",
            Self::Visual => "visual",
            Self::WorkedExample => "worked_example",
            Self::GuidedPractice => "guided_practice",
            Self::Check => "check",
            Self::IndependentPractice => "independent_practice",
            Self::Reflect => "reflect",
            Self::Retrieval => "retrieval",
        }
    }

    pub fn produces_practice(self) -> bool {
        matches!(
            self,
            Self::GuidedPractice | Self::Check | Self::IndependentPractice | Self::Retrieval
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackPolicy {
    None,
    Correctness,
    AnswerResponsive,
}

impl FeedbackPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Correctness => "correctness",
            Self::AnswerResponsive => "answer_responsive",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BranchCondition {
    pub condition: String,
    pub target_step_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LessonStep {
    pub step_id: String,
    pub step_type: StepType,
    pub purpose: String,
    pub objective_ids: Vec<EntityId>,
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_intent: Option<String>,
    pub feedback_policy: FeedbackPolicy,
    #[serde(default)]
    pub asset_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transcript: Option<String>,
    #[serde(default)]
    pub branch_conditions: Vec<BranchCondition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question_local_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrerequisiteKind {
    Objective,
    Lesson,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LessonPrerequisite {
    pub kind: PrerequisiteKind,
    pub id: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CompletionCriterion {
    ViewedRequiredSteps,
    CompletedRequiredSteps,
    CompletedRequiredChecks,
}

impl CompletionCriterion {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ViewedRequiredSteps => "viewed_required_steps",
            Self::CompletedRequiredSteps => "completed_required_steps",
            Self::CompletedRequiredChecks => "completed_required_checks",
        }
    }
}

/// Completion is deliberately not mastery. The policy records what the lesson
/// runtime may mark as finished; evidence and mastery remain separate records.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompletionPolicy {
    pub criterion: CompletionCriterion,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AccessibilityMetadata {
    pub summary: String,
    #[serde(default)]
    pub accommodations: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub lesson_id: String,
    pub title: String,
    pub objective_ids: Vec<EntityId>,
    pub estimated_minutes: u32,
    #[serde(default)]
    pub prerequisites: Vec<LessonPrerequisite>,
    pub steps: Vec<LessonStep>,
    pub accessibility: AccessibilityMetadata,
    pub completion_policy: CompletionPolicy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestionCriterion {
    pub dimension: MasteryDimension,
    pub criterion: String,
    #[serde(default = "default_true")]
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeedbackRule {
    pub answer_class: String,
    pub message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub misconception_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RemediationRef {
    pub remediation_id: String,
    pub objective_ids: Vec<EntityId>,
    #[serde(default)]
    pub lesson_ids: Vec<String>,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestionDefinition {
    pub local_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question_version_id: Option<EntityId>,
    pub question_key: String,
    pub objective_id: EntityId,
    pub assessment_purpose: AssessmentPurpose,
    pub expected_evidence: String,
    pub question_type: QuestionType,
    pub stem: String,
    pub acceptable_answers: Vec<String>,
    pub answer_key: Vec<String>,
    pub cognitive_demand: CognitiveDemand,
    pub task_complexity: u8,
    pub complexity_rationale: String,
    pub feedback: Vec<FeedbackRule>,
    pub criteria: Vec<QuestionCriterion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remediation: Option<RemediationRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
}

impl QuestionDefinition {
    pub fn canonical_value(&self) -> Result<Value, DomainError> {
        let mut value = serde_json::to_value(self).map_err(|error| DomainError::Invalid {
            field: "question",
            reason: error.to_string(),
        })?;
        if let Value::Object(map) = &mut value {
            map.remove("content_hash");
        }
        Ok(canonicalize(value))
    }

    pub fn compute_content_hash(&self) -> Result<String, DomainError> {
        Ok(hash_json(&self.canonical_value()?))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asset {
    pub asset_id: String,
    pub content_hash: String,
    pub media_type: String,
    pub byte_size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alt_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transcript: Option<String>,
    pub license_note: String,
    pub source_id: EntityId,
    pub storage_key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContentPackage {
    pub schema_version: String,
    pub package_id: EntityId,
    pub package_version: String,
    pub package_kind: PackageKind,
    pub title: String,
    pub description: String,
    pub exam_context: String,
    pub subject_ids: Vec<EntityId>,
    pub topic_ids: Vec<EntityId>,
    pub objective_ids: Vec<EntityId>,
    pub locale: String,
    pub license: License,
    pub provenance: PackageProvenance,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    #[serde(default)]
    pub lessons: Vec<Lesson>,
    #[serde(default)]
    pub questions: Vec<QuestionDefinition>,
    #[serde(default)]
    pub assets: Vec<Asset>,
    #[serde(default)]
    pub remediation: Vec<RemediationRef>,
    pub created_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub approved_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deprecated_at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deprecation_reason: Option<String>,
}

impl ContentPackage {
    pub fn parse(json: &str) -> Result<Self, DomainError> {
        serde_json::from_str(json).map_err(|error| DomainError::Invalid {
            field: "package",
            reason: error.to_string(),
        })
    }

    pub fn from_value(value: Value) -> Result<Self, DomainError> {
        serde_json::from_value(value).map_err(|error| DomainError::Invalid {
            field: "package",
            reason: error.to_string(),
        })
    }

    pub fn to_canonical_json(&self) -> Result<String, DomainError> {
        serde_json::to_string(&self.canonical_value()?).map_err(|error| DomainError::Invalid {
            field: "package",
            reason: error.to_string(),
        })
    }

    /// Canonical JSON removes lifecycle metadata and content_hash, then sorts
    /// object keys recursively. Array order remains meaningful (lesson steps,
    /// dependencies and question ordering are authored decisions).
    pub fn canonical_value(&self) -> Result<Value, DomainError> {
        let mut value = serde_json::to_value(self).map_err(|error| DomainError::Invalid {
            field: "package",
            reason: error.to_string(),
        })?;
        if let Value::Object(map) = &mut value {
            for key in [
                "content_hash",
                "approved_at",
                "approved_by",
                "published_at",
                "published_by",
                "deprecated_at",
                "deprecation_reason",
            ] {
                map.remove(key);
            }
        }
        Ok(canonicalize(value))
    }

    pub fn compute_content_hash(&self) -> Result<String, DomainError> {
        Ok(hash_json(&self.canonical_value()?))
    }

    /// Sets the content hash on an authored package. This is the only mutation
    /// the validator performs on a draft package.
    pub fn seal(&mut self) -> Result<(), DomainError> {
        self.content_hash = Some(self.compute_content_hash()?);
        Ok(())
    }

    pub fn verify_content_hash(&self) -> Result<bool, DomainError> {
        let Some(expected) = &self.content_hash else {
            return Ok(false);
        };
        Ok(expected == &self.compute_content_hash()?)
    }

    pub fn question(&self, local_id: &str) -> Option<&QuestionDefinition> {
        self.questions
            .iter()
            .find(|question| question.local_id == local_id)
    }

    pub fn lesson(&self, lesson_id: &str) -> Option<&Lesson> {
        self.lessons
            .iter()
            .find(|lesson| lesson.lesson_id == lesson_id)
    }

    pub fn all_steps(&self) -> impl Iterator<Item = (&Lesson, &LessonStep)> {
        self.lessons
            .iter()
            .flat_map(|lesson| lesson.steps.iter().map(move |step| (lesson, step)))
    }

    pub fn question_version_ids(&self) -> Vec<String> {
        self.questions
            .iter()
            .filter_map(|question| {
                question
                    .question_version_id
                    .as_ref()
                    .map(|id| id.as_str().to_owned())
            })
            .collect()
    }
}

fn canonicalize(value: Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.into_iter()
                .map(|(key, value)| (key, canonicalize(value)))
                .collect(),
        ),
        Value::Array(values) => Value::Array(values.into_iter().map(canonicalize).collect()),
        other => other,
    }
}

pub fn hash_json(value: &Value) -> String {
    let canonical = serde_json::to_string(value).expect("canonical JSON values are serializable");
    hash_bytes(canonical.as_bytes())
}

pub fn hash_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub fn is_package_version(value: &str) -> bool {
    parse_package_version(value).is_some()
}

pub fn parse_package_version(value: &str) -> Option<(u64, u64, u64)> {
    let mut parts = value.split('.');
    let major = parse_version_part(parts.next()?)?;
    let minor = parse_version_part(parts.next()?)?;
    let patch = parse_version_part(parts.next()?)?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn parse_version_part(value: &str) -> Option<u64> {
    if value.is_empty() || (value.len() > 1 && value.starts_with('0')) {
        return None;
    }
    value.parse().ok()
}

/// Basic BCP 47 shape validation without pulling a locale crate into the
/// domain. It accepts language[-script][-region][-variant]* with the common
/// two/three-letter and numeric forms.
pub fn is_bcp47_locale(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    if parts.is_empty() {
        return false;
    }
    let language = parts[0];
    if !(2..=3).contains(&language.len())
        || !language.bytes().all(|byte| byte.is_ascii_alphabetic())
    {
        return false;
    }

    let mut index = 1;
    if parts
        .get(index)
        .is_some_and(|part| part.len() == 4 && part.bytes().all(|byte| byte.is_ascii_alphabetic()))
    {
        index += 1;
    }
    if let Some(part) = parts.get(index) {
        let region_ok = (part.len() == 2 && part.bytes().all(|byte| byte.is_ascii_alphabetic()))
            || (part.len() == 3 && part.bytes().all(|byte| byte.is_ascii_digit()));
        if region_ok {
            index += 1;
        }
    }
    parts[index..].iter().all(|part| {
        (1..=8).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
    })
}

pub fn validate_actor_ref(actor: &ActorRef) -> Result<(), DomainError> {
    require_non_empty("actor_id", &actor.actor_id)?;
    if actor.actor_id.len() > 200 {
        return Err(DomainError::Invalid {
            field: "actor_id",
            reason: "must contain at most 200 characters".to_owned(),
        });
    }
    Ok(())
}

pub fn validate_source(source: &SourceProvenance) -> Result<(), DomainError> {
    require_non_empty("publisher", &source.publisher)?;
    require_non_empty("version", &source.version)?;
    require_non_empty("license_note", &source.license_note)?;
    validate_rfc3339_utc(&source.retrieved_at)?;
    if !is_sha256_hex(&source.content_hash) {
        return Err(DomainError::Invalid {
            field: "source.content_hash",
            reason: "expected a lowercase SHA-256 hex digest".to_owned(),
        });
    }
    Ok(())
}

pub fn validate_remediation(remediation: &RemediationRef) -> Result<(), DomainError> {
    require_non_empty("remediation_id", &remediation.remediation_id)?;
    require_non_empty("description", &remediation.description)?;
    if remediation.objective_ids.is_empty() {
        return Err(DomainError::Required {
            field: "remediation.objective_ids",
        });
    }
    Ok(())
}

pub fn origin_is_human(origin: OriginKind) -> bool {
    matches!(origin, OriginKind::Human | OriginKind::Deterministic)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn package_json() -> String {
        serde_json::json!({
            "schema_version": CONTENT_PACKAGE_SCHEMA_VERSION,
            "package_id": "0191f000-0000-7000-8000-000000000001",
            "package_version": "1.0.0",
            "package_kind": "lesson",
            "title": "Synthetic fractions lesson",
            "description": "A synthetic package used to prove the contract.",
            "exam_context": "synthetic",
            "subject_ids": ["0191f000-0000-7000-8000-000000000002"],
            "topic_ids": ["0191f000-0000-7000-8000-000000000003"],
            "objective_ids": ["0191f000-0000-7000-8000-000000000004"],
            "locale": "en-NG",
            "license": {
                "identifier": "CC-BY-4.0",
                "note": "Synthetic fixture; not curriculum content.",
                "redistribution_allowed": true
            },
            "provenance": {
                "sources": [{
                    "source_id": "0191f000-0000-7000-8000-000000000005",
                    "publisher": "Synthetic source",
                    "version": "1",
                    "retrieved_at": "2026-11-28T10:00:00Z",
                    "content_hash": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                    "license_note": "Synthetic fixture"
                }],
                "authors": [{"actor_id": "author-1", "role": "author"}],
                "reviewers": [{"actor_id": "reviewer-1", "role": "reviewer"}],
                "ai_assistance": [],
                "transformations": [],
                "redistribution_basis": "Synthetic fixture",
                "external_references": [],
                "review_history": []
            },
            "dependencies": [],
            "lessons": [],
            "questions": [],
            "assets": [],
            "remediation": [],
            "created_at": "2026-11-28T10:00:00Z"
        })
        .to_string()
    }

    #[test]
    fn package_round_trips_and_seals_deterministically() {
        let mut package = ContentPackage::parse(&package_json()).expect("fixture must parse");
        package.seal().expect("package must seal");
        let first = package.content_hash.clone().expect("hash");

        let mut reordered: Value =
            serde_json::from_str(&package_json()).expect("fixture JSON must parse");
        let object = reordered.as_object_mut().expect("object");
        let title = object.remove("title").expect("title");
        object.insert("title".to_owned(), title);
        let mut reordered = ContentPackage::from_value(reordered).expect("reordered package");
        reordered.seal().expect("reordered package must seal");

        assert_eq!(first, reordered.content_hash.expect("hash"));
        assert!(package.verify_content_hash().expect("verification"));
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let mut value: Value = serde_json::from_str(&package_json()).expect("JSON");
        value
            .as_object_mut()
            .expect("object")
            .insert("misc".to_owned(), Value::Bool(true));
        assert!(ContentPackage::from_value(value).is_err());
    }

    #[test]
    fn package_versions_are_strict_semver() {
        assert!(is_package_version("1.0.0"));
        assert!(is_package_version("12.3.4"));
        assert!(!is_package_version("1.0"));
        assert!(!is_package_version("01.0.0"));
        assert!(!is_package_version("1.0.0-beta"));
    }

    #[test]
    fn locales_are_bcp47_shaped() {
        for locale in ["en", "en-NG", "zh-Hans-CN", "pt-BR"] {
            assert!(is_bcp47_locale(locale), "{locale} should be accepted");
        }
        for locale in ["", "e", "english", "en_ng", "en-"] {
            assert!(!is_bcp47_locale(locale), "{locale} should be rejected");
        }
    }

    #[test]
    fn content_hash_changes_when_content_changes() {
        let mut package = ContentPackage::parse(&package_json()).expect("fixture");
        package.seal().expect("seal");
        let original = package.content_hash.clone().expect("hash");
        package.title = "Different title".to_owned();
        package.seal().expect("reseal");
        assert_ne!(original, package.content_hash.expect("hash"));
    }

    #[test]
    fn lifecycle_metadata_is_outside_the_content_hash() {
        let mut package = ContentPackage::parse(&package_json()).expect("fixture");
        package.seal().expect("seal");
        let original = package.content_hash.clone().expect("hash");
        package.approved_at = Some("2026-11-29T10:00:00Z".to_owned());
        package.approved_by = Some("reviewer-1".to_owned());
        assert_eq!(original, package.compute_content_hash().expect("hash"));
    }
}
