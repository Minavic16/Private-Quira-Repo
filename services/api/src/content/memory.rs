//! In-memory content repository used by unit, integration and CLI tests.
//!
//! It implements exactly the same port as PostgreSQL and enforces the same
//! lifecycle rules, so a synthetic end-to-end workflow can run without a native
//! database. It is not a production adapter.

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;

use crate::domain::content::{
    CatalogSnapshot, ContentActor, ContentPackage, PackageStatus, ValidationReport,
};

use super::{
    ContentError, ContentRepository, DeliveryManifest, DeliveryScope, PackageFilter, PackageRecord,
    ReleaseRecord, ReleaseRequest, ReleaseStatus, RollbackRequest, now_rfc3339,
};

#[derive(Default)]
struct MemoryState {
    catalog: CatalogSnapshot,
    packages: HashMap<(String, String), PackageRecord>,
    releases: HashMap<String, ReleaseRecord>,
}

#[derive(Default)]
pub struct MemoryContentRepository {
    state: Mutex<MemoryState>,
}

impl MemoryContentRepository {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn seed_source(&self, id: impl Into<String>) {
        self.with_state(|state| state.catalog.insert_source(id));
    }

    pub fn seed_subject(&self, id: impl Into<String>) {
        self.with_state(|state| state.catalog.insert_subject(id));
    }

    pub fn seed_topic(&self, id: impl Into<String>, subject_id: impl Into<String>) {
        self.with_state(|state| state.catalog.insert_topic(id, subject_id));
    }

    pub fn seed_objective(
        &self,
        id: impl Into<String>,
        topic_id: impl Into<String>,
        subject_id: impl Into<String>,
    ) {
        self.with_state(|state| state.catalog.insert_objective(id, topic_id, subject_id));
    }

    pub fn seed_question_version(
        &self,
        id: impl Into<String>,
        objective_id: impl Into<String>,
        content_hash: impl Into<String>,
    ) {
        self.with_state(|state| {
            state
                .catalog
                .insert_question_version(id, objective_id, content_hash)
        });
    }

    pub fn seed_asset(&self, id: impl Into<String>, content_hash: impl Into<String>) {
        self.with_state(|state| state.catalog.insert_asset(id, content_hash));
    }

    /// Seeds a previously published package. Used to test dependency closure
    /// and rollback without replaying the full lifecycle for old versions.
    pub fn seed_published(&self, package: ContentPackage) -> Result<(), ContentError> {
        if package.content_hash.is_none() {
            return Err(ContentError::Invalid(
                "seeded package must be sealed".to_owned(),
            ));
        }
        let key = (
            package.package_id.as_str().to_owned(),
            package.package_version.clone(),
        );
        self.with_state(|state| {
            for asset in &package.assets {
                match state.catalog.assets.get(&asset.asset_id) {
                    Some(existing) if existing != &asset.content_hash => {
                        return Err(ContentError::Conflict(format!(
                            "asset {} already exists with a different hash",
                            asset.asset_id
                        )));
                    }
                    Some(_) => {}
                    None => state
                        .catalog
                        .insert_asset(&asset.asset_id, &asset.content_hash),
                }
            }
            state.catalog.insert_package(package.clone());
            state.packages.insert(
                key,
                PackageRecord {
                    updated_at: now_rfc3339(),
                    package,
                    status: PackageStatus::Published,
                    source_revision: None,
                    created_by: "fixture".to_owned(),
                    validation: None,
                },
            );
            Ok(())
        })
    }

    pub fn get_release_count(&self) -> usize {
        self.with_state(|state| state.releases.len())
    }

    fn with_state<T>(&self, operation: impl FnOnce(&mut MemoryState) -> T) -> T {
        let mut state = self.state.lock().expect("memory content state poisoned");
        operation(&mut state)
    }

    fn package_key(package_id: &str, version: &str) -> (String, String) {
        (package_id.to_owned(), version.to_owned())
    }

    fn supersede_active_release(state: &mut MemoryState, scope: &DeliveryScope) {
        let key = scope.scope_key();
        for release in state.releases.values_mut() {
            if release.status == ReleaseStatus::Active && release.scope.scope_key() == key {
                release.status = ReleaseStatus::Superseded;
            }
        }
    }
}

#[async_trait]
impl ContentRepository for MemoryContentRepository {
    async fn catalog_snapshot(&self) -> Result<CatalogSnapshot, ContentError> {
        Ok(self.with_state(|state| state.catalog.clone()))
    }

