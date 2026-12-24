//! Tests for the units section of the stage signal.

use std::collections::BTreeMap;

use super::*;
use crate::models::stage::{Implementer, Implementers, Lane, StageType, UnitFacts};
use crate::orchestrator::signals::recovery_sections::push_semi_stable;
use crate::orchestrator::signals::test_prose::ORCHESTRATION_SKILL;
use crate::orchestrator::signals::types::EmbeddedContext;
use crate::unit_claims::{save, ClaimState, UnitClaim};

fn unit(id: &str, lane: Lane, after: &[&str], brief: &str, checks: &[&str]) -> UnitSpec {
    UnitSpec {
        id: id.to_string(),
        owns: vec![format!("src/{id}.txt")],
        creates: Vec::new(),
        changes: Vec::new(),
        brief: brief.to_string(),
        after: after.iter().map(|entry| entry.to_string()).collect(),
        lane,
        effort: None,
        facts: UnitFacts::default(),
        check: checks
            .iter()
            .map(|cmd| AcceptanceCriterion::Simple(cmd.to_string()))
            .collect(),
        why: String::new(),
    }
}

fn stage_with_units(id: &str, units: Vec<UnitSpec>) -> Stage {
    let mut stage = Stage {
        id: id.to_string(),
        plan_version: 2,
        stage_type: StageType::Standard,
        ..Stage::default()
    };
    stage.unit_record.units = units;
    stage
}

fn py_stage() -> Stage {
    stage_with_units(
        "py-stage",
        vec![
            unit(
                "u-py",
                Lane::Haiku,
                &[],
                "briefs/u-py.md",
                &["pytest tests/test_cli.py -q"],
            ),
            unit(
                "u-js",
                Lane::Sonnet,
                &["u-py"],
                "briefs/u-js.md",
                &["bunx vitest run"],
            ),
        ],
    )
}

fn rs_stage() -> Stage {
    stage_with_units(
        "rs-stage",
        vec![unit(
            "u-rust",
            Lane::AgyNeon,
            &[],
            "briefs/u-rust.md",
            &["cargo test --lib parser"],
        )],
    )
}

fn claim(state: ClaimState, failures: &[&str], brief: &str) -> UnitClaim {
    UnitClaim {
        state,
        failures: failures.iter().map(|text| text.to_string()).collect(),
        amended: None,
        brief: brief.to_string(),
    }
}

fn save_claims(work_dir: &Path, stage_id: &str, entries: &[(&str, ClaimState, &[&str], &str)]) {
    let units = entries
        .iter()
        .map(|(id, state, failures, brief)| ((*id).to_string(), claim(*state, failures, brief)))
        .collect();
    save(
        work_dir,
        &UnitClaims {
            stage_id: stage_id.to_string(),
            units,
            notes: Vec::new(),
        },
    )
    .unwrap();
}

fn render(stage: &Stage, work_dir: &Path) -> String {
    let mut content = String::new();
    append_units_section(&mut content, stage, work_dir);
    content
}

fn assert_rs_stage_held(work_dir: &Path) {
    save_claims(
        work_dir,
        "rs-stage",
        &[(
            "u-rust",
            ClaimState::Held,
            &["path src/parser.rs missing"],
            "briefs/u-rust.md",
        )],
    );
    let out = render(&rs_stage(), work_dir);
    assert!(out.contains("`cargo test --lib parser`"), "{out}");
    assert!(
        out.contains("loom stage units amend rs-stage u-rust"),
        "{out}"
    );
}

