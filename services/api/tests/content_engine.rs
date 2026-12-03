//! End-to-end synthetic Content Engine workflow without PostgreSQL.
//!
//! The same canonical fixture, validator, service and lifecycle used by the
//! CLI and PostgreSQL adapter are exercised here. These tests prove the
//! workflow contract, not pedagogical quality.

use quira_api::{
    content::{
        ContentError, ContentRepository, ContentService, DeliveryScope, ReleaseRequest,
        RollbackRequest, memory::MemoryContentRepository,
    },
    domain::{
        content::{
            ActorRole, CONTENT_DELIVERY_SCHEMA_VERSION, ContentActor, ContentPackage,
            PackageStatus, diff_packages,
        },
        ids::EntityId,
    },
};

const VALID_PACKAGE: &str = include_str!("fixtures/content/valid_lesson.quira.json");
const INVALID_PACKAGE: &str = include_str!("fixtures/content/invalid_answer_key.quira.json");

const SOURCE: &str = "01920000-0000-7000-8000-000000000013";
const SUBJECT: &str = "01920000-0000-7000-8000-000000000010";
const TOPIC: &str = "01920000-0000-7000-8000-000000000011";
const OBJECTIVE: &str = "01920000-0000-7000-8000-000000000012";
const QUESTION: &str = "01920000-0000-7000-8000-000000000014";
const OTHER_SUBJECT: &str = "01920000-0000-7000-8000-000000000030";

fn repository() -> MemoryContentRepository {
    let repository = MemoryContentRepository::new();
    repository.seed_source(SOURCE);
    repository.seed_subject(SUBJECT);
    repository.seed_topic(TOPIC, SUBJECT);
    repository.seed_objective(OBJECTIVE, TOPIC, SUBJECT);
    repository.seed_question_version(
        QUESTION,
        OBJECTIVE,
        "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd",
    );
    repository
}

fn package(json: &str) -> ContentPackage {
    ContentPackage::parse(json).expect("fixture must parse")
}

fn actors() -> (ContentActor, ContentActor, ContentActor) {
    (
        ContentActor::human("author-1", ActorRole::Author).expect("author"),
        ContentActor::human("reviewer-1", ActorRole::Reviewer).expect("reviewer"),
        ContentActor::human("publisher-1", ActorRole::Publisher).expect("publisher"),
    )
}

fn scope() -> DeliveryScope {
    DeliveryScope {
        channel: "stable".to_owned(),
        subject_id: Some(EntityId::parse(SUBJECT).expect("subject")),
        topic_id: None,
        objective_id: None,
        locale: "en-NG".to_owned(),
        schema_version: CONTENT_DELIVERY_SCHEMA_VERSION.to_owned(),
        platform: None,
    }
}

