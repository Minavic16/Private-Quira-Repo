//! PostgreSQL adapter for the Content Engine.
//!
//! The adapter stores the canonical package as JSONB and mirrors scope,
//! dependency, question and asset references into relational tables for
//! integrity checks and delivery queries. Lifecycle and immutability are also
//! enforced by the forward migration.

use async_trait::async_trait;
use deadpool_postgres::{Client, Pool, Transaction};
use serde_json::Value;
use tokio_postgres::Row;

use crate::{
    content::{
        ContentError, ContentRepository, DeliveryManifest, DeliveryScope, PackageFilter,
        PackageRecord, ReleaseRecord, ReleaseRequest, ReleaseStatus, RollbackRequest,
    },
    domain::{
        content::{
            CatalogSnapshot, ContentActor, ContentPackage, PackageKind, PackageStatus,
            ValidationReport,
        },
        ids::EntityId,
    },
};

#[derive(Clone)]
pub struct PostgresContentRepository {
    pool: Pool,
}

impl PostgresContentRepository {
    pub fn new(pool: Pool) -> Self {
        Self { pool }
    }
}

const PACKAGE_SELECT: &str = "
    SELECT package_id::text AS package_id,
           package_version,
           content_hash,
           canonical_payload,
           status,
           source_revision,
           created_by,
           to_char(updated_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS updated_at
      FROM content_package_versions";

#[async_trait]
impl ContentRepository for PostgresContentRepository {
    async fn catalog_snapshot(&self) -> Result<CatalogSnapshot, ContentError> {
        let client = self.pool.get().await?;
        let mut snapshot = CatalogSnapshot::empty();

        for row in client
            .query("SELECT id::text FROM curriculum_sources", &[])
            .await?
        {
            snapshot.insert_source(row.get::<_, String>("id"));
        }
        for row in client
            .query(
                "SELECT id::text FROM subjects WHERE archived_at IS NULL",
                &[],
            )
            .await?
        {
            snapshot.insert_subject(row.get::<_, String>("id"));
        }
        for row in client
            .query(
                "SELECT id::text, subject_id::text FROM topics WHERE archived_at IS NULL",
                &[],
            )
            .await?
        {
            snapshot.insert_topic(
                row.get::<_, String>("id"),
                row.get::<_, String>("subject_id"),
            );
        }
        for row in client
            .query(
                "SELECT o.id::text, o.topic_id::text, t.subject_id::text
                   FROM learning_objectives o
                   JOIN topics t ON t.id = o.topic_id
                  WHERE o.archived_at IS NULL AND t.archived_at IS NULL",
                &[],
            )
            .await?
        {
            snapshot.insert_objective(
                row.get::<_, String>("id"),
                row.get::<_, String>("topic_id"),
                row.get::<_, String>("subject_id"),
            );
        }
        for row in client
            .query(
                "SELECT qv.id::text, qv.objective_id::text, qv.content_hash
                   FROM question_versions qv
                   JOIN questions q ON q.id = qv.question_id
                  WHERE q.status = 'published' AND q.archived_at IS NULL",
                &[],
            )
            .await?
        {
            snapshot.insert_question_version(
                row.get::<_, String>("id"),
                row.get::<_, String>("objective_id"),
                row.get::<_, String>("content_hash"),
            );
        }
        for row in client
            .query("SELECT asset_id, content_hash FROM content_assets", &[])
            .await?
        {
            snapshot.insert_asset(
                row.get::<_, String>("asset_id"),
                row.get::<_, String>("content_hash"),
            );
        }
        for row in client
            .query(
                "SELECT package_id::text, package_version, content_hash, canonical_payload
                   FROM content_package_versions
                  WHERE status = 'published'",
                &[],
            )
            .await?
        {
            let mut package = parse_package(row.get("canonical_payload"))?;
            package.content_hash = Some(row.get::<_, String>("content_hash"));
            snapshot.insert_package(package);
        }

        Ok(snapshot)
    }

    async fn put_draft(
        &self,
        package: &ContentPackage,
        actor: &ContentActor,
        source_revision: Option<&str>,
    ) -> Result<PackageRecord, ContentError> {
        let hash = package
            .content_hash
            .as_deref()
            .ok_or_else(|| ContentError::Incomplete("package has no content hash".to_owned()))?;
        let computed = package.compute_content_hash()?;
        if computed != hash {
            return Err(ContentError::HashMismatch {
                expected: hash.to_owned(),
                actual: computed,
            });
        }
        let payload = serde_json::to_value(package)
            .map_err(|error| ContentError::Invalid(error.to_string()))?;
        let mut client = self.pool.get().await?;
        let transaction = client.transaction().await?;

        let row = transaction
            .query_opt(
                "INSERT INTO content_package_versions (
                    package_id, package_version, schema_version, package_kind, title,
                    description, exam_context, locale, license_identifier, license_note,
                    content_hash, canonical_payload, status, source_revision, created_by,
                    created_at
                 ) VALUES (
                    $1::text::uuid, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12::jsonb,
                    'draft', $13, $14, $15::text::timestamptz
                 )
                 ON CONFLICT (package_id, package_version) DO UPDATE SET
                    schema_version = EXCLUDED.schema_version,
                    package_kind = EXCLUDED.package_kind,
                    title = EXCLUDED.title,
                    description = EXCLUDED.description,
                    exam_context = EXCLUDED.exam_context,
                    locale = EXCLUDED.locale,
                    license_identifier = EXCLUDED.license_identifier,
                    license_note = EXCLUDED.license_note,
                    content_hash = EXCLUDED.content_hash,
                    canonical_payload = EXCLUDED.canonical_payload,
                    source_revision = EXCLUDED.source_revision,
                    created_by = EXCLUDED.created_by,
                    created_at = EXCLUDED.created_at
                 WHERE content_package_versions.status = 'draft'
                 RETURNING package_id::text, package_version",
                &[
                    &package.package_id.as_str(),
                    &package.package_version,
                    &package.schema_version,
                    &package.package_kind.as_str(),
                    &package.title,
                    &package.description,
                    &package.exam_context,
                    &package.locale,
                    &package.license.identifier,
                    &package.license.note,
                    &hash,
                    &payload,
                    &source_revision,
                    &actor.actor_id,
                    &package.created_at,
                ],
            )
            .await?;

        if row.is_none() {
            let existing = transaction
                .query_opt(
                    "SELECT status FROM content_package_versions
                      WHERE package_id = $1::text::uuid AND package_version = $2",
                    &[&package.package_id.as_str(), &package.package_version],
                )
                .await?;
            transaction.rollback().await?;
            let status = existing
                .map(|row| row.get::<_, String>("status"))
                .unwrap_or_else(|| "missing".to_owned());
            return Err(ContentError::Conflict(format!(
                "{}@{} is {} and cannot be edited",
                package.package_id, package.package_version, status
            )));
        }

        transaction
            .execute(
                "DELETE FROM content_package_subjects
                  WHERE package_id = $1::text::uuid AND package_version = $2",
                &[&package.package_id.as_str(), &package.package_version],
            )
            .await?;
        transaction
            .execute(
                "DELETE FROM content_package_topics
                  WHERE package_id = $1::text::uuid AND package_version = $2",
                &[&package.package_id.as_str(), &package.package_version],
            )
            .await?;
        transaction
            .execute(
                "DELETE FROM content_package_objectives
                  WHERE package_id = $1::text::uuid AND package_version = $2",
                &[&package.package_id.as_str(), &package.package_version],
            )
            .await?;
        transaction
            .execute(
                "DELETE FROM content_package_dependencies
                  WHERE package_id = $1::text::uuid AND package_version = $2",
                &[&package.package_id.as_str(), &package.package_version],
            )
            .await?;
        transaction
            .execute(
                "DELETE FROM content_package_questions
                  WHERE package_id = $1::text::uuid AND package_version = $2",
                &[&package.package_id.as_str(), &package.package_version],
            )
            .await?;
        transaction
            .execute(
                "DELETE FROM content_package_assets
                  WHERE package_id = $1::text::uuid AND package_version = $2",
                &[&package.package_id.as_str(), &package.package_version],
            )
            .await?;

        for subject in &package.subject_ids {
            transaction
                .execute(
                    "INSERT INTO content_package_subjects
                        (package_id, package_version, subject_id)
                     VALUES ($1::text::uuid, $2, $3::text::uuid)",
                    &[
                        &package.package_id.as_str(),
                        &package.package_version,
                        &subject.as_str(),
                    ],
                )
                .await?;
        }
        for topic in &package.topic_ids {
            transaction
                .execute(
                    "INSERT INTO content_package_topics
                        (package_id, package_version, topic_id)
                     VALUES ($1::text::uuid, $2, $3::text::uuid)",
                    &[
                        &package.package_id.as_str(),
                        &package.package_version,
                        &topic.as_str(),
                    ],
                )
                .await?;
        }
        for objective in &package.objective_ids {
            transaction
                .execute(
                    "INSERT INTO content_package_objectives
                        (package_id, package_version, objective_id)
                     VALUES ($1::text::uuid, $2, $3::text::uuid)",
                    &[
                        &package.package_id.as_str(),
                        &package.package_version,
                        &objective.as_str(),
                    ],
                )
                .await?;
        }
        for dependency in &package.dependencies {
            transaction
                .execute(
                    "INSERT INTO content_package_dependencies (
                        package_id, package_version, dependency_kind, dependency_id,
                        dependency_version, required
                     ) VALUES ($1::text::uuid, $2, $3, $4, $5, $6)",
                    &[
                        &package.package_id.as_str(),
                        &package.package_version,
                        &dependency.kind.as_str(),
                        &dependency.id,
                        &dependency.version.as_deref().unwrap_or(""),
                        &dependency.required,
                    ],
                )
                .await?;
        }
        for question in &package.questions {
            let question_hash = question.compute_content_hash()?;
            transaction
                .execute(
                    "INSERT INTO content_package_questions (
                        package_id, package_version, local_id, question_version_id,
                        objective_id, content_hash
                     ) VALUES ($1::text::uuid, $2, $3, $4::text::uuid, $5::text::uuid, $6)",
                    &[
                        &package.package_id.as_str(),
                        &package.package_version,
                        &question.local_id,
                        &question.question_version_id.as_ref().map(EntityId::as_str),
                        &question.objective_id.as_str(),
                        &question_hash,
                    ],
                )
                .await?;
        }
        for asset in &package.assets {
            transaction
                .execute(
                    "INSERT INTO content_assets (
                        asset_id, content_hash, media_type, byte_size, width, height,
                        duration_seconds, alt_text, transcript, license_note, source_id,
                        storage_key
                     ) VALUES (
                        $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11::text::uuid, $12
                     ) ON CONFLICT (asset_id) DO NOTHING",
                    &[
                        &asset.asset_id,
                        &asset.content_hash,
                        &asset.media_type,
                        &(asset.byte_size as i64),
                        &asset.width.map(|value| value as i32),
                        &asset.height.map(|value| value as i32),
                        &asset.duration_seconds.map(|value| value as i32),
                        &asset.alt_text,
                        &asset.transcript,
                        &asset.license_note,
                        &asset.source_id.as_str(),
                        &asset.storage_key,
                    ],
                )
                .await?;
            let stored = transaction
                .query_one(
                    "SELECT content_hash FROM content_assets WHERE asset_id = $1",
                    &[&asset.asset_id],
                )
                .await?;
            if stored.get::<_, String>("content_hash") != asset.content_hash {
                transaction.rollback().await?;
                return Err(ContentError::Conflict(format!(
                    "asset {} already exists with a different hash",
                    asset.asset_id
                )));
            }
            transaction
                .execute(
                    "INSERT INTO content_package_assets (
                        package_id, package_version, asset_id, content_hash
                     ) VALUES ($1::text::uuid, $2, $3, $4)",
                    &[
                        &package.package_id.as_str(),
                        &package.package_version,
                        &asset.asset_id,
                        &asset.content_hash,
                    ],
                )
                .await?;
        }

        transaction.commit().await?;
        drop(client);
        self.get_package(package.package_id.as_str(), &package.package_version)
            .await?
            .ok_or_else(|| ContentError::NotFound {
                package_id: package.package_id.as_str().to_owned(),
                version: package.package_version.clone(),
            })
    }

    async fn get_package(
        &self,
        package_id: &str,
        version: &str,
    ) -> Result<Option<PackageRecord>, ContentError> {
        let client = self.pool.get().await?;
        let row = client
            .query_opt(
                &format!(
                    "{PACKAGE_SELECT} WHERE package_id = $1::text::uuid AND package_version = $2"
                ),
                &[&package_id, &version],
            )
            .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let mut record = package_record_from_row(&row)?;
        record.validation = load_validation(&client, package_id, version).await?;
        Ok(Some(record))
    }

    async fn list_packages(
        &self,
        filter: &PackageFilter,
    ) -> Result<Vec<PackageRecord>, ContentError> {
        let client = self.pool.get().await?;
        let status = filter.status.map(PackageStatus::as_str);
        let kind = filter.package_kind.map(PackageKind::as_str);
        let subject = filter.subject_id.as_ref().map(EntityId::as_str);
        let rows = client
            .query(
                &format!(
                    "{PACKAGE_SELECT}
                     WHERE ($1::text IS NULL OR status = $1)
                       AND ($2::text IS NULL OR package_kind = $2)
                       AND ($3::text IS NULL OR locale = $3)
                       AND ($4::text IS NULL OR EXISTS (
                           SELECT 1 FROM content_package_subjects s
                            WHERE s.package_id = content_package_versions.package_id
                              AND s.package_version = content_package_versions.package_version
                              AND s.subject_id = $4::text::uuid
                       ))
                     ORDER BY package_id, package_version"
                ),
                &[&status, &kind, &filter.locale, &subject],
            )
            .await?;
        rows.iter().map(package_record_from_row).collect()
    }

    async fn save_validation(
        &self,
        report: &ValidationReport,
        actor: &ContentActor,
        occurred_at: &str,
    ) -> Result<PackageRecord, ContentError> {
        let mut client = self.pool.get().await?;
        let transaction = client.transaction().await?;
        let row = transaction
            .query_opt(
                "SELECT status, content_hash FROM content_package_versions
                  WHERE package_id = $1::text::uuid AND package_version = $2
                  FOR UPDATE",
                &[&report.package_id.as_str(), &report.package_version],
            )
            .await?
            .ok_or_else(|| ContentError::NotFound {
                package_id: report.package_id.as_str().to_owned(),
                version: report.package_version.clone(),
            })?;
        let status = row.get::<_, String>("status");
        if !matches!(status.as_str(), "draft" | "validated") {
            transaction.rollback().await?;
            return Err(ContentError::Conflict(format!(
                "cannot validate a package in status {status}"
            )));
        }
        if row.get::<_, String>("content_hash") != report.content_hash {
            transaction.rollback().await?;
            return Err(ContentError::HashMismatch {
                expected: row.get::<_, String>("content_hash"),
                actual: report.content_hash.clone(),
            });
        }

        let report_value = serde_json::to_value(report)
            .map_err(|error| ContentError::Invalid(error.to_string()))?;
        transaction
            .execute(
                "INSERT INTO content_package_validations (
                    id, package_id, package_version, content_hash, validator_version,
                    valid, report, created_at
                 ) VALUES (
                    $1::text::uuid, $2::text::uuid, $3, $4, $5, $6, $7::jsonb,
                    $8::text::timestamptz
                 )",
                &[
                    &EntityId::generate().as_str(),
                    &report.package_id.as_str(),
                    &report.package_version,
                    &report.content_hash,
                    &report.validator_version,
                    &report.valid,
                    &report_value,
                    &occurred_at,
                ],
            )
            .await?;

        let new_status = if report.valid { "validated" } else { "draft" };
        transaction
            .execute(
                "UPDATE content_package_versions
                    SET status = $3,
                        validated_at = CASE WHEN $3 = 'validated'
                                            THEN $4::text::timestamptz ELSE NULL END
                  WHERE package_id = $1::text::uuid AND package_version = $2",
                &[
                    &report.package_id.as_str(),
                    &report.package_version,
                    &new_status,
                    &occurred_at,
                ],
            )
            .await?;
        insert_lifecycle_event(
            &transaction,
            report.package_id.as_str(),
            &report.package_version,
            "validate",
            Some(&status),
            new_status,
            actor,
            Some(if report.valid {
                "validation passed"
            } else {
                "validation failed"
            }),
            occurred_at,
            &serde_json::json!({
                "valid": report.valid,
                "error_count": report.error_count(),
                "warning_count": report.warning_count(),
            }),
        )
        .await?;
        transaction.commit().await?;
        drop(client);
        self.get_package(report.package_id.as_str(), &report.package_version)
            .await?
            .ok_or_else(|| ContentError::NotFound {
                package_id: report.package_id.as_str().to_owned(),
                version: report.package_version.clone(),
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
        let mut client = self.pool.get().await?;
        let transaction = client.transaction().await?;
        let updated = transaction
            .execute(
                "UPDATE content_package_versions
                    SET status = 'approved',
                        approved_at = $4::text::timestamptz,
                        approved_by = $5
                  WHERE package_id = $1::text::uuid
                    AND package_version = $2
                    AND status = 'validated'
                    AND content_hash = $3",
                &[
                    &package_id,
                    &version,
                    &expected_hash,
                    &occurred_at,
                    &actor.actor_id,
                ],
            )
            .await?;
        if updated == 0 {
            let current = transaction
                .query_opt(
                    "SELECT status, content_hash FROM content_package_versions
                      WHERE package_id = $1::text::uuid AND package_version = $2",
                    &[&package_id, &version],
                )
                .await?;
            transaction.rollback().await?;
            let Some(current) = current else {
                return Err(ContentError::NotFound {
                    package_id: package_id.to_owned(),
                    version: version.to_owned(),
                });
            };
            let status = current.get::<_, String>("status");
            if status != "validated" {
                return Err(ContentError::Lifecycle(format!(
                    "cannot approve from status {status}"
                )));
            }
            return Err(ContentError::HashMismatch {
                expected: expected_hash.to_owned(),
                actual: current.get::<_, String>("content_hash"),
            });
        }
        insert_lifecycle_event(
            &transaction,
            package_id,
            version,
            "approve",
            Some("validated"),
            "approved",
            actor,
            Some("exact content hash approved"),
            occurred_at,
            &serde_json::json!({"content_hash": expected_hash}),
        )
        .await?;
        transaction.commit().await?;
        drop(client);
        self.get_package(package_id, version)
            .await?
            .ok_or_else(|| ContentError::NotFound {
                package_id: package_id.to_owned(),
                version: version.to_owned(),
            })
    }

    async fn release(
        &self,
        request: &ReleaseRequest,
        manifest: &DeliveryManifest,
    ) -> Result<ReleaseRecord, ContentError> {
        let mut client = self.pool.get().await?;
        let transaction = client.transaction().await?;
        let row = transaction
            .query_opt(
                "SELECT status, content_hash FROM content_package_versions
                  WHERE package_id = $1::text::uuid AND package_version = $2
                  FOR UPDATE",
                &[&request.package_id, &request.package_version],
            )
            .await?
            .ok_or_else(|| ContentError::NotFound {
                package_id: request.package_id.clone(),
                version: request.package_version.clone(),
            })?;
        let status = row.get::<_, String>("status");
        let hash = row.get::<_, String>("content_hash");
        if status != "approved" {
            transaction.rollback().await?;
            return Err(ContentError::Lifecycle(format!(
                "cannot publish from status {status}"
            )));
        }
        transaction
            .execute(
                "UPDATE content_package_versions
                    SET status = 'published',
                        published_at = $3::text::timestamptz,
                        published_by = $4
                  WHERE package_id = $1::text::uuid AND package_version = $2",
                &[
                    &request.package_id,
                    &request.package_version,
                    &request.occurred_at,
                    &request.actor.actor_id,
                ],
            )
            .await?;
        supersede_active_releases(&transaction, &request.scope, &request.occurred_at).await?;
        let release = insert_release(
            &transaction,
            request,
            manifest,
            &hash,
            "publish",
            "approved",
            &request.reason,
        )
        .await?;
        transaction.commit().await?;
        Ok(release)
    }

    async fn rollback(
        &self,
        request: &RollbackRequest,
        manifest: &DeliveryManifest,
    ) -> Result<ReleaseRecord, ContentError> {
        let mut client = self.pool.get().await?;
        let transaction = client.transaction().await?;
        let row = transaction
            .query_opt(
                "SELECT status, content_hash FROM content_package_versions
                  WHERE package_id = $1::text::uuid AND package_version = $2
                  FOR UPDATE",
                &[&request.package_id, &request.package_version],
            )
            .await?
            .ok_or_else(|| ContentError::NotFound {
                package_id: request.package_id.clone(),
                version: request.package_version.clone(),
            })?;
        let status = row.get::<_, String>("status");
        if status != "published" {
            transaction.rollback().await?;
            return Err(ContentError::Lifecycle(
                "rollback target is not published".to_owned(),
            ));
        }
        let hash = row.get::<_, String>("content_hash");
        supersede_active_releases(&transaction, &request.scope, &request.occurred_at).await?;
        let release_request = ReleaseRequest {
            package_id: request.package_id.clone(),
            package_version: request.package_version.clone(),
            scope: request.scope.clone(),
            git_revision: request.git_revision.clone(),
            reason: request.reason.clone(),
            actor: request.actor.clone(),
            occurred_at: request.occurred_at.clone(),
        };
        let release = insert_release(
            &transaction,
            &release_request,
            manifest,
            &hash,
            "rollback",
            "published",
            &request.reason,
        )
        .await?;
        transaction.commit().await?;
        Ok(release)
    }

    async fn deprecate(
        &self,
        package_id: &str,
        version: &str,
        actor: &ContentActor,
        reason: &str,
        occurred_at: &str,
    ) -> Result<PackageRecord, ContentError> {
        let mut client = self.pool.get().await?;
        let transaction = client.transaction().await?;
        let updated = transaction
            .execute(
                "UPDATE content_package_versions
                    SET status = 'deprecated',
                        deprecated_at = $3::text::timestamptz,
                        deprecated_by = $4,
                        deprecation_reason = $5
                  WHERE package_id = $1::text::uuid
                    AND package_version = $2
                    AND status = 'published'",
                &[
                    &package_id,
                    &version,
                    &occurred_at,
                    &actor.actor_id,
                    &reason,
                ],
            )
            .await?;
        if updated == 0 {
            let current = transaction
                .query_opt(
                    "SELECT status FROM content_package_versions
                      WHERE package_id = $1::text::uuid AND package_version = $2",
                    &[&package_id, &version],
                )
                .await?;
            transaction.rollback().await?;
            let Some(current) = current else {
                return Err(ContentError::NotFound {
                    package_id: package_id.to_owned(),
                    version: version.to_owned(),
                });
            };
            return Err(ContentError::Lifecycle(format!(
                "cannot deprecate from status {}",
                current.get::<_, String>("status")
            )));
        }
        transaction
            .execute(
                "UPDATE content_releases
                    SET status = 'superseded', superseded_at = $3::text::timestamptz
                  WHERE package_id = $1::text::uuid
                    AND package_version = $2
                    AND status = 'active'",
                &[&package_id, &version, &occurred_at],
            )
            .await?;
        insert_lifecycle_event(
            &transaction,
            package_id,
            version,
            "deprecate",
            Some("published"),
            "deprecated",
            actor,
            Some(reason),
            occurred_at,
            &serde_json::json!({"reason": reason}),
        )
        .await?;
        transaction.commit().await?;
        drop(client);
        self.get_package(package_id, version)
            .await?
            .ok_or_else(|| ContentError::NotFound {
                package_id: package_id.to_owned(),
                version: version.to_owned(),
            })
    }

    async fn resolve_delivery(
        &self,
        scope: &DeliveryScope,
    ) -> Result<Option<DeliveryManifest>, ContentError> {
        let client = self.pool.get().await?;
        let subject = scope.subject_id.as_ref().map(EntityId::as_str);
        let topic = scope.topic_id.as_ref().map(EntityId::as_str);
        let objective = scope.objective_id.as_ref().map(EntityId::as_str);
        let row = client
            .query_opt(
                "SELECT r.id::text, m.manifest
                   FROM content_releases r
                   JOIN content_delivery_manifests m ON m.release_id = r.id
                  WHERE r.status = 'active'
                    AND r.channel = $1
                    AND r.locale = $2
                    AND r.schema_version = $3
                    AND (r.subject_id IS NULL OR r.subject_id = $4::text::uuid)
                    AND (r.topic_id IS NULL OR r.topic_id = $5::text::uuid)
                    AND (r.objective_id IS NULL OR r.objective_id = $6::text::uuid)
                    AND (r.platform IS NULL OR r.platform = $7)
                  ORDER BY (
                      (r.platform IS NOT NULL)::integer * 8
                      + (r.objective_id IS NOT NULL)::integer * 4
                      + (r.topic_id IS NOT NULL)::integer * 2
                      + (r.subject_id IS NOT NULL)::integer
                  ) DESC, r.created_at DESC, r.id
                  LIMIT 1",
                &[
                    &scope.channel,
                    &scope.locale,
                    &scope.schema_version,
                    &subject,
                    &topic,
                    &objective,
                    &scope.platform,
                ],
            )
            .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let manifest: Value = row.get("manifest");
        let manifest = serde_json::from_value(manifest).map_err(|error| {
            ContentError::Repository(format!("stored manifest is invalid: {error}"))
        })?;
        Ok(Some(manifest))
    }

    async fn get_release(&self, release_id: &str) -> Result<Option<ReleaseRecord>, ContentError> {
        let client = self.pool.get().await?;
        let row = client
            .query_opt(
                "SELECT r.id::text, r.channel, r.subject_id::text, r.topic_id::text,
                        r.objective_id::text, r.locale, r.schema_version, r.platform,
                        r.package_id::text, r.package_version, r.content_hash, r.git_revision,
                        r.reason, r.actor_id, r.status,
                        to_char(r.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created_at,
                        m.manifest
                   FROM content_releases r
                   JOIN content_delivery_manifests m ON m.release_id = r.id
                  WHERE r.id = $1::text::uuid",
                &[&release_id],
            )
            .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let scope = DeliveryScope {
            channel: row.get("channel"),
            subject_id: row
                .get::<_, Option<String>>("subject_id")
                .map(EntityId::parse)
                .transpose()
                .map_err(|error| ContentError::Repository(error.to_string()))?,
            topic_id: row
                .get::<_, Option<String>>("topic_id")
                .map(EntityId::parse)
                .transpose()
                .map_err(|error| ContentError::Repository(error.to_string()))?,
            objective_id: row
                .get::<_, Option<String>>("objective_id")
                .map(EntityId::parse)
                .transpose()
                .map_err(|error| ContentError::Repository(error.to_string()))?,
            locale: row.get("locale"),
            schema_version: row.get("schema_version"),
            platform: row.get("platform"),
        };
        let manifest: Value = row.get("manifest");
        Ok(Some(ReleaseRecord {
            release_id: row.get("id"),
            scope,
            package_id: row.get("package_id"),
            package_version: row.get("package_version"),
            content_hash: row.get("content_hash"),
            status: ReleaseStatus::parse(&row.get::<_, String>("status"))
                .ok_or_else(|| ContentError::Repository("unknown release status".to_owned()))?,
            git_revision: row.get("git_revision"),
            reason: Some(row.get("reason")),
            actor_id: row.get("actor_id"),
            created_at: row.get("created_at"),
            manifest: serde_json::from_value(manifest).map_err(|error| {
                ContentError::Repository(format!("stored manifest is invalid: {error}"))
            })?,
        }))
    }
}

fn parse_package(value: Value) -> Result<ContentPackage, ContentError> {
    ContentPackage::from_value(value)
        .map_err(|error| ContentError::Repository(format!("stored package is invalid: {error}")))
}

fn package_record_from_row(row: &Row) -> Result<PackageRecord, ContentError> {
    let mut package = parse_package(row.get("canonical_payload"))?;
    package.content_hash = Some(row.get::<_, String>("content_hash"));
    let status = row.get::<_, String>("status");
    Ok(PackageRecord {
        package,
        status: PackageStatus::parse(&status)
            .ok_or_else(|| ContentError::Repository(format!("unknown package status: {status}")))?,
        source_revision: row.get("source_revision"),
        created_by: row.get("created_by"),
        updated_at: row.get("updated_at"),
        validation: None,
    })
}

async fn load_validation(
    client: &Client,
    package_id: &str,
    version: &str,
) -> Result<Option<ValidationReport>, ContentError> {
    let row = client
        .query_opt(
            "SELECT report FROM content_package_validations
              WHERE package_id = $1::text::uuid AND package_version = $2
              ORDER BY created_at DESC LIMIT 1",
            &[&package_id, &version],
        )
        .await?;
    row.map(|row| {
        serde_json::from_value(row.get::<_, Value>("report")).map_err(|error| {
            ContentError::Repository(format!("stored validation report is invalid: {error}"))
        })
    })
    .transpose()
}

async fn supersede_active_releases(
    transaction: &Transaction<'_>,
    scope: &DeliveryScope,
    occurred_at: &str,
) -> Result<(), ContentError> {
    transaction
        .execute(
            "UPDATE content_releases
                SET status = 'superseded', superseded_at = $3::text::timestamptz
              WHERE channel = $1 AND scope_key = $2 AND status = 'active'",
            &[&scope.channel, &scope.scope_key(), &occurred_at],
        )
        .await?;
    Ok(())
}

async fn insert_release(
    transaction: &Transaction<'_>,
    request: &ReleaseRequest,
    manifest: &DeliveryManifest,
    package_hash: &str,
    action: &str,
    from_status: &str,
    reason: &str,
) -> Result<ReleaseRecord, ContentError> {
    let release_id = EntityId::parse(manifest.release_id.clone())
        .map_err(|error| ContentError::Invalid(format!("release id is not a UUID: {error}")))?;
    let manifest_value =
        serde_json::to_value(manifest).map_err(|error| ContentError::Invalid(error.to_string()))?;
    let subject = request.scope.subject_id.as_ref().map(EntityId::as_str);
    let topic = request.scope.topic_id.as_ref().map(EntityId::as_str);
    let objective = request.scope.objective_id.as_ref().map(EntityId::as_str);
    transaction
        .execute(
            "INSERT INTO content_releases (
                id, channel, scope_key, subject_id, topic_id, objective_id, locale,
                schema_version, platform, package_id, package_version, content_hash,
                git_revision, reason, actor_id, status, created_at
             ) VALUES (
                $1::text::uuid, $2, $3, $4::text::uuid, $5::text::uuid, $6::text::uuid,
                $7, $8, $9, $10::text::uuid, $11, $12, $13, $14, $15, 'active',
                $16::text::timestamptz
             )",
            &[
                &release_id.as_str(),
                &request.scope.channel,
                &request.scope.scope_key(),
                &subject,
                &topic,
                &objective,
                &request.scope.locale,
                &request.scope.schema_version,
                &request.scope.platform,
                &request.package_id,
                &request.package_version,
                &package_hash,
                &request.git_revision,
                &reason,
                &request.actor.actor_id,
                &request.occurred_at,
            ],
        )
        .await?;

    for delivered in &manifest.packages {
        let role = if delivered.package_id == request.package_id
            && delivered.package_version == request.package_version
        {
            "primary"
        } else {
            "dependency"
        };
        transaction
            .execute(
                "INSERT INTO content_release_packages (
                    release_id, package_id, package_version, content_hash, role
                 ) VALUES ($1::text::uuid, $2::text::uuid, $3, $4, $5)",
                &[
                    &release_id.as_str(),
                    &delivered.package_id,
                    &delivered.package_version,
                    &delivered.content_hash,
                    &role,
                ],
            )
            .await?;
    }

    transaction
        .execute(
            "INSERT INTO content_delivery_manifests (
                id, release_id, manifest, content_hash
             ) VALUES ($1::text::uuid, $2::text::uuid, $3::jsonb, $4)",
            &[
                &EntityId::generate().as_str(),
                &release_id.as_str(),
                &manifest_value,
                &manifest.content_hash,
            ],
        )
        .await?;

    insert_lifecycle_event(
        transaction,
        &request.package_id,
        &request.package_version,
        action,
        Some(from_status),
        "published",
        &request.actor,
        Some(reason),
        &request.occurred_at,
        &serde_json::json!({
            "release_id": release_id.as_str(),
            "scope_key": request.scope.scope_key(),
            "manifest_hash": manifest.content_hash,
            "git_revision": request.git_revision,
        }),
    )
    .await?;

    Ok(ReleaseRecord {
        release_id: release_id.into_string(),
        scope: request.scope.clone(),
        package_id: request.package_id.clone(),
        package_version: request.package_version.clone(),
        content_hash: package_hash.to_owned(),
        status: ReleaseStatus::Active,
        git_revision: request.git_revision.clone(),
        reason: Some(reason.to_owned()),
        actor_id: request.actor.actor_id.clone(),
        created_at: request.occurred_at.clone(),
        manifest: manifest.clone(),
    })
}

#[allow(clippy::too_many_arguments)]
async fn insert_lifecycle_event(
    transaction: &Transaction<'_>,
    package_id: &str,
    package_version: &str,
    action: &str,
    from_status: Option<&str>,
    to_status: &str,
    actor: &ContentActor,
    reason: Option<&str>,
    occurred_at: &str,
    details: &Value,
) -> Result<(), ContentError> {
    transaction
        .execute(
            "INSERT INTO content_lifecycle_events (
                id, package_id, package_version, action, from_status, to_status,
                actor_id, actor_role, reason, occurred_at, details
             ) VALUES (
                $1::text::uuid, $2::text::uuid, $3, $4, $5, $6, $7, $8, $9,
                $10::text::timestamptz, $11::jsonb
             )",
            &[
                &EntityId::generate().as_str(),
                &package_id,
                &package_version,
                &action,
                &from_status,
                &to_status,
                &actor.actor_id,
                &actor.role.as_str(),
                &reason,
                &occurred_at,
                &details,
            ],
        )
        .await?;
    Ok(())
}