    async fn put_draft(
        &self,
        package: &ContentPackage,
        actor: &ContentActor,
        source_revision: Option<&str>,
    ) -> Result<PackageRecord, ContentError> {
        if !actor.can_author() {
            return Err(ContentError::Unauthorized {
                actor: actor.actor_id.clone(),
                action: "author content".to_owned(),
            });
        }
        let hash = package
            .content_hash
            .as_deref()
            .ok_or_else(|| ContentError::Incomplete("package has no content hash".to_owned()))?;
        if package.compute_content_hash()? != hash {
            return Err(ContentError::HashMismatch {
                expected: hash.to_owned(),
                actual: package.compute_content_hash()?,
            });
        }
        let key = Self::package_key(package.package_id.as_str(), &package.package_version);
        self.with_state(|state| {
            if let Some(existing) = state.packages.get(&key)
                && existing.status != PackageStatus::Draft
            {
                return Err(ContentError::Conflict(format!(
                    "{}@{} is {} and cannot be edited",
                    key.0,
                    key.1,
                    existing.status.as_str()
                )));
            }
            for asset in &package.assets {
                match state.catalog.assets.get(&asset.asset_id) {
                    Some(existing) if existing != &asset.content_hash => {
                        return Err(ContentError::Conflict(format!(
                            "asset {} already exists with a different hash",
                            asset.asset_id
                        )));
                    }
                    Some(_) | None => {}
                }
            }
            let record = PackageRecord {
                package: package.clone(),
                status: PackageStatus::Draft,
                source_revision: source_revision.map(str::to_owned),
                created_by: actor.actor_id.clone(),
                updated_at: now_rfc3339(),
                validation: None,
            };
            state.packages.insert(key, record.clone());
            Ok(record)
        })
    }

    async fn get_package(
        &self,
        package_id: &str,
        version: &str,
    ) -> Result<Option<PackageRecord>, ContentError> {
        Ok(self.with_state(|state| {
            state
                .packages
                .get(&Self::package_key(package_id, version))
                .cloned()
        }))
    }

    async fn list_packages(
        &self,
        filter: &PackageFilter,
    ) -> Result<Vec<PackageRecord>, ContentError> {
        let mut packages: Vec<PackageRecord> = self.with_state(|state| {
            state
                .packages
                .values()
                .filter(|record| {
                    filter.status.is_none_or(|status| record.status == status)
                        && filter
                            .package_kind
                            .is_none_or(|kind| record.package.package_kind == kind)
                        && filter
                            .locale
                            .as_ref()
                            .is_none_or(|locale| &record.package.locale == locale)
                        && filter.subject_id.as_ref().is_none_or(|subject| {
                            record
                                .package
                                .subject_ids
                                .iter()
                                .any(|candidate| candidate == subject)
                        })
                })
                .cloned()
                .collect()
        });
        packages.sort_by(|left, right| {
            left.package
                .package_id
                .as_str()
                .cmp(right.package.package_id.as_str())
                .then_with(|| {
                    left.package
                        .package_version
                        .cmp(&right.package.package_version)
                })
        });
        Ok(packages)
    }

    async fn save_validation(
        &self,
        report: &ValidationReport,
        _actor: &ContentActor,
        _occurred_at: &str,
    ) -> Result<PackageRecord, ContentError> {
        let key = Self::package_key(report.package_id.as_str(), &report.package_version);
        self.with_state(|state| {
            let record = state
                .packages
                .get_mut(&key)
                .ok_or_else(|| ContentError::NotFound {
                    package_id: key.0.clone(),
                    version: key.1.clone(),
                })?;
            if !matches!(
                record.status,
                PackageStatus::Draft | PackageStatus::Validated
            ) {
                return Err(ContentError::Conflict(format!(
                    "cannot validate a package in status {}",
                    record.status.as_str()
                )));
            }
            record.validation = Some(report.clone());
            record.status = if report.valid {
                PackageStatus::Validated
            } else {
                PackageStatus::Draft
            };
            record.updated_at = now_rfc3339();
            Ok(record.clone())
        })
    }

    async fn approve(
        &self,
        package_id: &str,
        version: &str,
        expected_hash: &str,
        actor: &ContentActor,
        occurred_at: &str,
    ) -> Result<PackageRecord, ContentError> {
        let key = Self::package_key(package_id, version);
        self.with_state(|state| {
            let record = state
                .packages
                .get_mut(&key)
                .ok_or_else(|| ContentError::NotFound {
                    package_id: package_id.to_owned(),
                    version: version.to_owned(),
                })?;
            if record.status != PackageStatus::Validated {
                return Err(ContentError::Lifecycle(format!(
                    "cannot approve from status {}",
                    record.status.as_str()
                )));
            }
            if record.package.content_hash.as_deref() != Some(expected_hash) {
                return Err(ContentError::HashMismatch {
                    expected: expected_hash.to_owned(),
                    actual: record.package.content_hash.clone().unwrap_or_default(),
                });
            }
            record.status = PackageStatus::Approved;
            record.package.approved_at = Some(occurred_at.to_owned());
            record.package.approved_by = Some(actor.actor_id.clone());
            record.updated_at = occurred_at.to_owned();
            Ok(record.clone())
        })
    }