#[tokio::test]
async fn full_synthetic_publish_rollback_deprecate_workflow() {
    let repository = repository();
    let service = ContentService::new(repository);
    let (author, reviewer, publisher) = actors();
    let started = "2026-11-28T12:00:00Z";

    let (record, report) = service
        .ingest_and_validate(package(VALID_PACKAGE), &author, Some("abc123"), started)
        .await
        .expect("draft must validate");
    assert!(report.valid, "{:#?}", report.issues);
    assert_eq!(record.status, PackageStatus::Validated);
    let hash_v1 = record.package.content_hash.clone().expect("sealed hash");
    assert_eq!(record.source_revision.as_deref(), Some("abc123"));

    let approved = service
        .approve(
            record.package.package_id.as_str(),
            &record.package.package_version,
            &hash_v1,
            &reviewer,
            "2026-11-28T12:05:00Z",
        )
        .await
        .expect("approval must succeed");
    assert_eq!(approved.status, PackageStatus::Approved);
    assert_eq!(approved.package.approved_by.as_deref(), Some("reviewer-1"));

    let release_id = EntityId::generate().into_string();
    let manifest = service
        .build_manifest(&release_id, &scope(), &approved.package, started)
        .await
        .expect("manifest");
    assert_eq!(manifest.packages.len(), 1);
    assert_eq!(manifest.packages[0].content_hash, hash_v1);

    let release_request = ReleaseRequest {
        package_id: record.package.package_id.as_str().to_owned(),
        package_version: record.package.package_version.clone(),
        scope: scope(),
        git_revision: Some("abc123".to_owned()),
        reason: "synthetic release".to_owned(),
        actor: publisher.clone(),
        occurred_at: "2026-11-28T12:10:00Z".to_owned(),
    };
    let release = service
        .release(&release_request, &manifest)
        .await
        .expect("release must succeed");
    assert_eq!(release.status, quira_api::content::ReleaseStatus::Active);
    assert_eq!(release.content_hash, hash_v1);

    let delivered = service
        .delivery(&scope())
        .await
        .expect("delivery query")
        .expect("active manifest");
    assert_eq!(delivered.packages.len(), 1);
    assert_eq!(delivered.packages[0].package_version, "1.0.0");
    assert_eq!(delivered.content_hash, manifest.content_hash);

    // A different subject must not receive this release.
    let mut other_scope = scope();
    other_scope.subject_id = Some(EntityId::parse(OTHER_SUBJECT).expect("subject"));
    assert!(
        service
            .delivery(&other_scope)
            .await
            .expect("query")
            .is_none()
    );

    // Version 2 supersedes version 1 for new sessions.
    let mut version_two = package(VALID_PACKAGE);
    version_two.package_version = "1.1.0".to_owned();
    version_two.title = "Synthetic fractions: halves (revised)".to_owned();
    let (record_v2, report_v2) = service
        .ingest_and_validate(version_two, &author, Some("def456"), started)
        .await
        .expect("version two draft");
    assert!(report_v2.valid, "{:#?}", report_v2.issues);
    let hash_v2 = record_v2.package.content_hash.clone().expect("hash");
    assert_ne!(hash_v1, hash_v2);
    let approved_v2 = service
        .approve(
            record_v2.package.package_id.as_str(),
            &record_v2.package.package_version,
            &hash_v2,
            &reviewer,
            "2026-11-28T12:15:00Z",
        )
        .await
        .expect("approve v2");
    let manifest_v2 = service
        .build_manifest(
            &EntityId::generate().into_string(),
            &scope(),
            &approved_v2.package,
            started,
        )
        .await
        .expect("manifest v2");
    let request_v2 = ReleaseRequest {
        package_id: approved_v2.package.package_id.as_str().to_owned(),
        package_version: approved_v2.package.package_version.clone(),
        scope: scope(),
        git_revision: Some("def456".to_owned()),
        reason: "synthetic release v2".to_owned(),
        actor: publisher.clone(),
        occurred_at: "2026-11-28T12:20:00Z".to_owned(),
    };
    service
        .release(&request_v2, &manifest_v2)
        .await
        .expect("release v2");
    let delivered_v2 = service
        .delivery(&scope())
        .await
        .expect("delivery")
        .expect("manifest");
    assert_eq!(delivered_v2.packages[0].package_version, "1.1.0");

    // Roll back to the still-published v1. The faulty v2 remains readable.
    let rollback_id = EntityId::generate().into_string();
    let rollback_manifest = service
        .build_manifest(&rollback_id, &scope(), &approved.package, started)
        .await
        .expect("rollback manifest");
    let rollback = service
        .rollback(
            &RollbackRequest {
                package_id: record.package.package_id.as_str().to_owned(),
                package_version: "1.0.0".to_owned(),
                scope: scope(),
                git_revision: Some("abc123".to_owned()),
                reason: "synthetic rollback".to_owned(),
                actor: publisher.clone(),
                occurred_at: "2026-11-28T12:25:00Z".to_owned(),
            },
            &rollback_manifest,
        )
        .await
        .expect("rollback");
    assert_eq!(rollback.status, quira_api::content::ReleaseStatus::Active);
    let delivered_after_rollback = service
        .delivery(&scope())
        .await
        .expect("delivery")
        .expect("manifest");
    assert_eq!(
        delivered_after_rollback.packages[0].package_version,
        "1.0.0"
    );

    // Deprecation removes v2 from new delivery without deleting its history.
    let deprecated = service
        .deprecate(
            approved_v2.package.package_id.as_str(),
            &approved_v2.package.package_version,
            &publisher,
            "synthetic deprecation",
            "2026-11-28T12:30:00Z",
        )
        .await
        .expect("deprecate v2");
    assert_eq!(deprecated.status, PackageStatus::Deprecated);
    assert_eq!(
        deprecated.package.deprecation_reason.as_deref(),
        Some("synthetic deprecation")
    );
    let still_v1 = service
        .delivery(&scope())
        .await
        .expect("delivery")
        .expect("manifest");
    assert_eq!(still_v1.packages[0].package_version, "1.0.0");

    let history = service
        .repository()
        .get_package(
            approved_v2.package.package_id.as_str(),
            &approved_v2.package.package_version,
        )
        .await
        .expect("history query")
        .expect("deprecated version remains readable");
    assert_eq!(history.status, PackageStatus::Deprecated);
}

