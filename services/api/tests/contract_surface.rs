//! Static contract tests that do not require PostgreSQL, Flutter or Docker.
//!
//! They protect the parts of Phase 2 that can be checked from source alone: the
//! declared schema surface, append-only history, educational CHECK constraints
//! and the published OpenAPI document. The live database behaviour is exercised
//! separately by the gated integration test.

use std::collections::HashSet;

use serde_json::Value;

const FOUNDATION: &str = include_str!("../migrations/20261030000100_foundation.sql");
const DOMAIN: &str = include_str!("../migrations/20261030000200_domain_foundation.sql");
const OPENAPI: &str = include_str!("../../../contracts/openapi/quira.v1.json");

const EXPECTED_TABLES: &[&str] = &[
    "learner_profiles",
    "curriculum_sources",
    "subjects",
    "topics",
    "learning_objectives",
    "competencies",
    "objective_competencies",
    "objective_prerequisites",
    "misconception_catalog",
    "mastery_criteria",
    "questions",
    "question_versions",
    "assessment_criteria",
    "learning_sessions",
    "assessment_sessions",
    "responses",
    "response_interpretations",
    "evidence_records",
    "misconception_hypotheses",
    "hypothesis_evidence",
    "diagnostic_findings",
    "diagnostic_finding_evidence",
    "interventions",
    "mastery_evaluations",
    "mastery_dimension_evaluations",
    "mastery_evidence",
    "curriculum_external_refs",
    "entity_status_transitions",
    "audit_events",
];

#[test]
fn the_phase_two_migration_declares_the_expected_schema() {
    for table in EXPECTED_TABLES {
        let declaration = format!("CREATE TABLE {table} (");
        assert!(
            DOMAIN.contains(&declaration),
            "missing table declaration: {table}"
        );
    }

    assert!(FOUNDATION.contains("CREATE TABLE IF NOT EXISTS app_metadata"));
    assert!(DOMAIN.contains(
        "INSERT INTO app_metadata (key, value)\nVALUES ('schema_stage', 'phase_2_domain_foundation')"
    ));
}

#[test]
fn history_is_append_only_where_the_domain_requires_it() {
    for trigger in [
        "question_versions_append_only",
        "assessment_criteria_append_only",
        "response_interpretations_append_only",
        "evidence_records_append_only",
        "hypothesis_evidence_append_only",
        "diagnostic_finding_evidence_append_only",
        "mastery_evaluations_append_only",
        "mastery_dimension_evaluations_append_only",
        "mastery_evidence_append_only",
        "entity_status_transitions_append_only",
        "audit_events_append_only",
        "responses_reject_delete",
    ] {
        assert!(
            DOMAIN.contains(trigger),
            "missing append-only protection: {trigger}"
        );
    }

    assert!(DOMAIN.contains("CREATE OR REPLACE FUNCTION quira_reject_mutation()"));
    assert!(DOMAIN.contains("CREATE OR REPLACE FUNCTION quira_guard_response_mutation()"));
    assert!(DOMAIN.contains("submitted or voided responses are immutable"));

    for table in [
        "question_versions",
        "responses",
        "response_interpretations",
        "evidence_records",
        "misconception_hypotheses",
        "diagnostic_findings",
        "mastery_evaluations",
    ] {
        assert!(
            DOMAIN.contains(&format!("{table}_supersedes_unique")),
            "{table} must support superseding instead of mutation"
        );
    }
}

#[test]
fn phase_two_does_not_add_destructive_migration_statements() {
    let normalized = DOMAIN.to_ascii_uppercase();
    for forbidden in ["DROP TABLE", "DROP COLUMN", "TRUNCATE", "DELETE FROM"] {
        assert!(
            !normalized.contains(forbidden),
            "phase two migrations must preserve history; found {forbidden}"
        );
    }
    assert!(!normalized.contains("ON DELETE CASCADE"));
}

