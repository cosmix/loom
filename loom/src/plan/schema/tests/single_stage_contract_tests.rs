//! A plan with one standard stage and no integration-verify stage verifies when
//! that stage runs a whole test suite (exclusively) and names code review
//! dimensions. Two standard stages still need integration-verify, and a unit
//! check may never run a whole suite in a standard stage.

use super::{fixture_unit, make_stage};
use crate::models::stage::TruthCheck;
use crate::plan::schema::validation::v2_lints::{run, LintContext, LintFinding};
use crate::plan::schema::validation::validate_structural_preflight;
use crate::plan::schema::{
    AcceptanceCriterion, CodeReviewConfig, LoomConfig, LoomMetadata, StageDefinition, StageType,
    UnitSpec,
};

const SUITES: [&str; 3] = ["cargo test", "pytest", "go test ./..."];
const FILTERED: [&str; 3] = [
    "cargo test --lib x::",
    "pytest tests/test_x.py",
    "go test ./pkg/x",
];

const SOLE: &str = "is the only standard stage and no integration-verify stage follows it";
const NOT_ANCESTOR: &str = "not an ancestor of any integration-verify stage";
const SUITE_WARNING: &str = "runs the whole test suite";
const EXCLUSIVE_WARNING: &str = "mark it exclusive: true";
const UNIT_WARNING: &str = "Unit 'u1' check #1 runs the whole test suite";

fn simple(command: &str) -> AcceptanceCriterion {
    AcceptanceCriterion::Simple(command.to_string())
}

fn exclusive(command: &str) -> AcceptanceCriterion {
    AcceptanceCriterion::Extended(TruthCheck {
        command: command.to_string(),
        stdout_contains: Vec::new(),
        stdout_not_contains: Vec::new(),
        stderr_empty: None,
        exit_code: None,
        timeout_secs: None,
        description: None,
        exclusive: true,
    })
}

fn node(id: &str, stage_type: StageType, deps: &[&str]) -> StageDefinition {
    let mut stage = make_stage(id, id);
    stage.stage_type = Some(stage_type);
    stage.dependencies = deps.iter().map(|dep| dep.to_string()).collect();
    stage
}

fn review(dimensions: &[&str]) -> Option<CodeReviewConfig> {
    Some(CodeReviewConfig {
        dimensions: dimensions.iter().map(|name| name.to_string()).collect(),
        require_all: true,
    })
}

fn standard(id: &str, deps: &[&str], acceptance: AcceptanceCriterion) -> StageDefinition {
    let mut stage = node(id, StageType::Standard, deps);
    stage.units = vec![fixture_unit(id)];
    stage.code_review = review(&["correctness"]);
    stage.acceptance = vec![acceptance];
    stage
}

fn plan(stages: Vec<StageDefinition>) -> LoomMetadata {
    LoomMetadata {
        loom: LoomConfig {
            version: 2,
            stages,
            ..Default::default()
        },
    }
}

/// Bootstrap, the one standard stage `feature`, distill.
fn sole_plan(feature: StageDefinition) -> LoomMetadata {
    plan(vec![
        node("knowledge-bootstrap", StageType::Knowledge, &[]),
        feature,
        node(
            "knowledge-distill",
            StageType::KnowledgeDistill,
            &["feature"],
        ),
    ])
}

fn feature(acceptance: AcceptanceCriterion) -> StageDefinition {
    standard("feature", &["knowledge-bootstrap"], acceptance)
}

/// Standard stages `a` then `b`, each with the suite command and dimensions, and
/// an integration-verify stage after both when `verify` is set.
fn two_stage_plan(suite: &str, verify: bool) -> LoomMetadata {
    let mut stages = vec![
        node("knowledge-bootstrap", StageType::Knowledge, &[]),
        standard("a", &["knowledge-bootstrap"], exclusive(suite)),
        standard("b", &["a"], exclusive(suite)),
    ];
    let mut last = "b";
    if verify {
        let mut stage = node(
            "integration-verify",
            StageType::IntegrationVerify,
            &["a", "b"],
        );
        stage.acceptance = vec![simple(suite)];
        stages.push(stage);
        last = "integration-verify";
    }
    stages.push(node(
        "knowledge-distill",
        StageType::KnowledgeDistill,
        &[last],
    ));
    plan(stages)
}

fn findings(metadata: &LoomMetadata) -> Vec<LintFinding> {
    let ctx = LintContext {
        metadata,
        repo_root: None,
    };
    run(&ctx, &mut Vec::new())
}

fn warnings(metadata: &LoomMetadata) -> Vec<String> {
    validate_structural_preflight(&metadata.loom.stages, None)
}

fn containing<'a>(warnings: &'a [String], needle: &str) -> Vec<&'a String> {
    warnings.iter().filter(|w| w.contains(needle)).collect()
}

fn assert_exclusive_suite_is_clean(suite: &str) {
    let metadata = sole_plan(feature(exclusive(suite)));
    let found = findings(&metadata);
    assert!(found.is_empty(), "{suite}: {found:?}");
    let warned = warnings(&metadata);
    for needle in [SUITE_WARNING, EXCLUSIVE_WARNING] {
        let hits = containing(&warned, needle);
        assert!(hits.is_empty(), "{suite}: {hits:?}");
    }
}

