//! CLI contract tests that do not require PostgreSQL.
//!
//! They execute the compiled `quira-content` binary against synthetic fixtures.
//! Database-backed commands are covered by the gated PostgreSQL test and by the
//! PGlite invariant script.

use std::process::Command;

use serde_json::Value;

const VALID: &str = "tests/fixtures/content/valid_lesson.quira.json";
const INVALID: &str = "tests/fixtures/content/invalid_answer_key.quira.json";
const CATALOG: &str = "tests/fixtures/content/catalog.quira.json";

fn run(arguments: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_quira-content"))
        .args(arguments)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("content binary must execute")
}

fn json(output: &std::process::Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "stdout is not JSON: {error}\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
    })
}

#[test]
fn validate_accepts_a_valid_package_and_prints_its_hash() {
    let output = run(&["validate", VALID, "--catalog", CATALOG, "--seal", "--json"]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = json(&output);
    assert_eq!(report["valid"], true);
    assert_eq!(report["package_version"], "1.0.0");
    let hash = report["content_hash"].as_str().expect("content hash");
    assert_eq!(hash.len(), 64);
    assert!(hash.chars().all(|character| character.is_ascii_hexdigit()));
}

#[test]
fn validate_fails_with_a_non_zero_exit_for_an_invalid_package() {
    let output = run(&[
        "validate",
        INVALID,
        "--catalog",
        CATALOG,
        "--seal",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    let report = json(&output);
    assert_eq!(report["valid"], false);
    assert!(
        report["issues"]
            .as_array()
            .expect("issues")
            .iter()
            .any(|issue| issue["code"] == "answer_key_not_acceptable")
    );
}

#[test]
fn inspect_summarises_a_package_without_a_database() {
    let output = run(&["inspect", VALID]);
    assert!(output.status.success());
    let summary = json(&output);
    assert_eq!(summary["package_kind"], "lesson");
    assert_eq!(summary["sealed"], false);
    assert_eq!(summary["questions"], 1);
    assert_eq!(summary["assets"], 1);
}

#[test]
fn diff_reports_the_changed_fields() {
    let output = run(&["diff", VALID, INVALID]);
    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let diff = json(&output);
    let changes = diff["changes"].as_array().expect("changes");
    assert!(diff["changed"].as_u64().expect("changed") > 0);
    assert!(
        changes
            .iter()
            .any(|change| change["path"] == "package_version")
    );
    assert!(changes.iter().any(|change| {
        change["path"]
            .as_str()
            .is_some_and(|path| path.contains("answer_key"))
    }));
}

#[test]
fn help_lists_every_release_operation() {
    let output = run(&["help"]);
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    for command in [
        "validate",
        "inspect",
        "diff",
        "approve",
        "release",
        "rollback",
        "deprecate",
        "delivery",
    ] {
        assert!(text.contains(command), "help is missing {command}");
    }
}
