//! The metadata parse failure `loom plan verify` shows.

use std::path::Path;

use super::report::verify_text;

fn plan_with_stage_field(field: &str) -> String {
    format!(
        "# Retired\n\n<!-- loom METADATA -->\n\n```yaml\nloom:\n  version: 1\n  stages:\n    \
         - id: a\n      name: \"A\"\n      working_dir: \".\"\n      {field}: [x]\n```\n\n\
         <!-- END loom METADATA -->\n"
    )
}

/// A retired stage field shows the migration guidance the plan panel and
/// `parse_and_validate` show, not serde's bare `unknown field` error.
#[test]
fn a_retired_field_shows_the_migration_guidance() {
    let report = verify_text(
        None,
        Path::new("PLAN-retired.md"),
        &plan_with_stage_field("truths"),
    );

    assert!(report.stopped);
    let message = &report.errors[0].message;
    assert!(message.starts_with("YAML parse error: "), "{message}");
    assert!(message.contains("unknown field `truths`"), "{message}");
    assert!(
        message.contains("Move each entry into `acceptance`"),
        "{message}"
    );
}

/// The context line `parse_metadata` adds stays out of the text.
#[test]
fn a_parse_error_carries_no_context_line() {
    let report = verify_text(
        None,
        Path::new("PLAN-bad.md"),
        &plan_with_stage_field("bogus"),
    );

    let message = &report.errors[0].message;
    assert!(
        !message.contains("Failed to parse YAML metadata"),
        "{message}"
    );
    assert!(report.yaml_location.is_some(), "{report:?}");
}

fn small_valid_plan() -> String {
    "# Small\n\n<!-- loom METADATA -->\n\n```yaml\nloom:\n  version: 1\n  stages:\n    \
     - id: knowledge-bootstrap\n      name: \"Bootstrap\"\n      stage_type: knowledge\n      \
       working_dir: \".\"\n    \
     - id: a\n      name: \"A\"\n      stage_type: standard\n      working_dir: \".\"\n      \
       dependencies: [knowledge-bootstrap]\n      acceptance: [\"true\"]\n    \
     - id: b\n      name: \"B\"\n      stage_type: standard\n      working_dir: \".\"\n      \
       dependencies: [a]\n      dependency_why: { a: \"b calls the registry a builds\" }\n      \
       acceptance: [\"true\"]\n```\n\n<!-- END loom METADATA -->\n"
        .to_string()
}

#[test]
fn verify_text_fills_the_shape_of_a_valid_plan() {
    let report = verify_text(None, Path::new("PLAN-small.md"), &small_valid_plan());
    let shape = report.shape.expect("valid plan carries its shape");
    assert_eq!(shape.implementation_stages, 2);
    assert_eq!(shape.depth, 2);
    assert_eq!(shape.level_widths, vec![1, 1]);
    assert_eq!(shape.default_parallel, 6);
    assert_eq!(shape.edges.len(), 1);
    assert_eq!(shape.edges[0].stage, "b");
    assert_eq!(shape.edges[0].depends_on, "a");
    assert_eq!(
        shape.edges[0].why.as_deref(),
        Some("b calls the registry a builds")
    );
}

#[test]
fn a_plan_with_validation_errors_has_no_shape() {
    let cycle = "# Cycle\n\n<!-- loom METADATA -->\n\n```yaml\nloom:\n  version: 1\n  stages:\n    \
                 - id: a\n      name: \"A\"\n      stage_type: standard\n      working_dir: \".\"\n      \
                   dependencies: [b]\n      acceptance: [\"true\"]\n    \
                 - id: b\n      name: \"B\"\n      stage_type: standard\n      working_dir: \".\"\n      \
                   dependencies: [a]\n      acceptance: [\"true\"]\n```\n\n<!-- END loom METADATA -->\n";
    let report = verify_text(None, Path::new("PLAN-cycle.md"), cycle);
    assert!(report.shape.is_none());
}

#[test]
fn the_json_report_has_no_shape_key() {
    let report = verify_text(None, Path::new("PLAN-small.md"), &small_valid_plan());
    let json = serde_json::to_string(&report).unwrap();
    assert!(!json.contains("\"shape\""), "{json}");
}

#[test]
fn verify_uses_project_stage_slots_for_the_parallel_default() {
    let repo = tempfile::tempdir().unwrap();
    let work = repo.path().join(".loom/work");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("config.toml"), "[ceilings]\nmax_parallel = 3\n").unwrap();
    let report = verify_text(
        Some(repo.path()),
        Path::new("PLAN-small.md"),
        &small_valid_plan(),
    );
    assert_eq!(report.shape.unwrap().default_parallel, 3);
}
