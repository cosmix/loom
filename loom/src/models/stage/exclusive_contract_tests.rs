//! Frozen contract `exclusive-is-optional-and-absent-when-false`.
//!
//! `TruthCheck` gains `exclusive: bool`. On input it is optional and defaults
//! to `false`; on output it is skipped while `false`, so every existing
//! acceptance criterion keeps the serialised form that attestations hash over.
//! The flag is accepted on acceptance criteria and on `before_stage` and
//! `after_stage` checks, survives the stage file round trip, and is read by
//! the plan schema's stage definition.
//!
//! Checks are parsed from YAML, never built by struct literal, so later fields
//! do not break this file. The stage is built with `..Stage::default()`.

use tempfile::TempDir;

use crate::fs::stage_files::find_stage_file;
use crate::fs::stage_store::{create_stage, load_stage};
use crate::models::stage::{AcceptanceCriterion, Stage, TruthCheck};
use crate::plan::schema::StageDefinition;
use crate::yaml;

const STAGE_ID: &str = "exclusive-contract";

#[test]
fn exclusive_is_optional_and_absent_when_false() {
    assert_unknown_key_is_refused();
    assert_absent_when_false();
    assert_present_when_true();
    assert_stage_file_round_trip();
    assert_plan_stage_definition_reads_the_flag();
}

/// Parses one acceptance criterion through the deserialiser a plan uses.
fn parse_criterion(text: &str) -> AcceptanceCriterion {
    yaml::from_str(text).unwrap_or_else(|err| panic!("criterion {text:?} must parse: {err:?}"))
}

/// Parses one `before_stage`/`after_stage` check.
fn parse_check(text: &str) -> TruthCheck {
    yaml::from_str(text).unwrap_or_else(|err| panic!("check {text:?} must parse: {err:?}"))
}

/// The `TruthCheck` inside an object criterion. A simple string has no flag.
fn extended(criterion: &AcceptanceCriterion) -> &TruthCheck {
    match criterion {
        AcceptanceCriterion::Extended(check) => check,
        AcceptanceCriterion::Simple(command) => {
            panic!("`{command}` is a simple criterion, not an object with a flag")
        }
    }
}

fn criterion_flags(criteria: &[AcceptanceCriterion]) -> Vec<bool> {
    criteria.iter().map(|c| extended(c).exclusive).collect()
}

fn check_flags(checks: &[TruthCheck]) -> Vec<bool> {
    checks.iter().map(|check| check.exclusive).collect()
}

/// An unknown key next to `command` is refused, so a typo of the flag cannot
/// pass silently. Holds because `TruthCheck` denies unknown fields.
fn assert_unknown_key_is_refused() {
    let typo = "command: x\nexclusivo: true\n";
    let result: Result<AcceptanceCriterion, _> = yaml::from_str(typo);
    assert!(
        result.is_err(),
        "a criterion with an unknown key must be refused, got {result:?}"
    );
}

/// Without the key the flag reads `false` and is not serialised, in YAML or JSON.
fn assert_absent_when_false() {
    let criterion = parse_criterion("command: x\n");
    let check = extended(&criterion);
    assert!(
        !check.exclusive,
        "a criterion without `exclusive` must read it as false: {check:?}"
    );
    let yaml_text = yaml::to_string(&criterion).expect("criterion serialises to YAML");
    let json_text = serde_json::to_string(&criterion).expect("criterion serialises to JSON");
    assert!(
        !yaml_text.contains("exclusive"),
        "a false flag must not serialise to YAML: {yaml_text}"
    );
    assert!(
        !json_text.contains("exclusive"),
        "a false flag must not serialise to JSON: {json_text}"
    );
}

/// With `exclusive: true` the flag parses, serialises and reparses equal.
fn assert_present_when_true() {
    let criterion = parse_criterion("command: x\nexclusive: true\n");
    assert!(
        extended(&criterion).exclusive,
        "`exclusive: true` must parse as true: {criterion:?}"
    );
    let yaml_text = yaml::to_string(&criterion).expect("criterion serialises to YAML");
    assert!(
        yaml_text.contains("exclusive: true"),
        "a true flag must serialise as `exclusive: true`: {yaml_text}"
    );
    let reparsed = parse_criterion(&yaml_text);
    assert_eq!(
        reparsed, criterion,
        "the flag must survive a YAML round trip: {yaml_text}"
    );
}

/// A stage holding both criteria in acceptance, and one flagged and one plain
/// check in each of `before_stage` and `after_stage`.
fn stage_with_flags() -> Stage {
    Stage {
        id: STAGE_ID.to_string(),
        name: "Exclusive contract".to_string(),
        acceptance: vec![
            parse_criterion("command: cargo test\n"),
            parse_criterion("command: cargo build\nexclusive: true\n"),
        ],
        before_stage: vec![
            parse_check("command: echo plain-pre\n"),
            parse_check("command: echo flagged-pre\nexclusive: true\n"),
        ],
        after_stage: vec![
            parse_check("command: echo plain-post\n"),
            parse_check("command: echo flagged-post\nexclusive: true\n"),
        ],
        ..Stage::default()
    }
}

/// The stage file holds exactly the three flags that were set, and the loaded
/// flags equal the originals at acceptance, `before_stage` and `after_stage`.
fn assert_stage_file_round_trip() {
    let work_dir = TempDir::new().expect("tempdir for the work dir");
    let stage = stage_with_flags();
    create_stage(&stage, work_dir.path()).expect("the stage file is written");

    let stages_dir = work_dir.path().join("stages");
    let stage_path = find_stage_file(&stages_dir, STAGE_ID)
        .expect("the stages directory is readable")
        .expect("the stage file exists after save");
    let saved = std::fs::read_to_string(&stage_path).expect("the stage file is readable");
    assert_eq!(
        saved.matches("exclusive: true").count(),
        3,
        "the stage file must hold one flag per set check: {saved}"
    );
    assert!(
        !saved.contains("exclusive: false"),
        "a false flag must not be written to the stage file: {saved}"
    );

    let loaded = load_stage(STAGE_ID, work_dir.path()).expect("the stage file loads");
    assert_eq!(
        criterion_flags(&loaded.acceptance),
        criterion_flags(&stage.acceptance),
        "acceptance flags must survive the stage file"
    );
    assert_eq!(
        check_flags(&loaded.before_stage),
        check_flags(&stage.before_stage),
        "before_stage flags must survive the stage file"
    );
    assert_eq!(
        check_flags(&loaded.after_stage),
        check_flags(&stage.after_stage),
        "after_stage flags must survive the stage file"
    );
}

/// A plan stage definition reads `exclusive: true` on `before_stage` and
/// `after_stage` checks.
fn assert_plan_stage_definition_reads_the_flag() {
    let text = "\
id: plan-stage
name: Plan stage
working_dir: .
before_stage:
  - command: echo pre
    exclusive: true
after_stage:
  - command: echo post
    exclusive: true
";
    let definition: StageDefinition =
        yaml::from_str(text).expect("a plan stage with the flag must deserialise");
    assert!(
        definition.before_stage[0].exclusive,
        "before_stage must read `exclusive: true`: {:?}",
        definition.before_stage
    );
    assert!(
        definition.after_stage[0].exclusive,
        "after_stage must read `exclusive: true`: {:?}",
        definition.after_stage
    );
}
