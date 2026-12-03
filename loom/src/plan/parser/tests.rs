//! Plan parsing and schema validation tests.

use super::*;
use crate::plan::schema::AcceptanceCriterion;
use std::path::PathBuf;

#[test]
fn test_parse_plan_content() {
    let content = r#"
# PLAN: Test Plan

Description here.

---

<!-- loom METADATA - Do not edit manually -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-1
      name: "Stage One"
      dependencies: []
      working_dir: "."
      acceptance:
        - "test -f README.md"
    - id: stage-2
      name: "Stage Two"
      dependencies: [stage-1]
      working_dir: "."
      acceptance:
        - "cargo build"
```

<!-- END loom METADATA -->
"#;

    let path = PathBuf::from("test-plan.md");
    let parsed = parse_plan_content(content, &path).unwrap();

    assert_eq!(parsed.name, "Test Plan");
    assert_eq!(parsed.stages.len(), 2);
    assert_eq!(parsed.stages[0].id, "stage-1");
    assert_eq!(parsed.stages[1].dependencies, vec!["stage-1"]);
    let stage = stage_definition_in(content, "stage-2").unwrap().unwrap();
    assert_eq!(stage.id, "stage-2");
    assert_eq!(stage.name, "Stage Two");
    assert!(stage_definition_in(content, "unknown").unwrap().is_none());
}

fn all_fields_plan() -> &'static str {
    r#"
# Integration Test Plan

Complete test with all optional fields.

---

<!-- loom METADATA - Do not edit manually -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-1
      name: "First Stage"
      description: "Initial setup"
      dependencies: []
      acceptance:
        - "cargo test"
      files:
        - "src/*.rs"
      working_dir: "."
    - id: stage-2
      name: "Second Stage"
      description: "Build on first stage"
      dependencies: ["stage-1"]
      parallel_group: "build"
      acceptance:
        - "cargo build"
        - "cargo clippy"
      files:
        - "Cargo.toml"
      working_dir: "."
      artifacts:
        - "target/debug/myapp"
      wiring:
        - source: "Cargo.toml"
          pattern: "name.*=.*myapp"
          description: "Binary target defined in Cargo.toml"
```

<!-- END loom METADATA -->
"#
}

#[test]
fn test_parse_plan_with_all_fields() {
    let content = all_fields_plan();

    let path = PathBuf::from("integration-test.md");
    let parsed = parse_plan_content(content, &path).unwrap();

    assert_eq!(parsed.name, "Integration Test Plan");
    assert_eq!(parsed.id, "integration-test");
    assert_eq!(parsed.stages.len(), 2);

    // Verify first stage
    assert_eq!(parsed.stages[0].id, "stage-1");
    assert_eq!(parsed.stages[0].name, "First Stage");
    assert_eq!(
        parsed.stages[0].description,
        Some("Initial setup".to_string())
    );
    assert_eq!(parsed.stages[0].dependencies.len(), 0);
    assert_eq!(
        parsed.stages[0].acceptance,
        vec![AcceptanceCriterion::Simple("cargo test".to_string())]
    );
    assert_eq!(parsed.stages[0].files, vec!["src/*.rs"]);
    assert_eq!(parsed.stages[0].parallel_group, None);

    // Verify second stage
    assert_eq!(parsed.stages[1].id, "stage-2");
    assert_eq!(parsed.stages[1].name, "Second Stage");
    assert_eq!(parsed.stages[1].dependencies, vec!["stage-1"]);
    assert_eq!(parsed.stages[1].parallel_group, Some("build".to_string()));
    assert_eq!(parsed.stages[1].acceptance.len(), 2);
}

#[test]
fn test_parse_invalid_yaml() {
    let content = r#"
# Plan

<!-- loom METADATA - Do not edit manually -->

```yaml
this is: not: valid: yaml:::
```

<!-- END loom METADATA -->
"#;
    let path = PathBuf::from("test.md");
    assert!(parse_plan_content(content, &path).is_err());
    assert!(stage_definition_in(content, "stage-1").is_err());
    assert!(stage_definition_in("no metadata", "stage-1").is_err());
}

#[test]
fn test_parse_validation_fails_invalid_dependency() {
    let content = r#"
# Plan

<!-- loom METADATA - Do not edit manually -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-1
      name: "Stage One"
      dependencies: ["nonexistent-stage"]
      working_dir: "."
```

<!-- END loom METADATA -->
"#;
    let path = PathBuf::from("test.md");
    let result = parse_plan_content(content, &path);
    assert!(stage_definition_in(content, "stage-1").is_err());
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("Unknown dependency"));
}

#[test]
fn test_parse_validation_fails_self_dependency() {
    let content = r#"
# Plan

<!-- loom METADATA - Do not edit manually -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-1
      name: "Stage One"
      dependencies: ["stage-1"]
      working_dir: "."
```

<!-- END loom METADATA -->
"#;
    let path = PathBuf::from("test.md");
    let result = parse_plan_content(content, &path);
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("cannot depend on itself"));
}

#[test]
fn test_parse_validation_fails_empty_stage_name() {
    let content = r#"
# Plan

<!-- loom METADATA - Do not edit manually -->

```yaml
loom:
  version: 1
  stages:
    - id: stage-1
      name: ""
      working_dir: "."
```

<!-- END loom METADATA -->
"#;
    let path = PathBuf::from("test.md");
    let result = parse_plan_content(content, &path);
    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("cannot be empty"));
}

#[test]
fn test_parse_validation_fails_unsupported_version() {
    let content = r#"
# Plan

<!-- loom METADATA - Do not edit manually -->

```yaml
loom:
  version: 3
  stages:
    - id: stage-1
      name: "Stage One"
      working_dir: "."
```

<!-- END loom METADATA -->
"#;
    let path = PathBuf::from("test.md");
    let result = parse_plan_content(content, &path);
    assert!(result.is_err());
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("Unsupported version"));
}
