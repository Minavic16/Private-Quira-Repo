//! Content Engine application service and persistence port.
//!
//! The service is the single workflow used by the CLI and any future staff API.
//! It composes the canonical contract, validation, lifecycle rules and a
//! repository. No learner-facing HTTP route is defined here.

use std::time::{SystemTime, UNIX_EPOCH};
use std::{
    collections::{BTreeMap, HashSet},
    sync::Arc,
};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub mod memory;

use crate::domain::{
    DomainError,
    content::{
        ActorRole, CONTENT_DELIVERY_SCHEMA_VERSION, CatalogSnapshot, ContentActor, ContentCatalog,
        ContentPackage, DependencyKind, Lookup, PackageDiff, PackageKind, PackageStatus,
        ValidationReport, diff_packages, ensure_approvable, ensure_deprecatable,
        ensure_publishable, hash_json, is_sha256_hex, validate_package,
    },
    ids::EntityId,
};

#[derive(Debug, Error)]
pub enum ContentError {
    #[error("content repository error: {0}")]
    Repository(String),
    #[error("content package not found: {package_id}@{version}")]
    NotFound { package_id: String, version: String },
    #[error("content lifecycle error: {0}")]
    Lifecycle(String),
    #[error("content validation failed with {errors} error(s)")]
    ValidationFailed { errors: usize },
    #[error("content hash mismatch: expected {expected}, found {actual}")]
    HashMismatch { expected: String, actual: String },
    #[error("actor {actor} is not authorized to {action}")]
    Unauthorized { actor: String, action: String },
    #[error("content request is invalid: {0}")]
    Invalid(String),
    #[error("content is incomplete: {0}")]
    Incomplete(String),
    #[error("content conflict: {0}")]
    Conflict(String),
}

impl From<DomainError> for ContentError {
    fn from(error: DomainError) -> Self {
        match error {
            DomainError::InvalidTransition { .. } => Self::Lifecycle(error.to_string()),
            DomainError::Invalid {
                field: "actor",
                reason,
            } => Self::Unauthorized {
                actor: "unknown".to_owned(),
                action: reason,
            },
            other => Self::Invalid(other.to_string()),
        }
    }
}

impl From<tokio_postgres::Error> for ContentError {
    fn from(error: tokio_postgres::Error) -> Self {
        Self::Repository(error.to_string())
    }
}

