//! Tests for the plan shape.

use super::super::types::{StageDefinition, StageType};
use super::shape::*;
use crate::plan::schema::tests::make_stage;

fn stage(
    id: &str,
    deps: &[&str],
    files: &[&str],
    stage_type: Option<StageType>,
) -> StageDefinition {
    let mut s = make_stage(id, id);
    s.dependencies = deps.iter().map(|d| (*d).to_string()).collect();
    s.files = files.iter().map(|f| (*f).to_string()).collect();
    s.stage_type = stage_type;
    s
}

fn with_why(mut stage: StageDefinition, entries: &[(&str, &str)]) -> StageDefinition {
    for (dep, why) in entries {
        stage
            .dependency_why
            .insert((*dep).to_string(), (*why).to_string());
    }
    stage
}

fn typical_plan() -> Vec<StageDefinition> {
    vec![
        stage("knowledge-bootstrap", &[], &[], None),
        stage("skeleton", &["knowledge-bootstrap"], &[], None),
        stage("api", &["skeleton"], &[], None),
        stage("ui", &["skeleton"], &[], None),
        stage("docs", &["api"], &[], None),
        stage("integration-verify", &["docs", "ui"], &[], None),
        stage("knowledge-distill", &["integration-verify"], &[], None),
    ]
}

#[test]
fn a_plan_without_implementation_stages_has_depth_zero() {
    let stages = vec![
        stage("knowledge-bootstrap", &[], &[], None),
        stage("integration-verify", &["knowledge-bootstrap"], &[], None),
    ];
    let shape = plan_shape(&stages, 4, TierCounts::default());
    assert_eq!(shape.implementation_stages, 0);
    assert_eq!(shape.depth, 0);
    assert!(shape.level_widths.is_empty());
    assert_eq!(shape.run_parallel, 0);
    assert!(shape.edges.is_empty());
}

#[test]
fn depth_and_widths_count_standard_stages_only() {
    let shape = plan_shape(&typical_plan(), 4, TierCounts::default());
    assert_eq!(shape.implementation_stages, 4);
    assert_eq!(shape.depth, 3);
    assert_eq!(shape.level_widths, vec![1, 2, 1]);
    assert_eq!(shape.run_parallel, 2);
}

#[test]
fn a_chain_through_a_knowledge_stage_still_orders_two_standard_stages() {
    let mut stages = vec![
        stage("api", &[], &[], None),
        stage("checkpoint", &["api"], &[], Some(StageType::Knowledge)),
        stage("late", &["checkpoint"], &[], None),
    ];
    let shape = plan_shape(&stages, 4, TierCounts::default());
    assert_eq!(shape.depth, 2);
    assert_eq!(shape.level_widths, vec![1, 1]);

    stages.push(stage("other", &[], &[], None));
    let shape = plan_shape(&stages, 4, TierCounts::default());
    assert_eq!(shape.depth, 2);
    assert_eq!(shape.level_widths, vec![2, 1]);
}

#[test]
fn a_serial_chain_has_width_one() {
    let stages = vec![
        stage("s1", &[], &[], None),
        stage("s2", &["s1"], &[], None),
        stage("s3", &["s2"], &[], None),
        stage("s4", &["s3"], &[], None),
    ];
    let shape = plan_shape(&stages, 4, TierCounts::default());
    assert_eq!(shape.implementation_stages, 4);
    assert_eq!(shape.depth, 4);
    assert_eq!(shape.level_widths, vec![1, 1, 1, 1]);
    assert_eq!(shape.run_parallel, 1);
}

#[test]
fn edges_list_only_standard_to_standard_dependencies() {
    let shape = plan_shape(&typical_plan(), 4, TierCounts::default());
    let pairs: Vec<(&str, &str)> = shape
        .edges
        .iter()
        .map(|e| (e.stage.as_str(), e.depends_on.as_str()))
        .collect();
    assert_eq!(
        pairs,
        vec![("api", "skeleton"), ("ui", "skeleton"), ("docs", "api")]
    );
}

#[test]
fn shared_files_follow_the_overlap_checks_prefix_rule() {
    let stages = vec![
        stage(
            "a",
            &[],
            &["src/api/mod.rs", "src/a.rs", "src/x/y.rs"],
            None,
        ),
        stage(
            "b",
            &["a"],
            &["src/api/**", "src/a.rs", "src/ui/**", "**/*.rs"],
            None,
        ),
    ];
    let shape = plan_shape(&stages, 4, TierCounts::default());
    assert_eq!(
        shape.edges[0].shared,
        vec![
            "src/api/** ~ src/api/mod.rs",
            "src/a.rs",
            "**/*.rs ~ src/api/mod.rs",
            "**/*.rs ~ src/a.rs",
            "**/*.rs ~ src/x/y.rs",
        ]
    );
}

#[test]
fn shared_entries_are_not_repeated() {
    let stages = vec![
        stage("a", &[], &["src/a.rs", "src/a.rs"], None),
        stage("b", &["a"], &["src/a.rs", "src/a.rs"], None),
    ];
    let shape = plan_shape(&stages, 4, TierCounts::default());
    assert_eq!(shape.edges[0].shared, vec!["src/a.rs"]);
}

#[test]
fn a_stage_type_decides_not_the_name() {
    let stages = vec![
        stage("docs", &[], &[], Some(StageType::Knowledge)),
        stage("knowledge-bootstrap", &[], &[], None),
        stage(
            "integration-verify-helper",
            &[],
            &[],
            Some(StageType::Standard),
        ),
    ];
    let shape = plan_shape(&stages, 4, TierCounts::default());
    assert_eq!(shape.implementation_stages, 1);
    assert_eq!(shape.depth, 1);
    assert_eq!(shape.level_widths, vec![1]);
}

#[test]
fn an_edge_carries_its_reason() {
    let reason = "the docs build reads the registry the api fills";
    let stages = vec![
        stage("skeleton", &[], &[], None),
        stage("api", &["skeleton"], &[], None),
        with_why(
            stage("docs", &["api"], &[], None),
            &[("api", "  the docs build reads the registry the api fills  ")],
        ),
    ];
    let shape = plan_shape(&stages, 4, TierCounts::default());
    assert_eq!(shape.edges[0].stage, "api");
    assert_eq!(shape.edges[0].why, None);
    assert_eq!(shape.edges[1].stage, "docs");
    assert_eq!(shape.edges[1].why.as_deref(), Some(reason));
}

#[test]
fn a_blank_or_absent_reason_is_none_in_the_shape() {
    let stages = vec![
        stage("a", &[], &[], None),
        with_why(stage("b", &["a"], &[], None), &[("a", "  ")]),
        with_why(
            stage("c", &["b"], &[], None),
            &[("non-dep", "ignored reason")],
        ),
    ];
    let shape = plan_shape(&stages, 4, TierCounts::default());
    assert_eq!(shape.edges[0].stage, "b");
    assert_eq!(shape.edges[0].why, None);
    assert_eq!(shape.edges[1].stage, "c");
    assert_eq!(shape.edges[1].why, None);
}

#[test]
fn default_parallel_and_workers_pass_through_unchanged() {
    let workers = TierCounts { floor: 3, above: 2 };
    let shape = plan_shape(&typical_plan(), 7, workers);
    assert_eq!(shape.default_parallel, 7);
    assert_eq!(shape.workers, workers);
}

#[test]
fn a_repeated_dependency_lists_one_edge() {
    let plan = vec![
        stage("a", &[], &[], None),
        stage("b", &["a", "a"], &[], None),
    ];
    let shape = plan_shape(&plan, 4, TierCounts::default());
    assert_eq!(shape.edges.len(), 1);
}