#[test]
fn educational_invariants_are_enforced_by_the_database() {
    let required_fragments = [
        // A single observation cannot be a competence or gap conclusion.
        "CHECK (classification = 'insufficient_evidence' OR basis <> 'single_observation')",
        "CHECK (classification = 'insufficient_evidence' OR validation_status IN (",
        // Direction must agree with the classification.
        "CHECK (classification <> 'demonstrated_competence' OR direction = 'supports')",
        "CHECK (classification <> 'identified_gap' OR direction = 'contradicts')",
        // AI conclusions need human validation and provider identity.
        "CHECK (NOT (origin = 'ai' AND classification <> 'insufficient_evidence')",
        "CHECK (NOT (origin = 'ai') OR (",
        // Retention and transfer carry their own conditions. The nullable
        // columns must be checked with IS NOT NULL: a bare length(btrim(NULL))
        // evaluates to NULL and would bypass the CHECK.
        "CHECK (dimension <> 'retention' OR delay_since_instruction_seconds IS NOT NULL)",
        "transfer_context IS NOT NULL AND length(btrim(transfer_context)) > 0",
        "CHECK (dimension <> 'retention' OR minimum_delay_seconds IS NOT NULL)",
        "CHECK (dimension <> 'transfer' OR requires_transfer_context)",
        // CDG mappings remain verified / inferred / unverified and unambiguous.
        "CHECK (num_nonnulls(",
        "CHECK (mapping_status <> 'verified' OR confidence IS NOT NULL)",
        // Topics cannot form a cross-subject or self-parenting hierarchy.
        "CHECK (parent_topic_id IS NULL OR parent_topic_id <> id)",
        "FOREIGN KEY (parent_topic_id, subject_id)",
        // Question versions are immutable and carry their objective.
        "FOREIGN KEY (question_id, objective_id)",
        // Drafts may be incomplete; submitted responses cannot be empty.
        "CHECK (status <> 'submitted'",
        // Mastery has no universal percentage and no score column.
        "CHECK (status IN (",
    ];

    for fragment in required_fragments {
        assert!(
            DOMAIN.contains(fragment),
            "missing educational constraint: {fragment}"
        );
    }

    for fragment in [
        "OR length(btrim(transfer_context)) > 0",
        "OR length(btrim(void_reason)) > 0",
        "OR length(btrim(outcome_notes)) > 0",
        "OR (length(btrim(provider)) > 0",
    ] {
        assert!(
            !DOMAIN.contains(fragment),
            "nullable CHECK remains bypassable through NULL: {fragment}"
        );
    }

    assert!(DOMAIN.contains("void_reason IS NOT NULL AND length(btrim(void_reason)) > 0"));
    assert!(DOMAIN.contains("outcome_notes IS NOT NULL AND length(btrim(outcome_notes)) > 0"));
    assert!(DOMAIN.contains("provider IS NOT NULL AND length(btrim(provider)) > 0"));
    assert!(DOMAIN.contains("model IS NOT NULL AND length(btrim(model)) > 0"));

    assert!(
        !DOMAIN.to_ascii_lowercase().contains("mastery_percentage"),
        "mastery must remain objective- and dimension-specific"
    );
}