#[test]
fn a_held_unit_lists_its_failure_and_amend_command() {
    let temp = tempfile::tempdir().unwrap();
    save_claims(
        temp.path(),
        "py-stage",
        &[
            (
                "u-py",
                ClaimState::Held,
                &["symbol parse_args not found"],
                "briefs/u-py.md",
            ),
            ("u-js", ClaimState::Resolved, &[], "briefs/u-js.md"),
        ],
    );

    let out = render(&py_stage(), temp.path());
    assert!(
        out.contains("spawn what the queue names, as named")
            && !out.contains("start it")
            && !out.contains("one worker per unit"),
        "{out}"
    );
    assert!(
        out.contains("\"In a daemon-run stage\" of the loom-orchestration skill has the exits"),
        "{out}"
    );
    assert!(ORCHESTRATION_SKILL
        .lines()
        .any(|line| line == "## In a daemon-run stage"));
    for needle in [
        "## Units",
        "`u-py` (held)",
        "is held: symbol parse_args not found",
        "loom stage units amend py-stage u-py",
        "| haiku |",
        "| sonnet |",
        "`pytest tests/test_cli.py -q`",
        "`bunx vitest run`",
    ] {
        assert!(out.contains(needle), "missing {needle:?} in:\n{out}");
    }
    let js_row = out
        .lines()
        .find(|line| line.starts_with("| `u-js`"))
        .expect("u-js row");
    assert!(js_row.contains("| u-py |"), "{js_row}");
    assert!(!js_row.contains("(held)"), "{js_row}");
    assert_rs_stage_held(temp.path());
}

fn numbered_units(prefix: &str, count: usize, cmd: &str) -> Vec<UnitSpec> {
    (0..count)
        .map(|i| {
            unit(
                &format!("{prefix}-{i}"),
                Lane::Haiku,
                &[],
                &format!("briefs/{prefix}-{i}.md"),
                &[cmd],
            )
        })
        .collect()
}

#[test]
fn the_section_is_capped() {
    let temp = tempfile::tempdir().unwrap();
    let out = render(
        &stage_with_units("many", numbered_units("u", 60, "pytest -q")),
        temp.path(),
    );
    assert!(out.contains("`u-0`") && out.contains("`u-39`"), "{out}");
    assert!(!out.contains("`u-40`"), "{out}");
    assert!(
        out.trim_end()
            .ends_with("and 20 more units: loom stage units show many"),
        "{out}"
    );
    assert!(out.len() < 10 * 1024, "len={}", out.len());

    let big_cmd = "x".repeat(3000);
    let big_out = render(
        &stage_with_units("large", numbered_units("big", 5, &big_cmd)),
        temp.path(),
    );
    let listed = big_out
        .lines()
        .filter(|line| line.starts_with("| `big-"))
        .count();
    assert!(listed < 5, "listed={listed}");
    let expected = format!("and {} more units: loom stage units show large", 5 - listed);
    assert!(big_out.trim_end().ends_with(&expected), "{big_out}");
    assert!(big_out.len() < 10 * 1024, "len={}", big_out.len());
}

#[test]
fn plan_text_is_single_line() {
    let temp = tempfile::tempdir().unwrap();
    let stage = stage_with_units(
        "san",
        vec![unit(
            "u-py",
            Lane::Haiku,
            &[],
            "briefs/u-py.md",
            &["pytest -k `a | b`"],
        )],
    );
    let claims = UnitClaims {
        stage_id: "san".to_string(),
        units: BTreeMap::from([(
            "u-py".to_string(),
            claim(
                ClaimState::Held,
                &["bad\u{1b}[31m\nsecond | line"],
                "briefs/u-py.md",
            ),
        )]),
        notes: Vec::new(),
    };
    save(temp.path(), &claims).unwrap();

    let out = render(&stage, temp.path());
    assert!(!out.contains('\u{1b}'), "{out:?}");
    let held_line = out
        .lines()
        .find(|line| line.contains("is held:"))
        .expect("held bullet");
    assert!(held_line.contains("bad"), "{held_line}");
    assert!(held_line.contains("second \\| line"), "{held_line}");
    let row = out
        .lines()
        .find(|line| line.starts_with("| `u-py`"))
        .expect("u-py row");
    assert!(row.contains("`pytest -k 'a \\| b'`"), "{row}");
}

#[test]
fn a_stage_without_units_gets_no_section() {
    let temp = tempfile::tempdir().unwrap();
    let mut content = "existing".to_string();
    append_units_section(&mut content, &Stage::default(), temp.path());
    assert_eq!(content, "existing");
}

