//! Deterministic content-package validation.
//!
//! The validator is deliberately independent of SQL. Callers load a
//! [`CatalogSnapshot`] from PostgreSQL, a fixture or an authoring catalogue and
//! run the same rules everywhere. Missing catalogue data is an error when the
//! catalogue is authoritative, and an explicit warning when validation is run
//! offline.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::domain::{curriculum::AlignmentStatus, ids::EntityId, time::validate_rfc3339_utc};

use super::model::{
    CONTENT_PACKAGE_SCHEMA_VERSION, CONTENT_VALIDATOR_VERSION, ContentPackage, Dependency,
    DependencyKind, FeedbackPolicy, PackageKind, QuestionDefinition, RemediationRef, StepType,
    is_bcp47_locale, is_package_version, is_sha256_hex, validate_actor_ref, validate_remediation,
    validate_source,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationIssue {
    pub code: String,
    pub path: String,
    pub message: String,
    pub severity: Severity,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationReport {
    pub package_id: EntityId,
    pub package_version: String,
    pub schema_version: String,
    pub content_hash: String,
    pub validator_version: String,
    pub valid: bool,
    pub issues: Vec<ValidationIssue>,
}

impl ValidationReport {
    pub fn errors(&self) -> impl Iterator<Item = &ValidationIssue> {
        self.issues
            .iter()
            .filter(|issue| issue.severity == Severity::Error)
    }

    pub fn warnings(&self) -> impl Iterator<Item = &ValidationIssue> {
        self.issues
            .iter()
            .filter(|issue| issue.severity == Severity::Warning)
    }

    pub fn error_count(&self) -> usize {
        self.errors().count()
    }

    pub fn warning_count(&self) -> usize {
        self.warnings().count()
    }

    pub fn has_code(&self, code: &str) -> bool {
        self.issues.iter().any(|issue| issue.code == code)
    }

    pub fn codes(&self) -> Vec<&str> {
        self.issues
            .iter()
            .map(|issue| issue.code.as_str())
            .collect()
    }
}

/// The result of a catalogue lookup. `Unavailable` is distinct from `Missing`:
/// offline validation must not pretend that a missing database row was checked.
#[derive(Debug, Clone, PartialEq)]
pub enum Lookup<T> {
    Found(T),
    Missing,
    Unavailable,
}

impl<T> Lookup<T> {
    pub fn found(self) -> Option<T> {
        match self {
            Self::Found(value) => Some(value),
            Self::Missing | Self::Unavailable => None,
        }
    }

    pub fn map<U>(self, map: impl FnOnce(T) -> U) -> Lookup<U> {
        match self {
            Self::Found(value) => Lookup::Found(map(value)),
            Self::Missing => Lookup::Missing,
            Self::Unavailable => Lookup::Unavailable,
        }
    }

    pub fn is_unavailable(&self) -> bool {
        matches!(self, Self::Unavailable)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubjectRecord {
    pub subject_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicRecord {
    pub topic_id: String,
    pub subject_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectiveRecord {
    pub objective_id: String,
    pub topic_id: String,
    pub subject_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedQuestion {
    pub question_version_id: String,
    pub objective_id: String,
    pub content_hash: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PublishedPackage {
    pub package: ContentPackage,
}

pub trait ContentCatalog {
    fn source(&self, id: &str) -> Lookup<()>;
    fn subject(&self, id: &str) -> Lookup<SubjectRecord>;
    fn topic(&self, id: &str) -> Lookup<TopicRecord>;
    fn objective(&self, id: &str) -> Lookup<ObjectiveRecord>;
    fn question_version(&self, id: &str) -> Lookup<PublishedQuestion>;
    fn asset(&self, id: &str) -> Lookup<String>;
    fn package(&self, id: &str, version: &str) -> Lookup<PublishedPackage>;
}

/// A complete catalogue snapshot. PostgreSQL loads one inside a transaction so
/// validation sees a consistent view of curriculum, questions, assets and
/// published packages.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CatalogSnapshot {
    pub unavailable: bool,
    pub sources: HashMap<String, ()>,
    pub subjects: HashMap<String, SubjectRecord>,
    pub topics: HashMap<String, TopicRecord>,
    pub objectives: HashMap<String, ObjectiveRecord>,
    pub questions: HashMap<String, PublishedQuestion>,
    pub assets: HashMap<String, String>,
    pub packages: HashMap<(String, String), PublishedPackage>,
}

impl CatalogSnapshot {
    pub fn unavailable() -> Self {
        Self {
            unavailable: true,
            ..Self::default()
        }
    }

    pub fn empty() -> Self {
        Self::default()
    }

    pub fn insert_source(&mut self, id: impl Into<String>) {
        self.sources.insert(id.into(), ());
    }

    pub fn insert_subject(&mut self, id: impl Into<String>) {
        let id = id.into();
        self.subjects
            .insert(id.clone(), SubjectRecord { subject_id: id });
    }

    pub fn insert_topic(&mut self, id: impl Into<String>, subject_id: impl Into<String>) {
        let id = id.into();
        self.topics.insert(
            id.clone(),
            TopicRecord {
                topic_id: id,
                subject_id: subject_id.into(),
            },
        );
    }

    pub fn insert_objective(
        &mut self,
        id: impl Into<String>,
        topic_id: impl Into<String>,
        subject_id: impl Into<String>,
    ) {
        let id = id.into();
        self.objectives.insert(
            id.clone(),
            ObjectiveRecord {
                objective_id: id,
                topic_id: topic_id.into(),
                subject_id: subject_id.into(),
            },
        );
    }

    pub fn insert_question_version(
        &mut self,
        id: impl Into<String>,
        objective_id: impl Into<String>,
        content_hash: impl Into<String>,
    ) {
        let id = id.into();
        self.questions.insert(
            id.clone(),
            PublishedQuestion {
                question_version_id: id,
                objective_id: objective_id.into(),
                content_hash: content_hash.into(),
            },
        );
    }

    pub fn insert_asset(&mut self, id: impl Into<String>, content_hash: impl Into<String>) {
        self.assets.insert(id.into(), content_hash.into());
    }

    pub fn insert_package(&mut self, package: ContentPackage) {
        self.packages.insert(
            (
                package.package_id.as_str().to_owned(),
                package.package_version.clone(),
            ),
            PublishedPackage { package },
        );
    }
}

impl ContentCatalog for CatalogSnapshot {
    fn source(&self, id: &str) -> Lookup<()> {
        if self.unavailable {
            return Lookup::Unavailable;
        }
        match self.sources.get(id) {
            Some(()) => Lookup::Found(()),
            None => Lookup::Missing,
        }
    }

    fn subject(&self, id: &str) -> Lookup<SubjectRecord> {
        if self.unavailable {
            return Lookup::Unavailable;
        }
        match self.subjects.get(id) {
            Some(value) => Lookup::Found(value.clone()),
            None => Lookup::Missing,
        }
    }

    fn topic(&self, id: &str) -> Lookup<TopicRecord> {
        if self.unavailable {
            return Lookup::Unavailable;
        }
        match self.topics.get(id) {
            Some(value) => Lookup::Found(value.clone()),
            None => Lookup::Missing,
        }
    }

    fn objective(&self, id: &str) -> Lookup<ObjectiveRecord> {
        if self.unavailable {
            return Lookup::Unavailable;
        }
        match self.objectives.get(id) {
            Some(value) => Lookup::Found(value.clone()),
            None => Lookup::Missing,
        }
    }

    fn question_version(&self, id: &str) -> Lookup<PublishedQuestion> {
        if self.unavailable {
            return Lookup::Unavailable;
        }
        match self.questions.get(id) {
            Some(value) => Lookup::Found(value.clone()),
            None => Lookup::Missing,
        }
    }

    fn asset(&self, id: &str) -> Lookup<String> {
        if self.unavailable {
            return Lookup::Unavailable;
        }
        match self.assets.get(id) {
            Some(value) => Lookup::Found(value.clone()),
            None => Lookup::Missing,
        }
    }

    fn package(&self, id: &str, version: &str) -> Lookup<PublishedPackage> {
        if self.unavailable {
            return Lookup::Unavailable;
        }
        match self.packages.get(&(id.to_owned(), version.to_owned())) {
            Some(value) => Lookup::Found(value.clone()),
            None => Lookup::Missing,
        }
    }
}

pub fn validate_package(
    package: &ContentPackage,
    catalog: &dyn ContentCatalog,
) -> ValidationReport {
    let mut validator = Validator {
        package,
        catalog,
        issues: Vec::new(),
        reported_cycles: HashSet::new(),
    };
    validator.run();
    validator.finish()
}

struct Validator<'a> {
    package: &'a ContentPackage,
    catalog: &'a dyn ContentCatalog,
    issues: Vec<ValidationIssue>,
    reported_cycles: HashSet<String>,
}

impl<'a> Validator<'a> {
    fn run(&mut self) {
        self.check_contract();
        self.check_content_hash();
        self.check_license_and_provenance();
        self.check_scope();
        self.check_dependencies();
        self.check_lessons();
        self.check_questions();
        self.check_assets();
        self.check_remediation();
        self.check_package_kind();
        self.check_coverage();
    }

    fn finish(mut self) -> ValidationReport {
        let content_hash = self
            .package
            .compute_content_hash()
            .unwrap_or_else(|_| String::new());
        self.issues.sort_by(|left, right| {
            severity_rank(left.severity)
                .cmp(&severity_rank(right.severity))
                .then_with(|| left.path.cmp(&right.path))
                .then_with(|| left.code.cmp(&right.code))
                .then_with(|| left.message.cmp(&right.message))
        });
        let valid = !self
            .issues
            .iter()
            .any(|issue| issue.severity == Severity::Error);
        ValidationReport {
            package_id: self.package.package_id.clone(),
            package_version: self.package.package_version.clone(),
            schema_version: self.package.schema_version.clone(),
            content_hash,
            validator_version: CONTENT_VALIDATOR_VERSION.to_owned(),
            valid,
            issues: self.issues,
        }
    }

    fn error(&mut self, code: &str, path: impl Into<String>, message: impl Into<String>) {
        self.issues.push(ValidationIssue {
            code: code.to_owned(),
            path: path.into(),
            message: message.into(),
            severity: Severity::Error,
        });
    }

    fn warning(&mut self, code: &str, path: impl Into<String>, message: impl Into<String>) {
        self.issues.push(ValidationIssue {
            code: code.to_owned(),
            path: path.into(),
            message: message.into(),
            severity: Severity::Warning,
        });
    }

    fn check_contract(&mut self) {
        if self.package.schema_version != CONTENT_PACKAGE_SCHEMA_VERSION {
            self.error(
                "unsupported_schema_version",
                "schema_version",
                format!(
                    "expected {}, found {}",
                    CONTENT_PACKAGE_SCHEMA_VERSION, self.package.schema_version
                ),
            );
        }
        if !is_package_version(&self.package.package_version) {
            self.error(
                "invalid_package_version",
                "package_version",
                "expected a strict major.minor.patch version",
            );
        }
        self.check_text("title", &self.package.title, 240);
        self.check_text("description", &self.package.description, 4_000);
        self.check_text("exam_context", &self.package.exam_context, 160);
        if !is_bcp47_locale(&self.package.locale) {
            self.error(
                "invalid_locale",
                "locale",
                "expected a BCP 47 language tag such as en-NG",
            );
        }
        if let Err(error) = validate_rfc3339_utc(&self.package.created_at) {
            self.error("invalid_created_at", "created_at", error.to_string());
        }
    }

    fn check_content_hash(&mut self) {
        let Some(expected) = &self.package.content_hash else {
            self.warning(
                "content_hash_missing",
                "content_hash",
                "the package has not been sealed; run build or validate --seal",
            );
            return;
        };
        if !is_sha256_hex(expected) {
            self.error(
                "invalid_content_hash",
                "content_hash",
                "expected a lowercase SHA-256 hex digest",
            );
            return;
        }
        match self.package.compute_content_hash() {
            Ok(actual) if &actual == expected => {}
            Ok(actual) => self.error(
                "content_hash_mismatch",
                "content_hash",
                format!("declared {expected}, computed {actual}"),
            ),
            Err(error) => self.error("content_hash_error", "content_hash", error.to_string()),
        }
    }

    fn check_license_and_provenance(&mut self) {
        self.check_text("license.identifier", &self.package.license.identifier, 160);
        self.check_text("license.note", &self.package.license.note, 1_000);

        let provenance = &self.package.provenance;
        self.check_text(
            "provenance.redistribution_basis",
            &provenance.redistribution_basis,
            1_000,
        );

        if provenance.sources.is_empty() {
            self.error(
                "missing_provenance_source",
                "provenance.sources",
                "at least one curriculum source is required",
            );
        }
        for (index, source) in provenance.sources.iter().enumerate() {
            let path = format!("provenance.sources[{index}]");
            if let Err(error) = validate_source(source) {
                self.error("invalid_provenance_source", &path, error.to_string());
            }
            self.require_catalog(
                &path,
                "missing_provenance_source",
                self.catalog.source(source.source_id.as_str()),
                "curriculum source",
            );
        }

        if provenance.authors.is_empty() {
            self.error(
                "missing_author",
                "provenance.authors",
                "at least one author is required",
            );
        }
        for (index, actor) in provenance.authors.iter().enumerate() {
            let path = format!("provenance.authors[{index}]");
            if let Err(error) = validate_actor_ref(actor) {
                self.error("invalid_author", &path, error.to_string());
            }
        }
        if provenance.reviewers.is_empty() {
            self.error(
                "missing_reviewer",
                "provenance.reviewers",
                "validation requires at least one named reviewer",
            );
        }
        for (index, actor) in provenance.reviewers.iter().enumerate() {
            let path = format!("provenance.reviewers[{index}]");
            if let Err(error) = validate_actor_ref(actor) {
                self.error("invalid_reviewer", &path, error.to_string());
            }
        }

        for (index, assistance) in provenance.ai_assistance.iter().enumerate() {
            let path = format!("provenance.ai_assistance[{index}]");
            for (field, value) in [
                ("provider", assistance.provider.as_str()),
                ("model", assistance.model.as_str()),
                ("prompt_version", assistance.prompt_version.as_str()),
                ("contract_version", assistance.contract_version.as_str()),
            ] {
                self.check_text(&format!("{path}.{field}"), value, 240);
            }
            if !assistance.human_reviewed {
                self.error(
                    "ai_content_not_reviewed",
                    &path,
                    "AI-assisted content must be reviewed by a human before validation",
                );
            }
        }

        for (index, transformation) in provenance.transformations.iter().enumerate() {
            self.check_text(
                &format!("provenance.transformations[{index}]"),
                transformation,
                1_000,
            );
        }

        for (index, reference) in provenance.external_references.iter().enumerate() {
            let path = format!("provenance.external_references[{index}]");
            self.check_text(&format!("{path}.system"), &reference.system, 80);
            self.check_text(&format!("{path}.external_id"), &reference.external_id, 240);
            if let Some(confidence) = reference.confidence
                && (!confidence.is_finite() || !(0.0..=1.0).contains(&confidence))
            {
                self.error(
                    "invalid_confidence",
                    &path,
                    "confidence must be a finite number between 0 and 1",
                );
            }
            if reference.mapping_status == AlignmentStatus::Verified {
                if reference.confidence.is_none() {
                    self.error(
                        "verified_reference_without_confidence",
                        &path,
                        "a verified external mapping requires confidence",
                    );
                }
                if reference
                    .evidence
                    .as_deref()
                    .unwrap_or("")
                    .trim()
                    .is_empty()
                {
                    self.error(
                        "verified_reference_without_evidence",
                        &path,
                        "a verified external mapping requires evidence",
                    );
                }
            }
        }

        for (index, review) in provenance.review_history.iter().enumerate() {
            let path = format!("provenance.review_history[{index}]");
            self.check_text(&format!("{path}.actor_id"), &review.actor_id, 200);
            self.check_text(&format!("{path}.notes"), &review.notes, 2_000);
            if let Err(error) = validate_rfc3339_utc(&review.reviewed_at) {
                self.error("invalid_review_time", &path, error.to_string());
            }
        }
    }

    fn check_scope(&mut self) {
        self.check_unique_entity_ids("subject_ids", &self.package.subject_ids);
        self.check_unique_entity_ids("topic_ids", &self.package.topic_ids);
        self.check_unique_entity_ids("objective_ids", &self.package.objective_ids);

        if self.package.subject_ids.is_empty() {
            self.error(
                "missing_subject",
                "subject_ids",
                "at least one subject is required",
            );
        }
        if self.package.topic_ids.is_empty() {
            self.error(
                "missing_topic",
                "topic_ids",
                "at least one topic is required",
            );
        }
        if self.package.objective_ids.is_empty() {
            self.error(
                "missing_objective",
                "objective_ids",
                "at least one objective is required",
            );
        }

        for (index, subject_id) in self.package.subject_ids.iter().enumerate() {
            self.require_catalog(
                &format!("subject_ids[{index}]"),
                "missing_subject",
                self.catalog.subject(subject_id.as_str()),
                "subject",
            );
        }
        for (index, topic_id) in self.package.topic_ids.iter().enumerate() {
            let path = format!("topic_ids[{index}]");
            match self.catalog.topic(topic_id.as_str()) {
                Lookup::Found(topic) => {
                    if !self
                        .package
                        .subject_ids
                        .iter()
                        .any(|subject| subject.as_str() == topic.subject_id)
                    {
                        self.error(
                            "topic_subject_mismatch",
                            &path,
                            "topic does not belong to any declared subject",
                        );
                    }
                }
                Lookup::Missing => self.error("missing_topic", &path, "topic was not found"),
                Lookup::Unavailable => self.warning(
                    "catalog_unavailable",
                    &path,
                    "topic existence could not be checked offline",
                ),
            }
        }
        for (index, objective_id) in self.package.objective_ids.iter().enumerate() {
            let path = format!("objective_ids[{index}]");
            match self.catalog.objective(objective_id.as_str()) {
                Lookup::Found(objective) => {
                    if !self
                        .package
                        .topic_ids
                        .iter()
                        .any(|topic| topic.as_str() == objective.topic_id)
                    {
                        self.error(
                            "objective_topic_mismatch",
                            &path,
                            "objective does not belong to any declared topic",
                        );
                    }
                    if !self
                        .package
                        .subject_ids
                        .iter()
                        .any(|subject| subject.as_str() == objective.subject_id)
                    {
                        self.error(
                            "objective_subject_mismatch",
                            &path,
                            "objective does not belong to any declared subject",
                        );
                    }
                }
                Lookup::Missing => {
                    self.error("missing_objective", &path, "objective was not found")
                }
                Lookup::Unavailable => self.warning(
                    "catalog_unavailable",
                    &path,
                    "objective existence could not be checked offline",
                ),
            }
        }
    }

    fn check_dependencies(&mut self) {
        let mut seen = HashSet::new();
        for (index, dependency) in self.package.dependencies.iter().enumerate() {
            let path = format!("dependencies[{index}]");
            if !seen.insert(dependency.key()) {
                self.error(
                    "duplicate_dependency",
                    &path,
                    "the same dependency is declared more than once",
                );
            }
            if dependency.kind == DependencyKind::Schema {
                if dependency.id != self.package.schema_version {
                    self.error(
                        "incompatible_schema_dependency",
                        &path,
                        format!(
                            "declared schema {} does not match package schema {}",
                            dependency.id, self.package.schema_version
                        ),
                    );
                }
                continue;
            }
            if dependency.id.trim().is_empty() {
                self.error("invalid_dependency", &path, "dependency id is required");
                continue;
            }
            if matches!(
                dependency.kind,
                DependencyKind::Package
                    | DependencyKind::Subject
                    | DependencyKind::Topic
                    | DependencyKind::Objective
                    | DependencyKind::QuestionVersion
            ) && EntityId::parse(dependency.id.clone()).is_err()
            {
                self.error(
                    "invalid_dependency",
                    &path,
                    "this dependency kind requires a UUID id",
                );
            }
            if dependency.kind == DependencyKind::Package {
                let Some(version) = dependency.version.as_deref() else {
                    self.error(
                        "missing_dependency_version",
                        &path,
                        "package dependencies require an exact version",
                    );
                    continue;
                };
                if !is_package_version(version) {
                    self.error(
                        "invalid_dependency_version",
                        &path,
                        "package dependency version must be major.minor.patch",
                    );
                }
                if dependency.id == self.package.package_id.as_str()
                    && version == self.package.package_version
                {
                    self.error(
                        "self_dependency",
                        &path,
                        "a package cannot depend on itself",
                    );
                }
                match self.catalog.package(&dependency.id, version) {
                    Lookup::Found(_) => {}
                    Lookup::Missing if dependency.required => self.error(
                        "missing_dependency",
                        &path,
                        format!("package {}@{version} was not found", dependency.id),
                    ),
                    Lookup::Missing => self.warning(
                        "optional_dependency_missing",
                        &path,
                        format!("optional package {}@{version} was not found", dependency.id),
                    ),
                    Lookup::Unavailable => self.warning(
                        "catalog_unavailable",
                        &path,
                        "package dependency could not be checked offline",
                    ),
                }
            } else {
                self.check_catalog_dependency(&path, dependency);
            }
        }
        self.check_dependency_cycles();
    }

    fn check_catalog_dependency(&mut self, path: &str, dependency: &Dependency) {
        let lookup = match dependency.kind {
            DependencyKind::Subject => self.catalog.subject(&dependency.id).map(|_| "subject"),
            DependencyKind::Topic => self.catalog.topic(&dependency.id).map(|_| "topic"),
            DependencyKind::Objective => {
                self.catalog.objective(&dependency.id).map(|_| "objective")
            }
            DependencyKind::QuestionVersion => self
                .catalog
                .question_version(&dependency.id)
                .map(|_| "question version"),
            DependencyKind::Asset => self.catalog.asset(&dependency.id).map(|_| "asset"),
            DependencyKind::Package | DependencyKind::Schema => unreachable!(),
        };
        match lookup {
            Lookup::Found(_) => {}
            Lookup::Missing if dependency.required => self.error(
                "missing_dependency",
                path,
                format!(
                    "{} {} was not found",
                    dependency.kind.as_str(),
                    dependency.id
                ),
            ),
            Lookup::Missing => self.warning(
                "optional_dependency_missing",
                path,
                format!(
                    "optional {} {} was not found",
                    dependency.kind.as_str(),
                    dependency.id
                ),
            ),
            Lookup::Unavailable => self.warning(
                "catalog_unavailable",
                path,
                "dependency could not be checked offline",
            ),
        }
    }

    fn check_dependency_cycles(&mut self) {
        let root = (
            self.package.package_id.as_str().to_owned(),
            self.package.package_version.clone(),
        );
        let direct: Vec<(String, String)> = self
            .package
            .dependencies
            .iter()
            .filter(|dependency| dependency.kind == DependencyKind::Package)
            .filter_map(|dependency| {
                dependency
                    .version
                    .as_ref()
                    .map(|version| (dependency.id.clone(), version.clone()))
            })
            .collect();

        for (id, version) in direct {
            let mut path = vec![root.clone()];
            let mut visiting = HashSet::new();
            if let Some(cycle) = self.find_cycle(&(id, version), &root, &mut path, &mut visiting) {
                let key = cycle.join(" -> ");
                if self.reported_cycles.insert(key.clone()) {
                    self.error(
                        "dependency_cycle",
                        "dependencies",
                        format!("dependency cycle detected: {key}"),
                    );
                }
            }
        }
    }

    fn find_cycle(
        &self,
        current: &(String, String),
        root: &(String, String),
        path: &mut Vec<(String, String)>,
        visiting: &mut HashSet<(String, String)>,
    ) -> Option<Vec<String>> {
        if current == root {
            let mut cycle: Vec<String> = path
                .iter()
                .map(|(id, version)| format!("{id}@{version}"))
                .collect();
            cycle.push(format!("{}@{}", root.0, root.1));
            return Some(cycle);
        }
        if path.len() > 64 {
            return None;
        }
        if !visiting.insert(current.clone()) {
            let mut cycle: Vec<String> = path
                .iter()
                .map(|(id, version)| format!("{id}@{version}"))
                .collect();
            cycle.push(format!("{}@{}", current.0, current.1));
            return Some(cycle);
        }
        let dependencies = match self.catalog.package(&current.0, &current.1) {
            Lookup::Found(package) => package.package.dependencies,
            Lookup::Missing | Lookup::Unavailable => {
                visiting.remove(current);
                return None;
            }
        };
        path.push(current.clone());
        for dependency in dependencies {
            if dependency.kind != DependencyKind::Package {
                continue;
            }
            let Some(version) = dependency.version else {
                continue;
            };
            let next = (dependency.id, version);
            if let Some(cycle) = self.find_cycle(&next, root, path, visiting) {
                return Some(cycle);
            }
        }
        path.pop();
        visiting.remove(current);
        None
    }

    fn check_lessons(&mut self) {
        let package_objectives: HashSet<&str> = self
            .package
            .objective_ids
            .iter()
            .map(EntityId::as_str)
            .collect();
        let mut lesson_ids = HashSet::new();
        let mut step_ids = HashSet::new();
        let mut required_steps = 0usize;

        for (lesson_index, lesson) in self.package.lessons.iter().enumerate() {
            let path = format!("lessons[{lesson_index}]");
            if !lesson_ids.insert(lesson.lesson_id.as_str()) {
                self.error(
                    "duplicate_lesson_id",
                    format!("{path}.lesson_id"),
                    "lesson_id must be unique within a package",
                );
            }
            self.check_slug(&format!("{path}.lesson_id"), &lesson.lesson_id);
            self.check_text(&format!("{path}.title"), &lesson.title, 240);
            if !(1..=600).contains(&lesson.estimated_minutes) {
                self.error(
                    "invalid_estimated_minutes",
                    &path,
                    "estimated_minutes must be between 1 and 600",
                );
            }
            if lesson.objective_ids.is_empty() {
                self.error(
                    "missing_lesson_objective",
                    &path,
                    "a lesson must serve at least one objective",
                );
            }
            for (objective_index, objective_id) in lesson.objective_ids.iter().enumerate() {
                if !package_objectives.contains(objective_id.as_str()) {
                    self.error(
                        "lesson_objective_not_in_package",
                        format!("{path}.objective_ids[{objective_index}]"),
                        "lesson objective must be declared by the package",
                    );
                }
            }
            self.check_text(
                &format!("{path}.accessibility.summary"),
                &lesson.accessibility.summary,
                1_000,
            );
            self.check_text(
                &format!("{path}.completion_policy.notes"),
                &lesson.completion_policy.notes,
                1_000,
            );

            for (prerequisite_index, prerequisite) in lesson.prerequisites.iter().enumerate() {
                let prerequisite_path = format!("{path}.prerequisites[{prerequisite_index}]");
                match prerequisite.kind {
                    super::model::PrerequisiteKind::Objective => {
                        if !package_objectives.contains(prerequisite.id.as_str()) {
                            self.error(
                                "unknown_lesson_prerequisite",
                                &prerequisite_path,
                                "objective prerequisite is not declared by the package",
                            );
                        }
                    }
                    super::model::PrerequisiteKind::Lesson => {
                        if prerequisite.id == lesson.lesson_id {
                            self.error(
                                "self_lesson_prerequisite",
                                &prerequisite_path,
                                "a lesson cannot require itself",
                            );
                        } else if !self
                            .package
                            .lessons
                            .iter()
                            .any(|other| other.lesson_id == prerequisite.id)
                        {
                            self.error(
                                "unknown_lesson_prerequisite",
                                &prerequisite_path,
                                "lesson prerequisite is not in this package",
                            );
                        }
                    }
                }
            }

            if lesson.steps.is_empty() {
                self.error(
                    "empty_lesson",
                    &path,
                    "a lesson must contain at least one step",
                );
            }
            for (step_index, step) in lesson.steps.iter().enumerate() {
                let step_path = format!("{path}.steps[{step_index}]");
                if !step_ids.insert(step.step_id.as_str()) {
                    self.error(
                        "duplicate_step_id",
                        format!("{step_path}.step_id"),
                        "step_id must be unique within a package",
                    );
                }
                self.check_slug(&format!("{step_path}.step_id"), &step.step_id);
                self.check_text(&format!("{step_path}.purpose"), &step.purpose, 1_000);
                if step.required {
                    required_steps += 1;
                }
                if step.objective_ids.is_empty() {
                    self.error(
                        "missing_step_objective",
                        &step_path,
                        "every step must declare an objective",
                    );
                }
                for (objective_index, objective_id) in step.objective_ids.iter().enumerate() {
                    if !lesson
                        .objective_ids
                        .iter()
                        .any(|lesson_objective| lesson_objective == objective_id)
                    {
                        self.error(
                            "step_objective_not_in_lesson",
                            format!("{step_path}.objective_ids[{objective_index}]"),
                            "step objective must be served by its lesson",
                        );
                    }
                }
                if let Some(evidence_intent) = &step.evidence_intent {
                    self.check_text(
                        &format!("{step_path}.evidence_intent"),
                        evidence_intent,
                        1_000,
                    );
                }

                match step.step_type {
                    StepType::Check => {
                        if step.question_local_id.is_none() {
                            self.error(
                                "check_without_question",
                                &step_path,
                                "a check step must reference a question",
                            );
                        }
                        if step.feedback_policy != FeedbackPolicy::AnswerResponsive {
                            self.error(
                                "check_without_answer_responsive_feedback",
                                &step_path,
                                "a check step requires answer-responsive feedback",
                            );
                        }
                        if step.evidence_intent.is_none() {
                            self.error(
                                "check_without_evidence_intent",
                                &step_path,
                                "a check step must declare the evidence it intends to produce",
                            );
                        }
                    }
                    StepType::GuidedPractice
                    | StepType::IndependentPractice
                    | StepType::Retrieval => {
                        if step.feedback_policy == FeedbackPolicy::None {
                            self.error(
                                "practice_without_feedback",
                                &step_path,
                                "practice steps require a feedback policy",
                            );
                        }
                        if step.evidence_intent.is_some() && step.question_local_id.is_none() {
                            self.error(
                                "evidence_without_question",
                                &step_path,
                                "a practice step that produces evidence must reference a question",
                            );
                        }
                    }
                    StepType::Visual => {
                        if step.asset_ids.is_empty() {
                            self.error(
                                "visual_without_asset",
                                &step_path,
                                "a visual step must reference at least one asset",
                            );
                        }
                        if step.alt_text.as_deref().unwrap_or("").trim().is_empty()
                            && step.transcript.as_deref().unwrap_or("").trim().is_empty()
                        {
                            self.error(
                                "visual_without_alt_text",
                                &step_path,
                                "a visual step requires alt text or a transcript",
                            );
                        }
                    }
                    _ => {}
                }

                if let Some(question_local_id) = &step.question_local_id
                    && self.package.question(question_local_id).is_none()
                {
                    self.error(
                        "unknown_step_question",
                        &step_path,
                        format!("question {question_local_id} is not in this package"),
                    );
                }

                for (asset_index, asset_id) in step.asset_ids.iter().enumerate() {
                    if !self
                        .package
                        .assets
                        .iter()
                        .any(|asset| &asset.asset_id == asset_id)
                    {
                        self.error(
                            "unknown_step_asset",
                            format!("{step_path}.asset_ids[{asset_index}]"),
                            format!("asset {asset_id} is not in this package"),
                        );
                    }
                }

                let mut branch_targets = HashSet::new();
                for (branch_index, branch) in step.branch_conditions.iter().enumerate() {
                    let branch_path = format!("{step_path}.branch_conditions[{branch_index}]");
                    self.check_text(
                        &format!("{branch_path}.condition"),
                        &branch.condition,
                        1_000,
                    );
                    if branch.target_step_id == step.step_id {
                        self.error(
                            "self_branch",
                            &branch_path,
                            "a branch cannot target its own step",
                        );
                    } else if !lesson
                        .steps
                        .iter()
                        .any(|candidate| candidate.step_id == branch.target_step_id)
                    {
                        self.error(
                            "unknown_branch_target",
                            &branch_path,
                            "branch target must be a step in the same lesson",
                        );
                    }
                    if !branch_targets.insert(branch.target_step_id.as_str()) {
                        self.error(
                            "duplicate_branch_target",
                            &branch_path,
                            "a step may target the same branch only once",
                        );
                    }
                }
            }
        }

        if !self.package.lessons.is_empty() && required_steps == 0 {
            self.error(
                "no_required_steps",
                "lessons",
                "at least one required lesson step is needed for a deliverable lesson",
            );
        }
        self.check_lesson_prerequisite_cycles();
    }

    fn check_lesson_prerequisite_cycles(&mut self) {
        let lessons: HashMap<&str, &[super::model::LessonPrerequisite]> = self
            .package
            .lessons
            .iter()
            .map(|lesson| (lesson.lesson_id.as_str(), lesson.prerequisites.as_slice()))
            .collect();
        for lesson in &self.package.lessons {
            let mut path = vec![lesson.lesson_id.as_str()];
            let mut visiting = HashSet::new();
            if let Some(cycle) = find_lesson_cycle(
                lesson.lesson_id.as_str(),
                &lessons,
                &mut path,
                &mut visiting,
            ) {
                self.error(
                    "lesson_prerequisite_cycle",
                    format!("lessons[{}].prerequisites", lesson.lesson_id),
                    format!("lesson prerequisite cycle detected: {}", cycle.join(" -> ")),
                );
            }
        }
    }

    fn check_questions(&mut self) {
        let package_objectives: HashSet<&str> = self
            .package
            .objective_ids
            .iter()
            .map(EntityId::as_str)
            .collect();
        let mut local_ids = HashSet::new();
        let mut question_keys = HashSet::new();
        let mut version_ids = HashSet::new();
        let mut normalized_stems: HashMap<String, &str> = HashMap::new();

        for (index, question) in self.package.questions.iter().enumerate() {
            let path = format!("questions[{index}]");
            if !local_ids.insert(question.local_id.as_str()) {
                self.error(
                    "duplicate_question_local_id",
                    format!("{path}.local_id"),
                    "question local_id must be unique within a package",
                );
            }
            self.check_slug(&format!("{path}.local_id"), &question.local_id);
            self.check_text(&format!("{path}.question_key"), &question.question_key, 160);
            if !question_keys.insert(question.question_key.as_str()) {
                self.error(
                    "duplicate_question_key",
                    format!("{path}.question_key"),
                    "question_key must be unique within a package",
                );
            }
            if !package_objectives.contains(question.objective_id.as_str()) {
                self.error(
                    "question_objective_not_in_package",
                    format!("{path}.objective_id"),
                    "question objective must be declared by the package",
                );
            }
            self.check_question_catalog(&path, question);
            self.check_text(&format!("{path}.stem"), &question.stem, 10_000);
            self.check_text(
                &format!("{path}.expected_evidence"),
                &question.expected_evidence,
                2_000,
            );
            self.check_text(
                &format!("{path}.complexity_rationale"),
                &question.complexity_rationale,
                2_000,
            );
            if !(1..=5).contains(&question.task_complexity) {
                self.error(
                    "invalid_task_complexity",
                    &path,
                    "task_complexity must be between 1 and 5",
                );
            }

            if question.acceptable_answers.is_empty() {
                self.error(
                    "missing_acceptable_answers",
                    &path,
                    "at least one acceptable answer is required",
                );
            }
            let mut answers = HashSet::new();
            for (answer_index, answer) in question.acceptable_answers.iter().enumerate() {
                let trimmed = answer.trim();
                if trimmed.is_empty() {
                    self.error(
                        "empty_acceptable_answer",
                        format!("{path}.acceptable_answers[{answer_index}]"),
                        "acceptable answers cannot be empty",
                    );
                } else if !answers.insert(trimmed) {
                    self.error(
                        "duplicate_acceptable_answer",
                        format!("{path}.acceptable_answers[{answer_index}]"),
                        "acceptable answers must be unique",
                    );
                }
            }
            if question.answer_key.is_empty() {
                self.error("missing_answer_key", &path, "an answer key is required");
            }
            let mut key_answers = HashSet::new();
            for (key_index, answer) in question.answer_key.iter().enumerate() {
                let trimmed = answer.trim();
                if trimmed.is_empty() {
                    self.error(
                        "empty_answer_key",
                        format!("{path}.answer_key[{key_index}]"),
                        "answer key entries cannot be empty",
                    );
                } else if !answers.contains(trimmed) {
                    self.error(
                        "answer_key_not_acceptable",
                        format!("{path}.answer_key[{key_index}]"),
                        "every answer-key entry must also be an acceptable answer",
                    );
                } else if !key_answers.insert(trimmed) {
                    self.error(
                        "duplicate_answer_key",
                        format!("{path}.answer_key[{key_index}]"),
                        "answer key entries must be unique",
                    );
                }
            }
            if question.question_type == crate::domain::assessment::QuestionType::SingleChoice
                && question.answer_key.len() != 1
            {
                self.error(
                    "single_choice_answer_key",
                    &path,
                    "a single-choice question must have exactly one answer-key entry",
                );
            }

            self.check_question_feedback(&path, question);
            self.check_question_criteria(&path, question);

            if let Some(hash) = &question.content_hash {
                if !is_sha256_hex(hash) {
                    self.error(
                        "invalid_question_hash",
                        &path,
                        "question content_hash must be a lowercase SHA-256 digest",
                    );
                } else if let Ok(actual) = question.compute_content_hash()
                    && &actual != hash
                {
                    self.error(
                        "question_hash_mismatch",
                        &path,
                        format!("declared {hash}, computed {actual}"),
                    );
                }
            }

            if let Some(remediation) = &question.remediation {
                self.check_remediation_ref(&format!("{path}.remediation"), remediation);
            }

            let normalized = normalize_stem(&question.stem);
            if let Some(previous) = normalized_stems.get(&normalized) {
                self.error(
                    "duplicate_question_stem",
                    &path,
                    format!("stem duplicates question {previous} within this package"),
                );
            } else {
                normalized_stems.insert(normalized, question.local_id.as_str());
            }

            if let Some(version_id) = &question.question_version_id
                && !version_ids.insert(version_id.as_str())
            {
                self.error(
                    "duplicate_question_version",
                    format!("{path}.question_version_id"),
                    "the same question version is referenced more than once",
                );
            }
        }
    }

    fn check_question_catalog(&mut self, path: &str, question: &QuestionDefinition) {
        let Some(version_id) = &question.question_version_id else {
            self.warning(
                "question_version_pending",
                format!("{path}.question_version_id"),
                "the question must be published and linked to an exact version before approval",
            );
            return;
        };
        match self.catalog.question_version(version_id.as_str()) {
            Lookup::Found(published) => {
                if published.objective_id != question.objective_id.as_str() {
                    self.error(
                        "question_objective_mismatch",
                        path,
                        "the published question version belongs to a different objective",
                    );
                }
            }
            Lookup::Missing => self.error(
                "question_version_not_published",
                format!("{path}.question_version_id"),
                "the referenced question version is not published",
            ),
            Lookup::Unavailable => self.warning(
                "catalog_unavailable",
                format!("{path}.question_version_id"),
                "question publication could not be checked offline",
            ),
        }
    }

    fn check_question_feedback(&mut self, path: &str, question: &QuestionDefinition) {
        if question.feedback.is_empty() {
            self.error(
                "missing_feedback",
                path,
                "at least correct and incorrect feedback rules are required",
            );
            return;
        }
        let mut classes = HashSet::new();
        let mut messages = HashSet::new();
        for (index, rule) in question.feedback.iter().enumerate() {
            let rule_path = format!("{path}.feedback[{index}]");
            self.check_text(&format!("{rule_path}.answer_class"), &rule.answer_class, 40);
            self.check_text(&format!("{rule_path}.message"), &rule.message, 2_000);
            if !matches!(
                rule.answer_class.as_str(),
                "correct" | "incorrect" | "partial" | "misconception"
            ) {
                self.error(
                    "invalid_feedback_class",
                    &rule_path,
                    "answer_class must be correct, incorrect, partial or misconception",
                );
            }
            classes.insert(rule.answer_class.as_str());
            messages.insert(rule.message.trim());
            if rule.answer_class == "misconception"
                && rule
                    .misconception_code
                    .as_deref()
                    .unwrap_or("")
                    .trim()
                    .is_empty()
            {
                self.error(
                    "misconception_without_code",
                    &rule_path,
                    "misconception feedback requires a misconception code",
                );
            }
        }
        for required in ["correct", "incorrect"] {
            if !classes.contains(required) {
                self.error(
                    "incomplete_feedback",
                    path,
                    format!("feedback must include a {required} answer class"),
                );
            }
        }
        if messages.len() < 2 {
            self.error(
                "feedback_not_answer_responsive",
                path,
                "feedback messages must differ by answer class",
            );
        }
    }

    fn check_question_criteria(&mut self, path: &str, question: &QuestionDefinition) {
        if question.criteria.is_empty() {
            self.error(
                "missing_criteria",
                path,
                "at least one assessment criterion is required",
            );
            return;
        }
        if !question.criteria.iter().any(|criterion| criterion.required) {
            self.error(
                "no_required_criterion",
                path,
                "at least one criterion must be required",
            );
        }
        for (index, criterion) in question.criteria.iter().enumerate() {
            self.check_text(
                &format!("{path}.criteria[{index}].criterion"),
                &criterion.criterion,
                2_000,
            );
        }
    }

    fn check_assets(&mut self) {
        let mut asset_ids = HashSet::new();
        for (index, asset) in self.package.assets.iter().enumerate() {
            let path = format!("assets[{index}]");
            if !asset_ids.insert(asset.asset_id.as_str()) {
                self.error(
                    "duplicate_asset_id",
                    format!("{path}.asset_id"),
                    "asset_id must be unique within a package",
                );
            }
            self.check_slug(&format!("{path}.asset_id"), &asset.asset_id);
            if !is_sha256_hex(&asset.content_hash) {
                self.error(
                    "invalid_asset_hash",
                    &path,
                    "asset content_hash must be a lowercase SHA-256 digest",
                );
            }
            self.check_text(&format!("{path}.media_type"), &asset.media_type, 160);
            if asset.byte_size == 0 {
                self.error(
                    "empty_asset",
                    &path,
                    "asset byte_size must be greater than zero",
                );
            }
            self.check_text(&format!("{path}.storage_key"), &asset.storage_key, 500);
            self.check_text(&format!("{path}.license_note"), &asset.license_note, 1_000);
            self.require_catalog(
                &format!("{path}.source_id"),
                "missing_provenance_source",
                self.catalog.source(asset.source_id.as_str()),
                "curriculum source",
            );

            let media_type = asset.media_type.to_ascii_lowercase();
            if media_type.starts_with("image/") {
                if asset.alt_text.as_deref().unwrap_or("").trim().is_empty() {
                    self.error(
                        "image_without_alt_text",
                        &path,
                        "image assets require alt text",
                    );
                }
                if asset.width.unwrap_or(0) == 0 || asset.height.unwrap_or(0) == 0 {
                    self.error(
                        "image_without_dimensions",
                        &path,
                        "image assets require positive width and height",
                    );
                }
            }
            if media_type.starts_with("audio/") || media_type.starts_with("video/") {
                if asset.transcript.as_deref().unwrap_or("").trim().is_empty() {
                    self.error(
                        "media_without_transcript",
                        &path,
                        "audio and video assets require a transcript",
                    );
                }
                if asset.duration_seconds.unwrap_or(0) == 0 {
                    self.error(
                        "media_without_duration",
                        &path,
                        "audio and video assets require a positive duration",
                    );
                }
            }

            match self.catalog.asset(&asset.asset_id) {
                Lookup::Found(existing) if existing != asset.content_hash => self.error(
                    "asset_hash_conflict",
                    &path,
                    "the asset id already exists with different content; create a new asset id",
                ),
                Lookup::Found(_) | Lookup::Missing => {}
                Lookup::Unavailable => self.warning(
                    "catalog_unavailable",
                    &path,
                    "asset immutability could not be checked offline",
                ),
            }
        }
    }

    fn check_remediation(&mut self) {
        let package_objectives: HashSet<&str> = self
            .package
            .objective_ids
            .iter()
            .map(EntityId::as_str)
            .collect();
        let mut remediation_ids = HashSet::new();
        for (index, remediation) in self.package.remediation.iter().enumerate() {
            let path = format!("remediation[{index}]");
            if !remediation_ids.insert(remediation.remediation_id.as_str()) {
                self.error(
                    "duplicate_remediation_id",
                    format!("{path}.remediation_id"),
                    "remediation_id must be unique within a package",
                );
            }
            self.check_remediation_ref(&path, remediation);
            for (objective_index, objective_id) in remediation.objective_ids.iter().enumerate() {
                if !package_objectives.contains(objective_id.as_str()) {
                    self.error(
                        "remediation_objective_not_in_package",
                        format!("{path}.objective_ids[{objective_index}]"),
                        "remediation objective must be declared by the package",
                    );
                }
            }
            for (lesson_index, lesson_id) in remediation.lesson_ids.iter().enumerate() {
                if !self
                    .package
                    .lessons
                    .iter()
                    .any(|lesson| &lesson.lesson_id == lesson_id)
                {
                    self.error(
                        "unknown_remediation_lesson",
                        format!("{path}.lesson_ids[{lesson_index}]"),
                        "remediation lesson must be in this package",
                    );
                }
            }
        }
    }

    fn check_remediation_ref(&mut self, path: &str, remediation: &RemediationRef) {
        if let Err(error) = validate_remediation(remediation) {
            self.error("invalid_remediation", path, error.to_string());
        }
    }

    fn check_package_kind(&mut self) {
        match self.package.package_kind {
            PackageKind::TopicMetadata => {
                if self.package.topic_ids.is_empty() {
                    self.error(
                        "topic_metadata_without_topic",
                        "package_kind",
                        "a topic metadata package requires at least one topic",
                    );
                }
                if !self.package.lessons.is_empty()
                    || !self.package.questions.is_empty()
                    || !self.package.remediation.is_empty()
                {
                    self.error(
                        "package_kind_content_mismatch",
                        "package_kind",
                        "a topic metadata package cannot contain lessons, questions or remediation",
                    );
                }
            }
            PackageKind::ObjectiveSet => {
                if self.package.objective_ids.is_empty() {
                    self.error(
                        "objective_set_without_objective",
                        "package_kind",
                        "an objective set requires at least one objective",
                    );
                }
                if !self.package.lessons.is_empty() || !self.package.questions.is_empty() {
                    self.error(
                        "package_kind_content_mismatch",
                        "package_kind",
                        "an objective set cannot contain lessons or questions",
                    );
                }
            }
            PackageKind::Lesson => {
                if self.package.lessons.is_empty() {
                    self.error(
                        "lesson_package_without_lesson",
                        "package_kind",
                        "a lesson package requires at least one lesson",
                    );
                }
            }
            PackageKind::Assessment => {
                if self.package.questions.is_empty() {
                    self.error(
                        "assessment_package_without_question",
                        "package_kind",
                        "an assessment package requires at least one question",
                    );
                }
            }
            PackageKind::Remediation => {
                if self.package.remediation.is_empty() {
                    self.error(
                        "remediation_package_without_remediation",
                        "package_kind",
                        "a remediation package requires at least one remediation reference",
                    );
                }
            }
            PackageKind::AssetManifest => {
                if self.package.assets.is_empty() {
                    self.error(
                        "asset_package_without_asset",
                        "package_kind",
                        "an asset manifest requires at least one asset",
                    );
                }
                if !self.package.lessons.is_empty() || !self.package.questions.is_empty() {
                    self.error(
                        "package_kind_content_mismatch",
                        "package_kind",
                        "an asset manifest cannot contain lessons or questions",
                    );
                }
            }
        }
    }

    fn check_coverage(&mut self) {
        if !matches!(
            self.package.package_kind,
            PackageKind::Lesson | PackageKind::Assessment | PackageKind::Remediation
        ) {
            return;
        }
        let mut covered = HashSet::new();
        for (_, step) in self.package.all_steps() {
            for objective in &step.objective_ids {
                covered.insert(objective.as_str());
            }
        }
        for question in &self.package.questions {
            covered.insert(question.objective_id.as_str());
        }
        for remediation in &self.package.remediation {
            for objective in &remediation.objective_ids {
                covered.insert(objective.as_str());
            }
        }
        for (index, objective) in self.package.objective_ids.iter().enumerate() {
            if !covered.contains(objective.as_str()) {
                self.error(
                    "objective_without_content",
                    format!("objective_ids[{index}]"),
                    "the package claims an objective it does not teach or assess",
                );
            }
        }
    }

    fn check_unique_entity_ids(&mut self, field: &str, ids: &[EntityId]) {
        let mut seen = HashSet::new();
        for (index, id) in ids.iter().enumerate() {
            if !seen.insert(id.as_str()) {
                self.error(
                    "duplicate_scope_id",
                    format!("{field}[{index}]"),
                    "scope ids must be unique",
                );
            }
        }
    }

    fn check_text(&mut self, path: &str, value: &str, max: usize) {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            self.error("required_text", path, "value is required");
        } else if value.chars().count() > max {
            self.error(
                "text_too_long",
                path,
                format!("must contain at most {max} characters"),
            );
        }
    }

    fn check_slug(&mut self, path: &str, value: &str) {
        let valid = !value.is_empty()
            && value.len() <= 160
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
        if !valid {
            self.error(
                "invalid_slug",
                path,
                "expected 1-160 characters using letters, digits, '-', '_' or '.'",
            );
        }
    }

    fn require_catalog<T>(
        &mut self,
        path: &str,
        code: &str,
        lookup: Lookup<T>,
        label: &str,
    ) -> Option<T> {
        match lookup {
            Lookup::Found(value) => Some(value),
            Lookup::Missing => {
                self.error(code, path, format!("{label} was not found"));
                None
            }
            Lookup::Unavailable => {
                self.warning(
                    "catalog_unavailable",
                    path,
                    format!("{label} could not be checked offline"),
                );
                None
            }
        }
    }
}

fn find_lesson_cycle<'a>(
    current: &'a str,
    lessons: &HashMap<&'a str, &'a [super::model::LessonPrerequisite]>,
    path: &mut Vec<&'a str>,
    visiting: &mut HashSet<&'a str>,
) -> Option<Vec<&'a str>> {
    if !visiting.insert(current) {
        let mut cycle: Vec<&str> = path.to_vec();
        cycle.push(current);
        return Some(cycle);
    }
    if let Some(prerequisites) = lessons.get(current) {
        for prerequisite in *prerequisites {
            if prerequisite.kind != super::model::PrerequisiteKind::Lesson {
                continue;
            }
            let next = prerequisite.id.as_str();
            if path.contains(&next) {
                let mut cycle: Vec<&str> = path.to_vec();
                cycle.push(next);
                return Some(cycle);
            }
            path.push(next);
            if let Some(cycle) = find_lesson_cycle(next, lessons, path, visiting) {
                return Some(cycle);
            }
            path.pop();
        }
    }
    visiting.remove(current);
    None
}

fn normalize_stem(stem: &str) -> String {
    stem.chars()
        .map(|character| {
            if character.is_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn severity_rank(severity: Severity) -> u8 {
    match severity {
        Severity::Error => 0,
        Severity::Warning => 1,
        Severity::Info => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::content::model::{
        CONTENT_PACKAGE_SCHEMA_VERSION, ContentPackage, Dependency,
    };

    const VALID_PACKAGE: &str =
        include_str!("../../../tests/fixtures/content/valid_lesson.quira.json");

    fn fixture_catalog() -> CatalogSnapshot {
        let mut catalog = CatalogSnapshot::empty();
        catalog.insert_source("01920000-0000-7000-8000-000000000013");
        catalog.insert_subject("01920000-0000-7000-8000-000000000010");
        catalog.insert_topic(
            "01920000-0000-7000-8000-000000000011",
            "01920000-0000-7000-8000-000000000010",
        );
        catalog.insert_objective(
            "01920000-0000-7000-8000-000000000012",
            "01920000-0000-7000-8000-000000000011",
            "01920000-0000-7000-8000-000000000010",
        );
        catalog.insert_question_version(
            "01920000-0000-7000-8000-000000000014",
            "01920000-0000-7000-8000-000000000012",
            "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
        );
        catalog
    }

    fn fixture_package() -> ContentPackage {
        let mut package = ContentPackage::parse(VALID_PACKAGE).expect("valid fixture");
        package.seal().expect("fixture must seal");
        package
    }

    #[test]
    fn valid_fixture_passes_all_checks() {
        let report = validate_package(&fixture_package(), &fixture_catalog());
        assert!(
            report.valid,
            "fixture should validate; issues: {:#?}",
            report.issues
        );
        assert_eq!(report.error_count(), 0);
    }

    #[test]
    fn answer_key_must_be_acceptable() {
        let mut package = fixture_package();
        package.questions[0].answer_key = vec!["9/9".to_owned()];
        package.seal().expect("seal");
        let report = validate_package(&package, &fixture_catalog());
        assert!(report.has_code("answer_key_not_acceptable"));
        assert!(!report.valid);
    }

    #[test]
    fn a_check_step_requires_a_question() {
        let mut package = fixture_package();
        package.lessons[0].steps[3].question_local_id = None;
        package.seal().expect("seal");
        let report = validate_package(&package, &fixture_catalog());
        assert!(report.has_code("check_without_question"));
    }

    #[test]
    fn unpublished_question_versions_are_rejected() {
        let mut package = fixture_package();
        let mut catalog = fixture_catalog();
        catalog
            .questions
            .remove("01920000-0000-7000-8000-000000000014");
        let report = validate_package(&package, &catalog);
        assert!(report.has_code("question_version_not_published"));

        package.questions[0].question_version_id = None;
        package
            .dependencies
            .retain(|dependency| dependency.kind != DependencyKind::QuestionVersion);
        package.seal().expect("seal");
        let report = validate_package(&package, &catalog);
        assert!(report.has_code("question_version_pending"));
        assert!(report.valid, "{:#?}", report.issues);
    }

    #[test]
    fn images_require_alt_text_and_dimensions() {
        let mut package = fixture_package();
        package.assets[0].alt_text = None;
        package.assets[0].width = None;
        package.seal().expect("seal");
        let report = validate_package(&package, &fixture_catalog());
        assert!(report.has_code("image_without_alt_text"));
        assert!(report.has_code("image_without_dimensions"));
    }

    #[test]
    fn duplicate_question_stems_are_rejected() {
        let mut package = fixture_package();
        let mut duplicate = package.questions[0].clone();
        duplicate.local_id = "q-fractions-2".to_owned();
        duplicate.question_key = "synthetic.fractions.halves.2".to_owned();
        duplicate.question_version_id = None;
        package.questions.push(duplicate);
        package.seal().expect("seal");
        let report = validate_package(&package, &fixture_catalog());
        assert!(report.has_code("duplicate_question_stem"));
    }

    #[test]
    fn dependency_cycles_are_rejected() {
        let mut package = fixture_package();
        let other_id = "01920000-0000-7000-8000-000000000020";
        package.dependencies.push(Dependency {
            kind: DependencyKind::Package,
            id: other_id.to_owned(),
            version: Some("1.0.0".to_owned()),
            required: true,
        });
        package.seal().expect("seal");

        let mut other = fixture_package();
        other.package_id = EntityId::parse(other_id).expect("other package id");
        other.package_version = "1.0.0".to_owned();
        other.dependencies.push(Dependency {
            kind: DependencyKind::Package,
            id: package.package_id.as_str().to_owned(),
            version: Some(package.package_version.clone()),
            required: true,
        });
        other.seal().expect("seal");

        let mut catalog = fixture_catalog();
        catalog.insert_package(other);
        let report = validate_package(&package, &catalog);
        assert!(report.has_code("dependency_cycle"), "{:#?}", report.issues);
    }

    #[test]
    fn offline_validation_reports_catalogue_unavailability() {
        let package = fixture_package();
        let report = validate_package(&package, &CatalogSnapshot::unavailable());
        assert!(report.valid);
        assert!(report.has_code("catalog_unavailable"));
    }

    #[test]
    fn schema_version_is_enforced() {
        let mut package = fixture_package();
        package.schema_version = "quira.content.package.v2".to_owned();
        package.seal().expect("seal");
        let report = validate_package(&package, &fixture_catalog());
        assert!(report.has_code("unsupported_schema_version"));
        assert_eq!(CONTENT_PACKAGE_SCHEMA_VERSION, "quira.content.package.v1");
    }
}