#[test]
fn mastery_and_diagnosis_links_are_bound_to_the_same_learner_and_objective() {
    assert!(DOMAIN.contains("UNIQUE (id, learner_id, objective_id)"));
    assert!(DOMAIN.contains("FOREIGN KEY (mastery_evaluation_id, learner_id, objective_id)"));
    assert!(DOMAIN.contains("FOREIGN KEY (evidence_id, learner_id, objective_id, dimension)"));
    assert!(DOMAIN.contains("FOREIGN KEY (criterion_id, objective_id, dimension)"));
    assert!(DOMAIN.contains("FOREIGN KEY (finding_id, learner_id, objective_id)"));
    assert!(DOMAIN.contains("FOREIGN KEY (hypothesis_id, learner_id, objective_id)"));
    assert!(DOMAIN.contains(
        "a mastered evaluation requires at least two independent validated supporting observations"
    ));
    assert!(DOMAIN.contains(
        "a confirmed diagnosis requires at least two independent validated supporting evidence records"
    ));
    assert!(DOMAIN.contains("CREATE CONSTRAINT TRIGGER mastery_evaluations_validate"));
    assert!(DOMAIN.contains("CREATE CONSTRAINT TRIGGER mastery_dimension_evaluations_validate"));
    assert!(DOMAIN.contains("CREATE CONSTRAINT TRIGGER mastery_evidence_validate"));
    assert!(DOMAIN.contains("CREATE CONSTRAINT TRIGGER diagnostic_findings_validate"));
    assert!(DOMAIN.contains("CREATE CONSTRAINT TRIGGER diagnostic_finding_evidence_validate"));
    assert!(DOMAIN.contains(
        "a not_mastered evaluation requires a definite not_met dimension and no unresolved dimensions"
    ));
    assert!(DOMAIN.contains(
        "an insufficient evaluation requires an insufficient dimension and no conflicting dimension"
    ));
}

#[test]
fn historical_supersession_and_session_links_stay_within_one_learner() {
    assert!(DOMAIN.contains("FOREIGN KEY (learning_session_id, learner_id)"));
    assert!(DOMAIN.contains("FOREIGN KEY (supersedes_response_id, learner_id)"));
    assert!(DOMAIN.contains("FOREIGN KEY (response_id, learner_id)"));
    assert!(DOMAIN.contains("FOREIGN KEY (interpretation_id, response_id)"));
    assert!(DOMAIN.contains("FOREIGN KEY (supersedes_id, response_id)"));
    assert!(DOMAIN.contains("FOREIGN KEY (supersedes_version_id, question_id)"));
    assert!(DOMAIN.contains("FOREIGN KEY (finding_id, learner_id, objective_id)"));
    assert!(DOMAIN.contains("UNIQUE (id, learner_id,"));
}

