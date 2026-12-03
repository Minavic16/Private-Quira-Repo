//! Static contract tests for the Content Engine migration.
//!
//! These tests read the forward migration as text. They prove the declared
//! storage surface and its guards without requiring a PostgreSQL server. Live
//! behaviour is exercised by the gated PostgreSQL test and the PGlite script.

const CONTENT: &str = include_str!("../migrations/20261128000100_content_engine.sql");

const EXPECTED_TABLES: &[&str] = &[
    "content_package_versions",
    "content_package_subjects",
    "content_package_topics",
    "content_package_objectives",
    "content_package_dependencies",
    "content_package_questions",
    "content_assets",
    "content_package_assets",
    "content_package_validations",
    "content_releases",
    "content_release_packages",
    "content_delivery_manifests",
    "content_lifecycle_events",
];

#[test]
fn content_migration_declares_the_expected_schema() {
    for table in EXPECTED_TABLES {
        assert!(
            CONTENT.contains(&format!("CREATE TABLE {table} (")),
            "missing table declaration: {table}"
        );
    }
    assert!(CONTENT.contains("INSERT INTO app_metadata (key, value)"));
    assert!(CONTENT.contains("'schema_stage', 'content_engine'"));
}

#[test]
fn content_migration_is_forward_only_and_preserves_history() {
    let normalized = CONTENT.to_ascii_uppercase();
    for forbidden in [
        "DROP TABLE",
        "DROP COLUMN",
        "ALTER TABLE",
        "TRUNCATE",
        "DELETE FROM",
        "ON DELETE CASCADE",
    ] {
        assert!(
            !normalized.contains(forbidden),
            "the content migration must not contain {forbidden}"
        );
    }

    for trigger in [
        "content_package_validations_append_only",
        "content_release_packages_append_only",
        "content_delivery_manifests_append_only",
        "content_lifecycle_events_append_only",
        "content_releases_reject_delete",
        "content_assets_reject_mutation",
    ] {
        assert!(
            CONTENT.contains(trigger),
            "missing append-only protection: {trigger}"
        );
    }
}

#[test]
fn content_lifecycle_and_immutability_are_database_enforced() {
    for fragment in [
        "CREATE OR REPLACE FUNCTION quira_guard_content_package_mutation()",
        "CREATE OR REPLACE FUNCTION quira_guard_content_child()",
        "CREATE OR REPLACE FUNCTION quira_reject_content_package_delete()",
        "CREATE TRIGGER content_package_versions_reject_delete",
        "CREATE OR REPLACE FUNCTION quira_guard_content_release_mutation()",
        "CREATE OR REPLACE FUNCTION quira_validate_content_release()",
        "CREATE OR REPLACE FUNCTION quira_validate_content_release_package()",
        "CREATE TRIGGER content_package_versions_guard_mutation",
        "CREATE TRIGGER content_releases_guard_mutation",
        "CREATE TRIGGER content_releases_validate",
        "CREATE TRIGGER content_release_packages_validate",
        "approved or published content package payload is immutable",
        "illegal content package transition from % to %",
        "only an active release may be superseded",
        "release package %@% is %, not published",
        "release content hash does not match the published package",
    ] {
        assert!(
            CONTENT.contains(fragment),
            "missing lifecycle guard: {fragment}"
        );
    }

    // Every child table that carries package content must use the same guard.
    for table in [
        "content_package_subjects",
        "content_package_topics",
        "content_package_objectives",
        "content_package_dependencies",
        "content_package_questions",
        "content_package_assets",
    ] {
        assert!(
            CONTENT.contains(&format!(
                "ON {table}\nFOR EACH ROW EXECUTE FUNCTION quira_guard_content_child();"
            )),
            "{table} must be immutable once its package leaves draft"
        );
    }
}

#[test]
fn published_versions_are_unique_per_scope_and_content_addressed() {
    assert!(CONTENT.contains(
        "CREATE UNIQUE INDEX content_releases_active_unique\n    ON content_releases (channel, scope_key)\n    WHERE status = 'active'"
    ));
    assert!(CONTENT.contains("content_hash text NOT NULL CHECK (content_hash ~ '^[0-9a-f]{64}$')"));
    assert!(CONTENT.contains("FOREIGN KEY (package_id, package_version)"));
    assert!(CONTENT.contains("CHECK (status = 'active' OR superseded_at IS NOT NULL)"));
}

#[test]
fn question_publication_stays_distinct_from_package_publication() {
    // Packages reference the existing question bank; they do not create a
    // second question lifecycle or mutate the question tables.
    assert!(
        CONTENT.contains(
            "question_version_id uuid REFERENCES question_versions(id) ON DELETE RESTRICT"
        )
    );
    assert!(!CONTENT.contains("CREATE TABLE questions"));
    assert!(!CONTENT.contains("CREATE TABLE question_versions"));
    assert!(!CONTENT.contains("ALTER TABLE questions"));
    assert!(!CONTENT.contains("ALTER TABLE question_versions"));

    // A package release requires the package version to be published, while a
    // package may only reference question versions that are already published.
    assert!(CONTENT.contains("IF v_status <> 'published' THEN"));
    assert!(CONTENT.contains("release package %@% is %, not published"));
}

#[test]
fn deprecation_metadata_is_separate_from_the_content_hash() {
    for column in [
        "approved_at",
        "approved_by",
        "published_at",
        "published_by",
        "deprecated_at",
        "deprecated_by",
        "deprecation_reason",
    ] {
        assert!(
            CONTENT.contains(column),
            "missing lifecycle metadata column: {column}"
        );
    }
    assert!(CONTENT.contains("canonical_payload jsonb NOT NULL"));
    assert!(CONTENT.contains("content_hash text NOT NULL"));
    assert!(!CONTENT.to_ascii_lowercase().contains("mastery"));
}
