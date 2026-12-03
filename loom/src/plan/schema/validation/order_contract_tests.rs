//! Contract: splitting `validate` keeps every error message and its order, and
//! `stage_rules::push_stage_errors` checks nothing else on a stage whose id is
//! empty. The expected lists were recorded from the tree before the split.

use std::collections::HashSet;

use super::stage_rules::push_stage_errors;
use crate::plan::schema::{
    validate, AcceptanceCriterion, Implementer, Implementers, LoomConfig, LoomMetadata,
    StageDefinition, StageType, ValidationError,
};

type PushStageErrors = fn(&StageDefinition, &HashSet<&String>, &mut Vec<ValidationError>) -> bool;

const FOUR_DEFECTS: &[&str] = &[
    "Stage 'defective': Stage name cannot be empty",
    "Stage 'defective': implementers lists 'claude' more than once. Each lane may appear at most once; order is informational only.",
    "Stage 'defective': working_dir cannot contain path traversal (..)",
    "Stage 'defective': Unknown dependency: 'missing'",
];

const CYCLE_ONLY: &[&str] = &["Circular dependency detected: a -> b -> a"];

const RULE_GROUPS: &[&str] = &[
    "Unsupported version: 3. Supported versions: 1, 2.",
    "Stage 'a': Standard stages must define acceptance criteria or at least one artifact, wiring check, or wiring_test. These define observable outcomes that verify the stage actually works.",
    "Stage 'a': bug_fix stages must define a regression_test with file path and patterns",
    "Stage 'b': Stage name cannot be empty",
    "Stage 'a': declares an empty skill name",
];

fn stage(id: &str, name: &str) -> StageDefinition {
    StageDefinition {
        id: id.to_string(),
        name: name.to_string(),
        working_dir: ".".to_string(),
        acceptance: vec![AcceptanceCriterion::Simple("cargo test".to_string())],
        ..Default::default()
    }
}

fn plan(version: u32, stages: Vec<StageDefinition>) -> LoomMetadata {
    LoomMetadata {
        loom: LoomConfig {
            version,
            stages,
            ..Default::default()
        },
    }
}

fn messages(metadata: &LoomMetadata) -> Vec<String> {
    match validate(metadata) {
        Ok(()) => Vec::new(),
        Err(errors) => errors.iter().map(ToString::to_string).collect(),
    }
}

fn four_defect_plan() -> LoomMetadata {
    let mut defective = stage("defective", "");
    defective.implementers = Implementers::new(vec![Implementer::Claude, Implementer::Claude]);
    defective.dependencies = vec!["missing".to_string()];
    defective.working_dir = "../outside".to_string();
    plan(1, vec![defective])
}

fn cycle_only_plan() -> LoomMetadata {
    let mut a = stage("a", "Stage a");
    a.dependencies = vec!["b".to_string()];
    let mut b = stage("b", "Stage b");
    b.dependencies = vec!["a".to_string()];
    plan(1, vec![a, b])
}

fn rule_group_plan() -> LoomMetadata {
    let mut a = stage("a", "Stage a");
    a.stage_type = Some(StageType::Standard);
    a.acceptance = Vec::new();
    a.bug_fix = Some(true);
    a.skills = vec![String::new()];
    let b = stage("b", "");
    plan(3, vec![a, b])
}

fn assert_empty_id_stops_the_stage_rules(push: PushStageErrors) {
    let mut empty_id = stage("", "");
    empty_id.working_dir = "../outside".to_string();
    empty_id.dependencies = vec!["missing".to_string()];
    let known = String::from("known");
    let ids: HashSet<&String> = HashSet::from([&known]);
    let mut errors = Vec::new();
    assert!(
        !push(&empty_id, &ids, &mut errors),
        "an empty id must stop the stage rules"
    );
    let pushed: Vec<String> = errors.iter().map(ToString::to_string).collect();
    assert_eq!(pushed, vec!["Stage ID cannot be empty".to_string()]);

    let mut errors = Vec::new();
    assert!(push(&stage("known", "Known"), &ids, &mut errors));
    assert!(errors.is_empty(), "a sound stage raised {errors:?}");
}

#[test]
fn validation_errors_keep_their_order() {
    assert_eq!(messages(&four_defect_plan()), FOUR_DEFECTS);
    assert_eq!(messages(&cycle_only_plan()), CYCLE_ONLY);
    assert_eq!(messages(&rule_group_plan()), RULE_GROUPS);
    assert_empty_id_stops_the_stage_rules(push_stage_errors);
}