    async fn release(
        &self,
        request: &ReleaseRequest,
        manifest: &DeliveryManifest,
    ) -> Result<ReleaseRecord, ContentError> {
        let key = Self::package_key(&request.package_id, &request.package_version);
        self.with_state(|state| {
            let record = state
                .packages
                .get_mut(&key)
                .ok_or_else(|| ContentError::NotFound {
                    package_id: request.package_id.clone(),
                    version: request.package_version.clone(),
                })?;
            if record.status != PackageStatus::Approved {
                return Err(ContentError::Lifecycle(format!(
                    "cannot publish from status {}",
                    record.status.as_str()
                )));
            }
            let hash = record
                .package
                .content_hash
                .clone()
                .ok_or_else(|| ContentError::Incomplete("package is unsealed".to_owned()))?;
            record.status = PackageStatus::Published;
            record.package.published_at = Some(request.occurred_at.clone());
            record.package.published_by = Some(request.actor.actor_id.clone());
            record.updated_at = request.occurred_at.clone();
            for asset in &record.package.assets {
                state
                    .catalog
                    .insert_asset(&asset.asset_id, &asset.content_hash);
            }
            state.catalog.insert_package(record.package.clone());

            Self::supersede_active_release(state, &request.scope);
            let release = ReleaseRecord {
                release_id: manifest.release_id.clone(),
                scope: request.scope.clone(),
                package_id: request.package_id.clone(),
                package_version: request.package_version.clone(),
                content_hash: hash,
                status: ReleaseStatus::Active,
                git_revision: request.git_revision.clone(),
                reason: Some(request.reason.clone()),
                actor_id: request.actor.actor_id.clone(),
                created_at: request.occurred_at.clone(),
                manifest: manifest.clone(),
            };
            state
                .releases
                .insert(release.release_id.clone(), release.clone());
            Ok(release)
        })
    }

    async fn rollback(
        &self,
        request: &RollbackRequest,
        manifest: &DeliveryManifest,
    ) -> Result<ReleaseRecord, ContentError> {
        let key = Self::package_key(&request.package_id, &request.package_version);
        self.with_state(|state| {
            let record = state
                .packages
                .get(&key)
                .ok_or_else(|| ContentError::NotFound {
                    package_id: request.package_id.clone(),
                    version: request.package_version.clone(),
                })?;
            if record.status != PackageStatus::Published {
                return Err(ContentError::Lifecycle(
                    "rollback target is not published".to_owned(),
                ));
            }
            let hash = record
                .package
                .content_hash
                .clone()
                .ok_or_else(|| ContentError::Incomplete("package is unsealed".to_owned()))?;
            Self::supersede_active_release(state, &request.scope);
            let release = ReleaseRecord {
                release_id: manifest.release_id.clone(),
                scope: request.scope.clone(),
                package_id: request.package_id.clone(),
                package_version: request.package_version.clone(),
                content_hash: hash,
                status: ReleaseStatus::Active,
                git_revision: request.git_revision.clone(),
                reason: Some(request.reason.clone()),
                actor_id: request.actor.actor_id.clone(),
                created_at: request.occurred_at.clone(),
                manifest: manifest.clone(),
            };
            state
                .releases
                .insert(release.release_id.clone(), release.clone());
            Ok(release)
        })
    }

    async fn deprecate(
        &self,
        package_id: &str,
        version: &str,
        actor: &ContentActor,
        reason: &str,
        occurred_at: &str,
    ) -> Result<PackageRecord, ContentError> {
        let key = Self::package_key(package_id, version);
        self.with_state(|state| {
            let record = state
                .packages
                .get_mut(&key)
                .ok_or_else(|| ContentError::NotFound {
                    package_id: package_id.to_owned(),
                    version: version.to_owned(),
                })?;
            if record.status != PackageStatus::Published {
                return Err(ContentError::Lifecycle(format!(
                    "cannot deprecate from status {}",
                    record.status.as_str()
                )));
            }
            record.status = PackageStatus::Deprecated;
            record.package.deprecated_at = Some(occurred_at.to_owned());
            record.package.deprecation_reason = Some(reason.to_owned());
            record.updated_at = occurred_at.to_owned();
            let _ = actor;
            for release in state.releases.values_mut() {
                if release.status == ReleaseStatus::Active
                    && release.package_id == package_id
                    && release.package_version == version
                {
                    release.status = ReleaseStatus::Superseded;
                }
            }
            Ok(record.clone())
        })
    }

    async fn resolve_delivery(
        &self,
        scope: &DeliveryScope,
    ) -> Result<Option<DeliveryManifest>, ContentError> {
        self.with_state(|state| {
            let mut candidates: Vec<&ReleaseRecord> = state
                .releases
                .values()
                .filter(|release| {
                    release.status == ReleaseStatus::Active && scope.matches_release(&release.scope)
                })
                .collect();
            candidates.sort_by(|left, right| {
                right
                    .scope
                    .specificity()
                    .cmp(&left.scope.specificity())
                    .then_with(|| right.created_at.cmp(&left.created_at))
                    .then_with(|| left.release_id.cmp(&right.release_id))
            });
            Ok(candidates.first().map(|release| release.manifest.clone()))
        })
    }

    async fn get_release(&self, release_id: &str) -> Result<Option<ReleaseRecord>, ContentError> {
        Ok(self.with_state(|state| state.releases.get(release_id).cloned()))
    }
}