#[tokio::test]
async fn invalid_packages_are_persisted_as_drafts_and_cannot_be_approved() {
    let repository = repository();
    let service = ContentService::new(repository);
    let (author, reviewer, _publisher) = actors();

    let (record, report) = service
        .ingest_and_validate(
            package(INVALID_PACKAGE),
            &author,
            None,
            "2026-11-28T12:00:00Z",
        )
        .await
        .expect("invalid draft is still stored");
    assert!(!report.valid);
    assert!(report.has_code("answer_key_not_acceptable"));
    assert_eq!(record.status, PackageStatus::Draft);
    assert!(record.validation.is_some());

    let result = service
        .approve(
            record.package.package_id.as_str(),
            &record.package.package_version,
            record.package.content_hash.as_deref().expect("hash"),
            &reviewer,
            "2026-11-28T12:05:00Z",
        )
        .await;
    assert!(result.is_err());
}

#[tokio::test]
async fn ai_and_wrong_hashes_cannot_approve() {
    let repository = repository();
    let service = ContentService::new(repository);
    let (author, _reviewer, _publisher) = actors();
    let (record, _) = service
        .ingest_and_validate(
            package(VALID_PACKAGE),
            &author,
            None,
            "2026-11-28T12:00:00Z",
        )
        .await
        .expect("valid draft");
    let hash = record.package.content_hash.as_deref().expect("hash");

    let ai = ContentActor::ai("agent-1").expect("AI actor");
    let error = service
        .approve(
            record.package.package_id.as_str(),
            &record.package.package_version,
            hash,
            &ai,
            "2026-11-28T12:05:00Z",
        )
        .await
        .expect_err("AI cannot approve");
    assert!(matches!(error, ContentError::Unauthorized { .. }));

    let reviewer = ContentActor::human("reviewer-1", ActorRole::Reviewer).expect("reviewer");
    let error = service
        .approve(
            record.package.package_id.as_str(),
            &record.package.package_version,
            &"0".repeat(64),
            &reviewer,
            "2026-11-28T12:05:00Z",
        )
        .await
        .expect_err("wrong hash cannot approve");
    assert!(matches!(error, ContentError::Invalid(_)));
}

#[tokio::test]
async fn published_versions_cannot_be_edited_or_released_before_approval() {
    let repository = repository();
    let service = ContentService::new(repository);
    let (author, reviewer, publisher) = actors();
    let started = "2026-11-28T12:00:00Z";

    let (record, _) = service
        .ingest_and_validate(package(VALID_PACKAGE), &author, None, started)
        .await
        .expect("valid draft");
    let hash = record.package.content_hash.clone().expect("hash");

    let unapproved_release = ReleaseRequest {
        package_id: record.package.package_id.as_str().to_owned(),
        package_version: record.package.package_version.clone(),
        scope: scope(),
        git_revision: None,
        reason: "not approved".to_owned(),
        actor: publisher.clone(),
        occurred_at: started.to_owned(),
    };
    let manifest = service
        .build_manifest(
            &EntityId::generate().into_string(),
            &scope(),
            &record.package,
            started,
        )
        .await
        .expect("manifest");
    assert!(
        service
            .release(&unapproved_release, &manifest)
            .await
            .is_err()
    );

    let approved = service
        .approve(
            record.package.package_id.as_str(),
            &record.package.package_version,
            &hash,
            &reviewer,
            "2026-11-28T12:05:00Z",
        )
        .await
        .expect("approve");
    let manifest = service
        .build_manifest(
            &EntityId::generate().into_string(),
            &scope(),
            &approved.package,
            started,
        )
        .await
        .expect("manifest");
    service
        .release(
            &ReleaseRequest {
                package_id: record.package.package_id.as_str().to_owned(),
                package_version: record.package.package_version.clone(),
                scope: scope(),
                git_revision: None,
                reason: "release".to_owned(),
                actor: publisher.clone(),
                occurred_at: "2026-11-28T12:10:00Z".to_owned(),
            },
            &manifest,
        )
        .await
        .expect("release");

    let mut edited = package(VALID_PACKAGE);
    edited.title = "Attempted in-place edit".to_owned();
    let error = service
        .ingest_and_validate(edited, &author, None, started)
        .await
        .expect_err("published version cannot be edited");
    assert!(matches!(error, ContentError::Conflict(_)));

    let mut draft = package(VALID_PACKAGE);
    draft.package_version = "2.0.0".to_owned();
    let (draft_record, _) = service
        .ingest_and_validate(draft, &author, None, started)
        .await
        .expect("new draft version");
    let rollback_error = service
        .rollback(
            &RollbackRequest {
                package_id: draft_record.package.package_id.as_str().to_owned(),
                package_version: draft_record.package.package_version.clone(),
                scope: scope(),
                git_revision: None,
                reason: "draft target".to_owned(),
                actor: publisher,
                occurred_at: "2026-11-28T12:20:00Z".to_owned(),
            },
            &manifest,
        )
        .await
        .expect_err("draft cannot be a rollback target");
    assert!(matches!(rollback_error, ContentError::Incomplete(_)));
}