fn assert_shared_suite_asks_for_exclusive(suite: &str) {
    let warned = warnings(&sole_plan(feature(simple(suite))));
    let hits = containing(&warned, EXCLUSIVE_WARNING);
    assert_eq!(hits.len(), 1, "{suite}: {warned:?}");
    assert!(hits[0].contains("feature"), "{suite}: {hits:?}");
    let full = containing(&warned, SUITE_WARNING);
    assert!(full.is_empty(), "{suite}: {full:?}");
}

#[test]
fn one_standard_stage_plan_verifies_clean() {
    for suite in SUITES {
        assert_exclusive_suite_is_clean(suite);
        assert_shared_suite_asks_for_exclusive(suite);
    }
}

/// The plan draws exactly one finding: an error on `feature` naming `needle`.
fn assert_one_sole_finding(command: &str, metadata: &LoomMetadata, needle: &str) {
    let found = findings(metadata);
    assert_eq!(found.len(), 1, "{command}: {found:?}");
    let finding = &found[0];
    assert_eq!(finding.stage_id.as_deref(), Some("feature"), "{command}");
    assert!(finding.error_in_v2, "{command}: {finding:?}");
    for part in [SOLE, needle] {
        assert!(finding.message.contains(part), "{command}: {finding:?}");
    }
}

fn assert_dimensions_required(suite: &str, code_review: Option<CodeReviewConfig>) {
    let mut stage = feature(exclusive(suite));
    stage.code_review = code_review;
    let metadata = sole_plan(stage);
    assert_one_sole_finding(suite, &metadata, "code_review.dimensions");
    let warned = warnings(&metadata);
    assert!(
        !containing(&warned, SUITE_WARNING).is_empty(),
        "{suite}: the whole-suite warning must remain: {warned:?}"
    );
}

#[test]
fn one_standard_stage_without_suite_or_dimensions_fails() {
    for command in FILTERED {
        let metadata = sole_plan(feature(simple(command)));
        assert_one_sole_finding(command, &metadata, "whole test suite");
    }
    for suite in SUITES {
        assert_dimensions_required(suite, None);
        assert_dimensions_required(suite, review(&[]));
    }
}

fn assert_each_stage_unverified(suite: &str) {
    let found = findings(&two_stage_plan(suite, false));
    let mut ids: Vec<_> = found.iter().map(|f| f.stage_id.as_deref()).collect();
    ids.sort();
    assert_eq!(ids, [Some("a"), Some("b")], "{suite}: {found:?}");
    for finding in &found {
        assert!(finding.error_in_v2, "{suite}: {finding:?}");
        assert!(
            finding.message.contains(NOT_ANCESTOR),
            "{suite}: {finding:?}"
        );
        assert!(!finding.message.contains(SOLE), "{suite}: {finding:?}");
    }
}

#[test]
fn two_standard_stages_without_integration_verify_fail() {
    for suite in SUITES {
        assert_each_stage_unverified(suite);
        let found = findings(&two_stage_plan(suite, true));
        assert!(found.is_empty(), "{suite}: {found:?}");
    }
}

fn u1(command: &str) -> UnitSpec {
    let mut unit = fixture_unit("u1");
    unit.id = "u1".to_string();
    unit.check = vec![simple(command)];
    unit
}

/// Preflight warnings once stage `id` of `metadata` carries unit `u1`.
fn warnings_with_unit(mut metadata: LoomMetadata, id: &str, check: &str) -> Vec<String> {
    let stage = metadata
        .loom
        .stages
        .iter_mut()
        .find(|stage| stage.id == id)
        .expect("fixture stage");
    stage.units = vec![u1(check)];
    warnings(&metadata)
}

fn assert_unit_warning(suite: &str, id: &str, warned: &[String]) {
    let prefix = format!("Stage '{id}'");
    assert!(
        warned
            .iter()
            .any(|w| w.contains(&prefix) && w.contains(UNIT_WARNING)),
        "{suite}: no unit-check warning for {id}: {warned:?}"
    );
}

fn assert_no_warning(command: &str, warned: &[String], needle: &str) {
    let hits = containing(warned, needle);
    assert!(hits.is_empty(), "{command}: {hits:?}");
}

#[test]
fn unit_check_suite_command_warns_in_every_standard_stage() {
    for (suite, filtered) in SUITES.into_iter().zip(FILTERED) {
        let pair = warnings_with_unit(two_stage_plan(suite, false), "a", suite);
        assert_unit_warning(suite, "a", &pair);
        let narrow = warnings_with_unit(two_stage_plan(suite, false), "a", filtered);
        assert_no_warning(filtered, &narrow, UNIT_WARNING);

        let sole = || sole_plan(feature(exclusive(suite)));
        let single = warnings_with_unit(sole(), "feature", suite);
        assert_unit_warning(suite, "feature", &single);
        let narrow = warnings_with_unit(sole(), "feature", filtered);
        assert_no_warning(filtered, &narrow, UNIT_WARNING);

        let verify = two_stage_plan(suite, true);
        let verified = warnings_with_unit(verify, "integration-verify", suite);
        assert_no_warning(suite, &verified, "Unit 'u1' check");
    }
}