#[test]
fn open_api_document_is_valid_json_with_the_implemented_surface() {
    let document: Value = serde_json::from_str(OPENAPI).expect("OpenAPI document must be JSON");

    assert_eq!(document["openapi"], "3.1.0");
    assert_eq!(document["info"]["version"], env!("CARGO_PKG_VERSION"));

    let paths = document["paths"]
        .as_object()
        .expect("paths must be an object");
    for path in [
        "/api/v1/curriculum/subjects",
        "/api/v1/curriculum/subjects/{subject_id}",
        "/api/v1/curriculum/topics/{topic_id}",
        "/api/v1/curriculum/objectives/{objective_id}",
        "/api/v1/curriculum/competencies",
        "/api/v1/auth/guest",
        "/api/v1/auth/sign-in",
        "/api/v1/auth/session",
        "/api/v1/auth/sessions/{session_id}",
        "/api/v1/auth/guest/convert",
        "/api/v1/auth/password/forgot",
        "/api/v1/auth/password/reset",
        "/api/v1/content/delivery",
        "/api/v1/learning/sessions",
        "/api/v1/learning/sessions/{session_id}/next",
        "/api/v1/learning/sessions/{session_id}/responses",
        "/api/v1/learning/sessions/{session_id}/steps/{step_id}/complete",
        "/api/v1/learning/sessions/{session_id}/pause",
        "/api/v1/learning/sessions/{session_id}/resume",
        "/api/v1/learning/sessions/{session_id}/complete",
        "/api/v1/learning/progress",
        "/api/v1/staff/content/packages",
        "/api/v1/staff/content/packages/{package_id}/versions/{version}",
        "/api/v1/staff/content/packages/{package_id}/versions/{version}/approve",
        "/api/v1/staff/content/packages/{package_id}/versions/{version}/release",
        "/api/v1/staff/content/packages/{package_id}/versions/{version}/deprecate",
    ] {
        assert!(paths.contains_key(path), "missing OpenAPI path: {path}");
    }

    let operation_ids: Vec<&str> = paths
        .values()
        .flat_map(|item| item.as_object().into_iter().flatten())
        .filter_map(|(_, operation)| operation["operationId"].as_str())
        .collect();
    let unique: HashSet<&str> = operation_ids.iter().copied().collect();
    assert_eq!(
        unique.len(),
        operation_ids.len(),
        "operationId values must be unique"
    );

    let security_schemes = document["components"]["securitySchemes"]
        .as_object()
        .expect("securitySchemes must be an object");
    assert_eq!(
        security_schemes["bearerAuth"]["scheme"], "bearer",
        "the API must declare the opaque bearer scheme"
    );

    for path in [
        "/api/v1/auth/session",
        "/api/v1/content/delivery",
        "/api/v1/learning/sessions",
        "/api/v1/learning/progress",
        "/api/v1/staff/content/packages",
    ] {
        let operations = paths[path]
            .as_object()
            .expect("path item must be an object");
        for (method, operation) in operations {
            assert_eq!(
                operation["security"],
                serde_json::json!([{"bearerAuth": []}]),
                "{method} {path} must require a bearer session"
            );
        }
    }

    let schemas = document["components"]["schemas"]
        .as_object()
        .expect("schemas must be an object");
    for schema in [
        "Subject",
        "Topic",
        "LearningObjective",
        "Competency",
        "ObjectivePrerequisite",
        "MasteryCriterion",
        "ExternalMapping",
        "SubjectList",
        "SubjectDetail",
        "TopicDetail",
        "ObjectiveDetail",
        "CompetencyList",
        "ProblemDetails",
        "SessionGrant",
        "SessionIdentity",
        "Conversion",
        "DeliveryManifest",
        "LessonSession",
        "StepView",
        "NextStep",
        "Submission",
        "Progress",
        "ContentPackage",
        "PackageRecord",
        "ReleaseRecord",
    ] {
        assert!(schemas.contains_key(schema), "missing schema: {schema}");
    }

    let problem = &schemas["ProblemDetails"];
    let required: Vec<&str> = problem["required"]
        .as_array()
        .expect("ProblemDetails.required")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for field in ["type", "title", "status", "detail", "code"] {
        assert!(required.contains(&field), "Problem Details needs {field}");
    }

    let objective_detail = &schemas["ObjectiveDetail"];
    let required: Vec<&str> = objective_detail["required"]
        .as_array()
        .expect("ObjectiveDetail.required")
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for field in [
        "objective",
        "prerequisites",
        "mastery_criteria",
        "external_mappings",
    ] {
        assert!(required.contains(&field), "ObjectiveDetail needs {field}");
    }

    for learner_schema in ["QuestionView", "DeliveredPackage", "DeliveryManifest"] {
        let properties = schemas[learner_schema]["properties"]
            .as_object()
            .expect("learner schema must have properties");
        for forbidden in ["answer_key", "acceptable_answers"] {
            assert!(
                !properties.contains_key(forbidden),
                "{learner_schema} must not expose {forbidden}"
            );
        }
    }
}

#[test]
fn open_api_property_names_are_snake_case() {
    let document: Value = serde_json::from_str(OPENAPI).expect("OpenAPI document must be JSON");
    let schemas = document["components"]["schemas"]
        .as_object()
        .expect("schemas must be an object");

    for (name, schema) in schemas {
        let Some(properties) = schema["properties"].as_object() else {
            continue;
        };
        for property in properties.keys() {
            assert!(
                property
                    .chars()
                    .all(|character| character.is_ascii_lowercase()
                        || character.is_ascii_digit()
                        || character == '_'),
                "{name}.{property} must be snake_case"
            );
        }
    }
}