#[tokio::test]
async fn dependency_closure_is_included_in_delivery_manifest() {
    let repository = repository();
    let service = ContentService::new(repository);
    let (author, reviewer, publisher) = actors();
    let started = "2026-11-28T12:00:00Z";

    let mut dependency = package(VALID_PACKAGE);
    dependency.package_id =
        EntityId::parse("01920000-0000-7000-8000-000000000040").expect("dependency id");
    dependency.package_version = "1.0.0".to_owned();
    dependency.title = "Synthetic prerequisite package".to_owned();
    dependency.seal().expect("seal dependency");
    service
        .repository()
        .seed_published(dependency.clone())
        .expect("seed dependency");

    let mut main = package(VALID_PACKAGE);
    main.dependencies
        .push(quira_api::domain::content::Dependency {
            kind: quira_api::domain::content::DependencyKind::Package,
            id: dependency.package_id.as_str().to_owned(),
            version: Some("1.0.0".to_owned()),
            required: true,
        });
    main.seal().expect("seal main");
    let (record, report) = service
        .ingest_and_validate(main, &author, None, started)
        .await
        .expect("main draft");
    assert!(report.valid, "{:#?}", report.issues);
    let hash = record.package.content_hash.clone().expect("hash");
    let approved = service
        .approve(
            record.package.package_id.as_str(),
            &record.package.package_version,
            &hash,
            &reviewer,
            "2026-11-28T12:05:00Z",
        )
        .await
        .expect("approve");
    let manifest = service
        .build_manifest(
            &EntityId::generate().into_string(),
            &scope(),
            &approved.package,
            started,
        )
        .await
        .expect("manifest");
    assert_eq!(manifest.packages.len(), 2);
    assert_eq!(manifest.dependency_closure.len(), 2);
    assert!(
        manifest
            .dependency_closure
            .contains(&format!("{}@1.0.0", dependency.package_id))
    );

    service
        .release(
            &ReleaseRequest {
                package_id: record.package.package_id.as_str().to_owned(),
                package_version: record.package.package_version.clone(),
                scope: scope(),
                git_revision: None,
                reason: "dependency release".to_owned(),
                actor: publisher,
                occurred_at: "2026-11-28T12:10:00Z".to_owned(),
            },
            &manifest,
        )
        .await
        .expect("release");
    let delivered = service
        .delivery(&scope())
        .await
        .expect("delivery")
        .expect("manifest");
    assert_eq!(delivered.packages.len(), 2);
}

#[test]
fn package_diff_is_deterministic_and_reports_changes() {
    let left = package(VALID_PACKAGE);
    let mut right = package(VALID_PACKAGE);
    right.title = "Changed title".to_owned();
    right.lessons[0].estimated_minutes = 30;
    let diff = diff_packages(&left, &right).expect("diff");
    assert_eq!(diff.changed, 2);
    assert!(diff.changes.iter().any(|change| change.path == "title"));
    assert!(
        diff.changes
            .iter()
            .any(|change| change.path == "lessons[0].estimated_minutes")
    );
}
