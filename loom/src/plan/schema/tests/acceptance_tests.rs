//! Acceptance criterion validation tests

use super::make_stage;
use crate::plan::schema::types::{AcceptanceCriterion, LoomConfig, LoomMetadata, TruthCheck};
use crate::plan::schema::validation::acceptance_command::validate_acceptance_criterion;
use crate::plan::schema::validation::validate;

#[path = "base_tree_tests.rs"]
mod base_tree_tests;
#[path = "criterion_hazard_tests.rs"]
mod criterion_hazard_tests;

#[test]
fn test_validate_acceptance_criterion_valid() {
    assert!(
        validate_acceptance_criterion(&AcceptanceCriterion::Simple("cargo test".to_string()))
            .is_ok()
    );
    assert!(validate_acceptance_criterion(&AcceptanceCriterion::Simple(
        "cargo build --release".to_string()
    ))
    .is_ok());
    assert!(validate_acceptance_criterion(&AcceptanceCriterion::Simple(
        "npm run test && npm run lint".to_string()
    ))
    .is_ok());
    assert!(validate_acceptance_criterion(&AcceptanceCriterion::Simple(
        "cd loom && cargo test --lib".to_string()
    ))
    .is_ok());
}

#[test]
fn test_validate_acceptance_criterion_empty() {
    assert!(validate_acceptance_criterion(&AcceptanceCriterion::Simple("".to_string())).is_err());
    assert!(
        validate_acceptance_criterion(&AcceptanceCriterion::Simple("   ".to_string())).is_err()
    );
    assert!(
        validate_acceptance_criterion(&AcceptanceCriterion::Simple("\t\n".to_string())).is_err()
    );
}

#[test]
fn test_validate_acceptance_criterion_too_long() {
    let long_criterion = "a".repeat(4097);
    let result = validate_acceptance_criterion(&AcceptanceCriterion::Simple(long_criterion));
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("too long"));
}

#[test]
fn test_validate_acceptance_criterion_control_chars() {
    // Null byte
    let result =
        validate_acceptance_criterion(&AcceptanceCriterion::Simple("cargo\x00test".to_string()));
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("control character"));

    // Bell character
    let result =
        validate_acceptance_criterion(&AcceptanceCriterion::Simple("cargo\x07test".to_string()));
    assert!(result.is_err());
}

#[test]
fn test_validate_acceptance_criterion_allowed_whitespace() {
    // Tab, newline, carriage return should be allowed
    assert!(validate_acceptance_criterion(&AcceptanceCriterion::Simple(
        "cargo test\t--lib".to_string()
    ))
    .is_ok());
    assert!(validate_acceptance_criterion(&AcceptanceCriterion::Simple(
        "cargo test\n".to_string()
    ))
    .is_ok());
}

#[test]
fn test_validate_metadata_with_empty_acceptance() {
    let mut stage = make_stage("stage-1", "Stage One");
    stage.acceptance = vec![AcceptanceCriterion::Simple("".to_string())];

    let metadata = LoomMetadata {
        loom: LoomConfig {
            version: 1,
            stages: vec![stage],
            ..Default::default()
        },
    };

    let result = validate(&metadata);
    assert!(result.is_err());
    let errors = result.unwrap_err();
    assert!(errors
        .iter()
        .any(|e| e.message.contains("acceptance criterion")));
    assert!(errors.iter().any(|e| e.message.contains("empty")));
}

#[test]
fn test_validate_metadata_with_valid_acceptance() {
    let mut stage = make_stage("stage-1", "Stage One");
    stage.acceptance = vec![
        AcceptanceCriterion::Simple("cargo test".to_string()),
        AcceptanceCriterion::Simple("cargo clippy -- -D warnings".to_string()),
    ];

    let metadata = LoomMetadata {
        loom: LoomConfig {
            version: 1,
            stages: vec![stage],
            ..Default::default()
        },
    };

    let result = validate(&metadata);
    assert!(result.is_ok());
}

#[test]
fn test_validate_metadata_multiple_invalid_acceptance() {
    let mut stage = make_stage("stage-1", "Stage One");
    stage.acceptance = vec![
        AcceptanceCriterion::Simple("".to_string()),
        AcceptanceCriterion::Simple("   ".to_string()),
        AcceptanceCriterion::Simple("cargo test".to_string()),
    ];

    let metadata = LoomMetadata {
        loom: LoomConfig {
            version: 1,
            stages: vec![stage],
            ..Default::default()
        },
    };

    let result = validate(&metadata);
    assert!(result.is_err());
    let errors = result.unwrap_err();
    // Should have 2 errors for the 2 invalid criteria
    let acceptance_errors: Vec<_> = errors
        .iter()
        .filter(|e| e.message.contains("acceptance criterion"))
        .collect();
    assert_eq!(acceptance_errors.len(), 2);
}

