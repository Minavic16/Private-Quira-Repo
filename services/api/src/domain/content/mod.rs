//! Canonical content engine contract, validation, lifecycle and diffing.
//!
//! The content engine is deliberately separate from learner state. It produces
//! validated, approved, immutable package versions; the Learning Engine decides
//! how a learner moves through them.

pub mod lifecycle;
pub mod model;
pub mod validation;

pub use lifecycle::{
    ActorKind, ChangeKind, ContentActor, FieldChange, PackageDiff, PackageStatus, diff_packages,
    ensure_approvable, ensure_deprecatable, ensure_publishable, ensure_transition,
};
pub use model::{
    AccessibilityMetadata, ActorRef, ActorRole, AiAssistance, Asset, BranchCondition,
    CONTENT_CONTRACT_VERSION, CONTENT_DELIVERY_SCHEMA_VERSION, CONTENT_PACKAGE_SCHEMA_VERSION,
    CONTENT_VALIDATOR_VERSION, CompletionCriterion, CompletionPolicy, ContentPackage, Dependency,
    DependencyKind, ExternalReference, FeedbackPolicy, FeedbackRule, Lesson, LessonPrerequisite,
    LessonStep, License, PackageKind, PackageProvenance, PrerequisiteKind, QuestionCriterion,
    QuestionDefinition, RemediationRef, ReviewDecision, ReviewRecord, SourceProvenance, StepType,
    hash_bytes, hash_json, is_bcp47_locale, is_package_version, is_sha256_hex,
    parse_package_version, validate_actor_ref, validate_remediation, validate_source,
};
pub use validation::{
    CatalogSnapshot, ContentCatalog, Lookup, ObjectiveRecord, PublishedPackage, PublishedQuestion,
    Severity, SubjectRecord, TopicRecord, ValidationIssue, ValidationReport, validate_package,
};