#[test]
fn extra_checks_notes_empty_failures_and_omitted_held_units() {
    let temp = tempfile::tempdir().unwrap();
    let mut units: Vec<UnitSpec> = (0..42)
        .map(|i| {
            unit(
                &format!("u-{i}"),
                Lane::Haiku,
                &[],
                &format!("briefs/u-{i}.md"),
                if i == 0 {
                    &["c1", "c2", "c3", "c4", "c5"]
                } else {
                    &[]
                },
            )
        })
        .collect();
    units[41].id = "u-tail".to_string();
    let stage = stage_with_units("extra", units);
    let claims = UnitClaims {
        stage_id: "extra".to_string(),
        units: BTreeMap::from([(
            "u-tail".to_string(),
            claim(ClaimState::Held, &[], "briefs/u-41.md"),
        )]),
        notes: vec!["unowned\nnote | here".to_string()],
    };
    save(temp.path(), &claims).unwrap();

    let out = render(&stage, temp.path());
    assert!(out.contains("`c1`<br>`c2`<br>`c3`<br>and 2 more"), "{out}");
    assert!(!out.contains("`c4`"), "{out}");
    assert!(
        out.contains("- `u-tail` is held: no reason recorded."),
        "{out}"
    );
    assert!(out.contains("- unowned note \\| here\n"), "{out}");
    assert!(
        out.trim_end()
            .ends_with("and 2 more units: loom stage units show extra"),
        "{out}"
    );
}

#[test]
fn v2_section_includes_units_and_parse_expects_heading() {
    let temp = tempfile::tempdir().unwrap();
    let mut content = String::new();
    super::super::v2_section::append_v2_section(&mut content, &py_stage(), temp.path());
    assert!(content.contains("## Units"), "{content}");
    assert!(super::super::parse::EXPECTED_SECTIONS.contains(&"Units"));
}

/// A record holding every unit of `stage`, each with 20 long failures.
fn save_all_held(work_dir: &Path, stage: &Stage) {
    let long = "x".repeat(512);
    let failures = vec![long.as_str(); 20];
    let entries: Vec<_> = stage
        .unit_record
        .units
        .iter()
        .map(|unit| {
            (
                unit.id.as_str(),
                ClaimState::Held,
                failures.as_slice(),
                unit.brief.as_str(),
            )
        })
        .collect();
    save_claims(work_dir, &stage.id, &entries);
}

#[test]
fn an_oversized_held_unit_keeps_every_amend_command() {
    let temp = tempfile::tempdir().unwrap();
    let stage = stage_with_units("wide", numbered_units("w", 2, "true"));
    save_all_held(temp.path(), &stage);

    let out = render(&stage, temp.path());

    for id in ["w-0", "w-1"] {
        let command = format!("loom stage units amend wide {id} ");
        assert!(out.contains(&command), "{id}: {}", out.len());
    }
    assert!(out.len() < 10 * 1024, "len={}", out.len());
}

#[test]
fn held_units_left_out_of_the_section_are_counted() {
    let temp = tempfile::tempdir().unwrap();
    let stage = stage_with_units("crowd", numbered_units("c", 30, "true"));
    save_all_held(temp.path(), &stage);

    let out = render(&stage, temp.path());

    let listed = out.lines().filter(|line| line.contains("is held:")).count();
    assert!(listed > 0 && listed < 30, "listed={listed}");
    let count = format!(
        "and {} more held units: loom stage units show crowd",
        30 - listed
    );
    assert!(out.contains(&count), "{out}");
}

#[test]
fn a_stage_the_daemon_fills_no_queue_for_gets_no_units_text() {
    let temp = tempfile::tempdir().unwrap();
    let mut stage = rs_stage();
    stage.stage_type = StageType::IntegrationVerify;
    stage.implementers = Implementers::new(vec![Implementer::Codex]);

    assert_eq!(render(&stage, temp.path()), "");

    let mut signal = String::new();
    push_semi_stable(&mut signal, &stage, &EmbeddedContext::default());
    assert!(signal.contains("This stage has no unit queue"), "{signal}");
    assert!(!signal.contains("THE DAEMON STARTS"), "{signal}");
}