#[test]
fn timeout_secs_outside_one_second_to_an_hour_is_rejected() {
    let check = |timeout_secs| TruthCheck {
        command: "cargo test".to_string(),
        stdout_contains: vec![],
        stdout_not_contains: vec![],
        stderr_empty: None,
        exit_code: None,
        timeout_secs,
        description: None,
        exclusive: false,
    };
    let validated = |timeout_secs| {
        let mut stage = make_stage("stage-1", "Stage One");
        stage.acceptance = vec![AcceptanceCriterion::Extended(check(timeout_secs))];
        stage.before_stage = vec![check(timeout_secs)];
        stage.after_stage = vec![check(timeout_secs)];
        let metadata = LoomMetadata {
            loom: LoomConfig {
                version: 1,
                stages: vec![stage],
                ..Default::default()
            },
        };
        validate(&metadata).err().unwrap_or_default()
    };
    for rejected in [0, 3601] {
        let messages: Vec<_> = validated(Some(rejected))
            .into_iter()
            .map(|error| error.message)
            .filter(|message| message.contains(&format!("timeout_secs {rejected}")))
            .collect();
        assert_eq!(messages.len(), 3, "{rejected}: {messages:?}");
        assert!(messages[0].starts_with("Invalid acceptance criterion #1"));
    }
    for accepted in [None, Some(1), Some(3600)] {
        let errors = validated(accepted);
        assert!(
            !errors
                .iter()
                .any(|error| error.message.contains("timeout_secs")),
            "{accepted:?}: {errors:?}"
        );
    }
}

#[test]
fn test_acceptance_criterion_yaml_simple_string() {
    let yaml = r#""echo hello""#;
    let result: Result<AcceptanceCriterion, _> = crate::yaml::from_str(yaml);
    assert!(
        result.is_ok(),
        "Simple string should deserialize: {:?}",
        result.err()
    );
    assert_eq!(
        result.unwrap(),
        AcceptanceCriterion::Simple("echo hello".to_string())
    );
}

#[test]
fn test_acceptance_criterion_yaml_extended_object() {
    let yaml = r#"
command: "echo test output"
stdout_contains: ["test output"]
exit_code: 0
"#;
    let result: Result<AcceptanceCriterion, _> = crate::yaml::from_str(yaml);
    assert!(
        result.is_ok(),
        "Extended object should deserialize: {:?}",
        result.err()
    );
    let criterion = result.unwrap();
    assert!(criterion.is_extended());
    assert_eq!(criterion.command(), "echo test output");
}

#[test]
fn test_acceptance_criterion_yaml_mixed_list() {
    let yaml = r#"
- "echo hello"
- command: "echo test output"
  stdout_contains: ["test output"]
  exit_code: 0
"#;
    let result: Result<Vec<AcceptanceCriterion>, _> = crate::yaml::from_str(yaml);
    assert!(
        result.is_ok(),
        "Mixed list should deserialize: {:?}",
        result.err()
    );
    let criteria = result.unwrap();
    assert_eq!(criteria.len(), 2);
    assert_eq!(
        criteria[0],
        AcceptanceCriterion::Simple("echo hello".to_string())
    );
    assert!(criteria[1].is_extended());
}

#[test]
fn test_acceptance_criterion_yaml_full_plan() {
    let yaml = r#"
loom:
  version: 1
  stages:
    - id: test-stage
      name: "Test Stage"
      working_dir: "."
      stage_type: standard
      acceptance:
        - "echo hello"
        - command: "echo test output"
          stdout_contains: ["test output"]
          exit_code: 0
      artifacts:
        - "README.md"
"#;
    let result: Result<crate::plan::schema::types::LoomMetadata, _> = crate::yaml::from_str(yaml);
    assert!(
        result.is_ok(),
        "Full plan with mixed acceptance should parse: {:?}",
        result.err()
    );
    let metadata = result.unwrap();
    let stage = &metadata.loom.stages[0];
    assert_eq!(stage.acceptance.len(), 2);
    assert_eq!(
        stage.acceptance[0],
        AcceptanceCriterion::Simple("echo hello".to_string())
    );
    assert!(stage.acceptance[1].is_extended());
}

#[test]
fn test_retired_truth_fields_are_rejected() {
    // Retired verification fields must fail loudly instead of disappearing,
    // and the error must say where the check moved. `parse_and_validate` is
    // the layer under test here (not raw `crate::yaml::from_str`), since the
    // migration guidance is attached there.
    for field in ["truths", "truth_checks"] {
        let yaml = format!(
            r#"
loom:
  version: 1
  stages:
    - id: old-stage
      name: "Old Format"
      working_dir: "."
      stage_type: standard
      acceptance:
        - "echo ok"
      {field}:
        - "echo hello"
      artifacts:
        - "README.md"
"#
        );
        let error = crate::plan::parser::parse_and_validate(&yaml)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains(&format!("unknown field `{field}`")),
            "{error}"
        );
        assert!(
            error.contains("acceptance"),
            "guidance must point at the replacement field: {error}"
        );
    }
}