impl From<deadpool_postgres::PoolError> for ContentError {
    fn from(error: deadpool_postgres::PoolError) -> Self {
        Self::Repository(error.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackageRecord {
    pub package: ContentPackage,
    pub status: PackageStatus,
    pub source_revision: Option<String>,
    pub created_by: String,
    pub updated_at: String,
    pub validation: Option<ValidationReport>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReleaseStatus {
    Active,
    Superseded,
    RolledBack,
}

impl ReleaseStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Superseded => "superseded",
            Self::RolledBack => "rolled_back",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "superseded" => Some(Self::Superseded),
            "rolled_back" => Some(Self::RolledBack),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeliveryScope {
    pub channel: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<EntityId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic_id: Option<EntityId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub objective_id: Option<EntityId>,
    pub locale: String,
    pub schema_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform: Option<String>,
}

impl DeliveryScope {
    pub fn validate(&self) -> Result<(), ContentError> {
        if self.channel.trim().is_empty() {
            return Err(ContentError::Invalid("channel is required".to_owned()));
        }
        if self.locale.trim().is_empty() {
            return Err(ContentError::Invalid("locale is required".to_owned()));
        }
        if self.schema_version.trim().is_empty() {
            return Err(ContentError::Invalid(
                "schema_version is required".to_owned(),
            ));
        }
        Ok(())
    }

    pub fn scope_key(&self) -> String {
        format!(
            "channel={};subject={};topic={};objective={};locale={};schema={};platform={}",
            self.channel,
            self.subject_id
                .as_ref()
                .map(EntityId::as_str)
                .unwrap_or("-"),
            self.topic_id.as_ref().map(EntityId::as_str).unwrap_or("-"),
            self.objective_id
                .as_ref()
                .map(EntityId::as_str)
                .unwrap_or("-"),
            self.locale,
            self.schema_version,
            self.platform.as_deref().unwrap_or("-"),
        )
    }

    /// A release is a set of constraints. A request matches when every
    /// constraint declared by the release is satisfied; request fields may be
    /// more specific than the release.
    pub fn matches_release(&self, release: &DeliveryScope) -> bool {
        self.channel == release.channel
            && self.locale == release.locale
            && self.schema_version == release.schema_version
            && (release.subject_id.is_none() || release.subject_id == self.subject_id)
            && (release.topic_id.is_none() || release.topic_id == self.topic_id)
            && (release.objective_id.is_none() || release.objective_id == self.objective_id)
            && (release.platform.is_none() || release.platform == self.platform)
    }

    pub fn specificity(&self) -> u8 {
        self.platform.is_some() as u8 * 8
            + self.objective_id.is_some() as u8 * 4
            + self.topic_id.is_some() as u8 * 2
            + self.subject_id.is_some() as u8
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReleaseRequest {
    pub package_id: String,
    pub package_version: String,
    pub scope: DeliveryScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_revision: Option<String>,
    pub reason: String,
    pub actor: ContentActor,
    pub occurred_at: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RollbackRequest {
    pub package_id: String,
    pub package_version: String,
    pub scope: DeliveryScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_revision: Option<String>,
    pub reason: String,
    pub actor: ContentActor,
    pub occurred_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveredPackage {
    pub package_id: String,
    pub package_version: String,
    pub content_hash: String,
    pub package_kind: PackageKind,
    pub title: String,
    pub lesson_ids: Vec<String>,
    pub question_version_ids: Vec<String>,
    pub asset_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeliveredAsset {
    pub asset_id: String,
    pub content_hash: String,
    pub media_type: String,
    pub byte_size: u64,
    pub storage_key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeliveryManifest {
    pub manifest_version: String,
    pub release_id: String,
    pub channel: String,
    pub scope: DeliveryScope,
    pub generated_at: String,
    pub packages: Vec<DeliveredPackage>,
    pub assets: Vec<DeliveredAsset>,
    pub dependency_closure: Vec<String>,
    pub content_hash: String,
}

impl DeliveryManifest {
    pub fn compute_content_hash(&self) -> Result<String, ContentError> {
        let mut value =
            serde_json::to_value(self).map_err(|error| ContentError::Invalid(error.to_string()))?;
        if let serde_json::Value::Object(map) = &mut value {
            map.remove("content_hash");
        }
        Ok(hash_json(&value))
    }

    pub fn seal(&mut self) -> Result<(), ContentError> {
        self.content_hash = self.compute_content_hash()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReleaseRecord {
    pub release_id: String,
    pub scope: DeliveryScope,
    pub package_id: String,
    pub package_version: String,
    pub content_hash: String,
    pub status: ReleaseStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub git_revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub actor_id: String,
    pub created_at: String,
    pub manifest: DeliveryManifest,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackageFilter {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_id: Option<EntityId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<PackageStatus>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub package_kind: Option<PackageKind>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locale: Option<String>,
}

#[async_trait]
pub trait ContentRepository: Send + Sync {
    async fn catalog_snapshot(&self) -> Result<CatalogSnapshot, ContentError>;
    async fn put_draft(
        &self,
        package: &ContentPackage,
        actor: &ContentActor,
        source_revision: Option<&str>,
    ) -> Result<PackageRecord, ContentError>;
    async fn get_package(
        &self,
        package_id: &str,
        version: &str,
    ) -> Result<Option<PackageRecord>, ContentError>;
    async fn list_packages(
        &self,
        filter: &PackageFilter,
    ) -> Result<Vec<PackageRecord>, ContentError>;
    async fn save_validation(
        &self,
        report: &ValidationReport,
        actor: &ContentActor,
        occurred_at: &str,
    ) -> Result<PackageRecord, ContentError>;
    async fn approve(
        &self,
        package_id: &str,
        version: &str,
        expected_hash: &str,
        actor: &ContentActor,
        occurred_at: &str,
    ) -> Result<PackageRecord, ContentError>;
    async fn release(
        &self,
        request: &ReleaseRequest,
        manifest: &DeliveryManifest,
    ) -> Result<ReleaseRecord, ContentError>;
    async fn rollback(
        &self,
        request: &RollbackRequest,
        manifest: &DeliveryManifest,
    ) -> Result<ReleaseRecord, ContentError>;
    async fn deprecate(
        &self,
        package_id: &str,
        version: &str,
        actor: &ContentActor,
        reason: &str,
        occurred_at: &str,
    ) -> Result<PackageRecord, ContentError>;
    async fn resolve_delivery(
        &self,
        scope: &DeliveryScope,
    ) -> Result<Option<DeliveryManifest>, ContentError>;
    async fn get_release(&self, release_id: &str) -> Result<Option<ReleaseRecord>, ContentError>;
}

#[derive(Clone)]
pub struct ContentService<R> {
    repository: R,
}

impl<R: ContentRepository> ContentService<R> {
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    pub fn repository(&self) -> &R {
        &self.repository
    }

    pub async fn validate(
        &self,
        package: &ContentPackage,
    ) -> Result<ValidationReport, ContentError> {
        let catalog = self.repository.catalog_snapshot().await?;
        Ok(validate_package(package, &catalog))
    }

    pub async fn ingest_and_validate(
        &self,
        mut package: ContentPackage,
        actor: &ContentActor,
        source_revision: Option<&str>,
        occurred_at: &str,
    ) -> Result<(PackageRecord, ValidationReport), ContentError> {
        if !actor.can_author() {
            return Err(ContentError::Unauthorized {
                actor: actor.actor_id.clone(),
                action: "author content".to_owned(),
            });
        }
        package.seal()?;
        let report = self.validate(&package).await?;
        self.repository
            .put_draft(&package, actor, source_revision)
            .await?;
        let record = self
            .repository
            .save_validation(&report, actor, occurred_at)
            .await?;
        Ok((record, report))
    }

    pub async fn approve(
        &self,
        package_id: &str,
        version: &str,
        expected_hash: &str,
        actor: &ContentActor,
        occurred_at: &str,
    ) -> Result<PackageRecord, ContentError> {
        let record = self.require_package(package_id, version).await?;
        let actual_hash =
            record.package.content_hash.as_deref().ok_or_else(|| {
                ContentError::Incomplete("package has no content hash".to_owned())
            })?;
        ensure_approvable(record.status, actual_hash, expected_hash, actor)?;
        let validation = record.validation.as_ref().ok_or_else(|| {
            ContentError::Incomplete("the package has no successful validation".to_owned())
        })?;
        if !validation.valid || validation.content_hash != expected_hash {
            return Err(ContentError::Incomplete(
                "approval requires a valid validation report for this exact hash".to_owned(),
            ));
        }
        let catalog = self.repository.catalog_snapshot().await?;
        ensure_questions_published(&record.package, &catalog)?;
        self.repository
            .approve(package_id, version, expected_hash, actor, occurred_at)
            .await
    }

    pub async fn release(
        &self,
        request: &ReleaseRequest,
        manifest: &DeliveryManifest,
    ) -> Result<ReleaseRecord, ContentError> {
        request.scope.validate()?;
        let record = self
            .require_package(&request.package_id, &request.package_version)
            .await?;
        let actual_hash =
            record.package.content_hash.as_deref().ok_or_else(|| {
                ContentError::Incomplete("package has no content hash".to_owned())
            })?;
        ensure_publishable(record.status, &request.actor)?;
        ensure_manifest_target(
            manifest,
            &request.package_id,
            &request.package_version,
            &request.scope,
            actual_hash,
        )?;
        let catalog = self.repository.catalog_snapshot().await?;
        let report = validate_package(&record.package, &catalog);
        if !report.valid {
            return Err(ContentError::ValidationFailed {
                errors: report.error_count(),
            });
        }
        ensure_questions_published(&record.package, &catalog)?;
        self.repository.release(request, manifest).await
    }

    pub async fn rollback(
        &self,
        request: &RollbackRequest,
        manifest: &DeliveryManifest,
    ) -> Result<ReleaseRecord, ContentError> {
        request.scope.validate()?;
        if !request.actor.can_publish() {
            return Err(ContentError::Unauthorized {
                actor: request.actor.actor_id.clone(),
                action: "roll back a release".to_owned(),
            });
        }
        let record = self
            .require_package(&request.package_id, &request.package_version)
            .await?;
        if record.status != PackageStatus::Published {
            return Err(ContentError::Incomplete(
                "rollback target must be a previously published version".to_owned(),
            ));
        }
        let actual_hash =
            record.package.content_hash.as_deref().ok_or_else(|| {
                ContentError::Incomplete("package has no content hash".to_owned())
            })?;
        ensure_manifest_target(
            manifest,
            &request.package_id,
            &request.package_version,
            &request.scope,
            actual_hash,
        )?;
        let catalog = self.repository.catalog_snapshot().await?;
        ensure_questions_published(&record.package, &catalog)?;
        self.repository.rollback(request, manifest).await
    }

    pub async fn deprecate(
        &self,
        package_id: &str,
        version: &str,
        actor: &ContentActor,
        reason: &str,
        occurred_at: &str,
    ) -> Result<PackageRecord, ContentError> {
        let record = self.require_package(package_id, version).await?;
        ensure_deprecatable(record.status, actor, reason)?;
        self.repository
            .deprecate(package_id, version, actor, reason, occurred_at)
            .await
    }

    pub async fn delivery(
        &self,
        scope: &DeliveryScope,
    ) -> Result<Option<DeliveryManifest>, ContentError> {
        scope.validate()?;
        self.repository.resolve_delivery(scope).await
    }

    pub async fn diff(
        &self,
        left_package: &str,
        left_version: &str,
        right_package: &str,
        right_version: &str,
    ) -> Result<PackageDiff, ContentError> {
        let left = self.require_package(left_package, left_version).await?;
        let right = self.require_package(right_package, right_version).await?;
        Ok(diff_packages(&left.package, &right.package)?)
    }

    pub async fn build_manifest(
        &self,
        release_id: &str,
        scope: &DeliveryScope,
        primary: &ContentPackage,
        generated_at: &str,
    ) -> Result<DeliveryManifest, ContentError> {
        let catalog = self.repository.catalog_snapshot().await?;
        build_delivery_manifest(release_id, scope, primary, &catalog, generated_at)
    }

    async fn require_package(
        &self,
        package_id: &str,
        version: &str,
    ) -> Result<PackageRecord, ContentError> {
        self.repository
            .get_package(package_id, version)
            .await?
            .ok_or_else(|| ContentError::NotFound {
                package_id: package_id.to_owned(),
                version: version.to_owned(),
            })
    }
}

fn ensure_manifest_target(
    manifest: &DeliveryManifest,
    package_id: &str,
    package_version: &str,
    scope: &DeliveryScope,
    expected_hash: &str,
) -> Result<(), ContentError> {
    if manifest.scope != *scope {
        return Err(ContentError::Invalid(
            "delivery manifest scope does not match the release scope".to_owned(),
        ));
    }
    let delivered = manifest
        .packages
        .iter()
        .find(|package| {
            package.package_id == package_id && package.package_version == package_version
        })
        .ok_or_else(|| {
            ContentError::Incomplete(format!(
                "delivery manifest does not contain {package_id}@{package_version}"
            ))
        })?;
    if delivered.content_hash != expected_hash {
        return Err(ContentError::HashMismatch {
            expected: expected_hash.to_owned(),
            actual: delivered.content_hash.clone(),
        });
    }
    manifest.compute_content_hash().and_then(|hash| {
        if hash == manifest.content_hash {
            Ok(())
        } else {
            Err(ContentError::HashMismatch {
                expected: manifest.content_hash.clone(),
                actual: hash,
            })
        }
    })
}

fn ensure_questions_published(
    package: &ContentPackage,
    catalog: &CatalogSnapshot,
) -> Result<(), ContentError> {
    for question in &package.questions {
        let Some(version_id) = &question.question_version_id else {
            return Err(ContentError::Incomplete(format!(
                "question {} has no published question version",
                question.local_id
            )));
        };
        match catalog.question_version(version_id.as_str()) {
            Lookup::Found(published) => {
                if published.objective_id != question.objective_id.as_str() {
                    return Err(ContentError::Incomplete(format!(
                        "question {} is linked to a version for a different objective",
                        question.local_id
                    )));
                }
            }
            Lookup::Missing => {
                return Err(ContentError::Incomplete(format!(
                    "question version {version_id} is not published"
                )));
            }
            Lookup::Unavailable => {
                return Err(ContentError::Incomplete(
                    "question publication cannot be checked without a catalogue".to_owned(),
                ));
            }
        }
    }
    Ok(())
}

pub fn build_delivery_manifest(
    release_id: &str,
    scope: &DeliveryScope,
    primary: &ContentPackage,
    catalog: &dyn ContentCatalog,
    generated_at: &str,
) -> Result<DeliveryManifest, ContentError> {
    let mut packages: BTreeMap<(String, String), ContentPackage> = BTreeMap::new();
    let mut visiting = HashSet::new();
    collect_package(primary, catalog, &mut packages, &mut visiting)?;

    let mut delivered_packages = Vec::new();
    let mut assets: BTreeMap<String, DeliveredAsset> = BTreeMap::new();
    let mut dependency_closure = Vec::new();

    for ((package_id, package_version), package) in &packages {
        let hash = package.content_hash.clone().ok_or_else(|| {
            ContentError::Incomplete(format!(
                "package {package_id}@{package_version} is unsealed"
            ))
        })?;
        let mut asset_ids = Vec::new();
        for asset in &package.assets {
            asset_ids.push(asset.asset_id.clone());
            match assets.get(&asset.asset_id) {
                Some(existing) if existing.content_hash != asset.content_hash => {
                    return Err(ContentError::Conflict(format!(
                        "asset {} has conflicting hashes in the dependency closure",
                        asset.asset_id
                    )));
                }
                Some(_) => {}
                None => {
                    assets.insert(
                        asset.asset_id.clone(),
                        DeliveredAsset {
                            asset_id: asset.asset_id.clone(),
                            content_hash: asset.content_hash.clone(),
                            media_type: asset.media_type.clone(),
                            byte_size: asset.byte_size,
                            storage_key: asset.storage_key.clone(),
                        },
                    );
                }
            }
        }
        delivered_packages.push(DeliveredPackage {
            package_id: package_id.clone(),
            package_version: package_version.clone(),
            content_hash: hash,
            package_kind: package.package_kind,
            title: package.title.clone(),
            lesson_ids: package
                .lessons
                .iter()
                .map(|lesson| lesson.lesson_id.clone())
                .collect(),
            question_version_ids: package.question_version_ids(),
            asset_ids,
        });
        dependency_closure.push(format!("{package_id}@{package_version}"));
    }

    let mut manifest = DeliveryManifest {
        manifest_version: CONTENT_DELIVERY_SCHEMA_VERSION.to_owned(),
        release_id: release_id.to_owned(),
        channel: scope.channel.clone(),
        scope: scope.clone(),
        generated_at: generated_at.to_owned(),
        packages: delivered_packages,
        assets: assets.into_values().collect(),
        dependency_closure,
        content_hash: String::new(),
    };
    manifest.seal()?;
    Ok(manifest)
}

fn collect_package(
    package: &ContentPackage,
    catalog: &dyn ContentCatalog,
    packages: &mut BTreeMap<(String, String), ContentPackage>,
    visiting: &mut HashSet<(String, String)>,
) -> Result<(), ContentError> {
    let key = (
        package.package_id.as_str().to_owned(),
        package.package_version.clone(),
    );
    if packages.contains_key(&key) {
        return Ok(());
    }
    if !visiting.insert(key.clone()) {
        return Err(ContentError::Incomplete(format!(
            "dependency cycle at {}@{}",
            key.0, key.1
        )));
    }
    for dependency in &package.dependencies {
        if dependency.kind != DependencyKind::Package {
            continue;
        }
        let Some(version) = &dependency.version else {
            if dependency.required {
                return Err(ContentError::Incomplete(format!(
                    "package dependency {} has no version",
                    dependency.id
                )));
            }
            continue;
        };
        match catalog.package(&dependency.id, version) {
            Lookup::Found(published) => {
                collect_package(&published.package, catalog, packages, visiting)?;
            }
            Lookup::Missing if dependency.required => {
                return Err(ContentError::Incomplete(format!(
                    "required package dependency {}@{version} is unavailable",
                    dependency.id
                )));
            }
            Lookup::Missing => {}
            Lookup::Unavailable => {
                return Err(ContentError::Incomplete(
                    "dependency closure cannot be resolved without a catalogue".to_owned(),
                ));
            }
        }
    }
    visiting.remove(&key);
    packages.insert(key, package.clone());
    Ok(())
}

pub fn now_rfc3339() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let days = seconds.div_euclid(86_400);
    let remainder = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = remainder / 3_600;
    let minute = (remainder % 3_600) / 60;
    let second = remainder % 60;
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// Howard Hinnant's civil-from-days algorithm, used to avoid a date-time crate
/// in the domain. The CLI and service only need current UTC timestamps.
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    (year, month as u32, day as u32)
}

pub fn actor_role_from_str(value: &str) -> Result<ActorRole, ContentError> {
    match value {
        "author" => Ok(ActorRole::Author),
        "reviewer" => Ok(ActorRole::Reviewer),
        "publisher" => Ok(ActorRole::Publisher),
        "administrator" => Ok(ActorRole::Administrator),
        _ => Err(ContentError::Invalid(format!(
            "unknown actor role: {value}"
        ))),
    }
}

pub fn validate_expected_hash(expected: &str) -> Result<(), ContentError> {
    if !is_sha256_hex(expected) {
        return Err(ContentError::Invalid(
            "expected hash must be a lowercase SHA-256 digest".to_owned(),
        ));
    }
    Ok(())
}

/// Delegate the repository port through `Arc` so application services can be
/// constructed from the shared HTTP state without cloning a concrete adapter.
#[async_trait]
impl<T: ContentRepository + ?Sized> ContentRepository for Arc<T> {
    async fn catalog_snapshot(&self) -> Result<CatalogSnapshot, ContentError> {
        (**self).catalog_snapshot().await
    }

    async fn put_draft(
        &self,
        package: &ContentPackage,
        actor: &ContentActor,
        source_revision: Option<&str>,
    ) -> Result<PackageRecord, ContentError> {
        (**self).put_draft(package, actor, source_revision).await
    }

    async fn get_package(
        &self,
        package_id: &str,
        version: &str,
    ) -> Result<Option<PackageRecord>, ContentError> {
        (**self).get_package(package_id, version).await
    }

    async fn list_packages(
        &self,
        filter: &PackageFilter,
    ) -> Result<Vec<PackageRecord>, ContentError> {
        (**self).list_packages(filter).await
    }

    async fn save_validation(
        &self,
        report: &ValidationReport,
        actor: &ContentActor,
        occurred_at: &str,
    ) -> Result<PackageRecord, ContentError> {
        (**self).save_validation(report, actor, occurred_at).await
    }

    async fn approve(
        &self,
        package_id: &str,
        version: &str,
        expected_hash: &str,
        actor: &ContentActor,
        occurred_at: &str,
    ) -> Result<PackageRecord, ContentError> {
        (**self)
            .approve(package_id, version, expected_hash, actor, occurred_at)
            .await
    }

    async fn release(
        &self,
        request: &ReleaseRequest,
        manifest: &DeliveryManifest,
    ) -> Result<ReleaseRecord, ContentError> {
        (**self).release(request, manifest).await
    }

    async fn rollback(
        &self,
        request: &RollbackRequest,
        manifest: &DeliveryManifest,
    ) -> Result<ReleaseRecord, ContentError> {
        (**self).rollback(request, manifest).await
    }

    async fn deprecate(
        &self,
        package_id: &str,
        version: &str,
        actor: &ContentActor,
        reason: &str,
        occurred_at: &str,
    ) -> Result<PackageRecord, ContentError> {
        (**self)
            .deprecate(package_id, version, actor, reason, occurred_at)
            .await
    }

    async fn resolve_delivery(
        &self,
        scope: &DeliveryScope,
    ) -> Result<Option<DeliveryManifest>, ContentError> {
        (**self).resolve_delivery(scope).await
    }

    async fn get_release(&self, release_id: &str) -> Result<Option<ReleaseRecord>, ContentError> {
        (**self).get_release(release_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_are_utc_rfc3339() {
        let timestamp = now_rfc3339();
        assert!(timestamp.ends_with('Z'));
        assert_eq!(timestamp.len(), 20);
        crate::domain::time::validate_rfc3339_utc(&timestamp).expect("timestamp must validate");
    }

    #[test]
    fn scope_keys_are_stable_and_order_independent() {
        let scope = DeliveryScope {
            channel: "stable".to_owned(),
            subject_id: Some(EntityId::parse("0191f000-0000-7000-8000-000000000002").unwrap()),
            topic_id: None,
            objective_id: None,
            locale: "en-NG".to_owned(),
            schema_version: "1.0.0".to_owned(),
            platform: None,
        };
        assert_eq!(scope.scope_key(), scope.clone().scope_key());
        assert!(scope.matches_release(&scope));
    }

    #[test]
    fn platform_specific_releases_are_more_specific() {
        let broad = DeliveryScope {
            channel: "stable".to_owned(),
            subject_id: Some(EntityId::parse("0191f000-0000-7000-8000-000000000002").unwrap()),
            topic_id: None,
            objective_id: None,
            locale: "en-NG".to_owned(),
            schema_version: "1.0.0".to_owned(),
            platform: None,
        };
        let mut platform = broad.clone();
        platform.platform = Some("android".to_owned());

        assert!(platform.specificity() > broad.specificity());
        assert!(platform.matches_release(&broad));
        assert!(!broad.matches_release(&platform));
        assert_ne!(platform.scope_key(), broad.scope_key());
    }
}
