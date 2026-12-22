//! The review gate and the store it reads (DESIGN D12).

use super::{test_support::round, *};
use crate::models::review::Finding;
use crate::verify::contracts::store::refreeze_set;
use crate::verify::contracts::test_support::{contract_worktree, CONTRACT_CONTENT, CONTRACT_FILE};
use crate::verify::review::churn::{load_review_churn, ReviewChurn};
use crate::verify::review::coverage::MovedBase;
use crate::verify::review::fingerprint::ChangeFingerprint;
use crate::verify::review::frozen_cover::frozen_digests;
use crate::verify::review::frozen_cover::test_support::freeze;
use crate::verify::review::report::parse_review;
use crate::verify::review::store::{
    finding_id, next_round, open_findings, write_round, RecordedFinding,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use tempfile::TempDir;

pub(super) const STAGE: &str = "s1";

pub(super) struct Fixture {
    _tmp: TempDir,
    pub(super) work_dir: PathBuf,
    worktree: PathBuf,
    pub(super) stage: Stage,
}

/// A v2 standard stage, its work dir, and its worktree on `loom/s1` off
/// `main` with one untracked change.
pub(super) fn fixture() -> Fixture {
    let tmp = TempDir::new().unwrap();
    let work_dir = tmp.path().join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let worktree = contract_worktree(&tmp.path().join("repo"), STAGE);
    let stage = Stage {
        id: STAGE.to_string(),
        plan_version: 2,
        stage_type: StageType::Standard,
        ..Stage::default()
    };
    Fixture {
        _tmp: tmp,
        work_dir,
        worktree,
        stage,
    }
}

fn current(fx: &Fixture) -> ChangeFingerprint {
    fingerprint::compute(&fx.worktree, "main").unwrap()
}

fn snapshot(path: &str, content: Option<&str>) -> ChangeFingerprint {
    fingerprint::fingerprint_from(
        "base",
        &[
            ("anchor.rs".into(), Some(b"fn anchor() {}\n".to_vec())),
            (path.into(), content.map(|text| text.as_bytes().to_vec())),
        ],
    )
}

#[test]
fn gate_allows_only_prose_changes() {
    let cases = [
        ("a.rs", "fn a() {}\n", "// note\nfn a() {}\n\n", false),
        ("a.rs", "fn a() {}\n", "fn b() {}\n", false),
        (
            "a.rs",
            "struct A;\n",
            "#[derive(Clone)]\nstruct A;\n",
            false,
        ),
        ("a.ts", "run();\n", "// @ts-ignore\nrun();\n", false),
        (
            "a.ts",
            "run();\n",
            "/// <reference types=\"x\" />\nrun();\n",
            false,
        ),
        ("a.ts", "// eslint-disable\nrun();\n", "run();\n", false),
        ("doc/x.md", "old", "new", true),
        ("skills/y/SKILL.md", "old", "new", false),
        ("agents/z.md", "old", "new", false),
        ("CLAUDE.md.template", "old", "new", false),
        ("loom/tests/fixtures/a.md", "old", "new", false),
        ("a.sh", "run\n", "# note\nrun\n", false),
    ];
    let fx = fixture();
    for (path, before, after, allowed) in cases {
        let seen = round(1, &snapshot(path, Some(before)), &[], &[]);
        write_round_case(&fx, seen, &snapshot(path, Some(after)), allowed, path);
    }
}

#[path = "gate_freshness_tests.rs"]
mod freshness_tests;

fn write_round_case(
    fx: &Fixture,
    seen: ReviewRound,
    now: &ChangeFingerprint,
    allowed: bool,
    path: &str,
) {
    let tmp = TempDir::new().unwrap();
    write_round(tmp.path(), STAGE, &seen).unwrap();
    assert_eq!(check(&fx.stage, tmp.path(), now).is_ok(), allowed, "{path}");
}

#[test]
fn new_deleted_files_moved_bases_and_baseless_rounds_are_due() {
    let files = [("a.rs".into(), Some(b"fn a() {}\n".to_vec()))];
    let before = fingerprint::fingerprint_from("base", &files);
    let seen = round(1, &before, &[], &[]);
    let exempt = Exempt::default();
    let empty = fingerprint::fingerprint_from("base", &[]);
    assert_eq!(
        due_files(&[round(1, &empty, &[], &[])], &before, &exempt),
        ["a.rs"]
    );
    let deleted = fingerprint::fingerprint_from("base", &[("a.rs".into(), None)]);
    let rounds = std::slice::from_ref(&seen);
    assert_eq!(due_files(rounds, &deleted, &exempt), ["a.rs"]);
    let moved = fingerprint::fingerprint_from("other", &files);
    assert_eq!(due_files(rounds, &moved, &exempt), ["a.rs"]);

    let mut baseless = seen;
    baseless.base.clear();
    assert_eq!(due_files(&[baseless], &before, &exempt), ["a.rs"]);
}

#[test]
fn baseless_records_deserialize_and_cover_nothing() {
    let before =
        fingerprint::fingerprint_from("base", &[("a.rs".into(), Some(b"fn a() {}\n".to_vec()))]);
    let mut json = serde_json::to_value(round(1, &before, &[], &[])).unwrap();
    json.as_object_mut().unwrap().remove("base");
    json.as_object_mut().unwrap().remove("behaviour");
    let legacy: ReviewRound = serde_json::from_value(json).unwrap();
    assert!(legacy.base.is_empty());
    assert!(legacy.behaviour.is_empty());
    assert_eq!(due_files(&[legacy], &before, &Exempt::default()), ["a.rs"]);
}

fn gate(fx: &Fixture) -> Result<()> {
    check(&fx.stage, &fx.work_dir, &current(fx))
}

fn write_record(fx: &Fixture, file: &str, json: &str) {
    let dir = fx.work_dir.join("reviews").join(STAGE);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(file), json).unwrap();
}

/// One `carried.json` entry in the DESIGN D12 shape.
fn carried_json(id: &str) -> String {
    format!(
        r#"{{ "id": "{id}", "origin_stage": "origin", "dispute": 2, "finding": {{
            "severity": "minor", "file": "src/b.rs", "line": 7, "claim": "c",
            "scenario": "s", "rule": null }} }}"#
    )
}

#[test]
fn gate_fails_while_an_edited_file_is_due() {
    let fx = fixture();
    write_round(&fx.work_dir, STAGE, &round(1, &current(&fx), &[], &[])).unwrap();
    gate(&fx).unwrap();

    std::fs::write(
        fx.worktree.join(CONTRACT_FILE),
        "changed after the review\n",
    )
    .unwrap();

    let error = gate(&fx).unwrap_err().to_string();
    assert!(error.contains("loom stage review status s1"), "{error}");
    assert!(error.contains("1 file(s) due for review"), "{error}");
    assert!(
        error.contains("changed since: tests/x_contract.rs"),
        "{error}"
    );
}

#[test]
fn a_scoped_round_after_an_unscoped_one_passes_the_gate() {
    let fx = fixture();
    let source = fx.worktree.join("src/lib.rs");
    std::fs::write(&source, "pub fn original() {}\n").unwrap();
    let mut first = round(1, &current(&fx), &["review the source edit"], &[]);
    first.findings[0].finding.file = "src/lib.rs".into();
    write_round(&fx.work_dir, STAGE, &first).unwrap();

    std::fs::write(&source, "pub fn corrected() {}\n").unwrap();
    let edited = current(&fx);
    assert!(gate(&fx).is_err());
    let mut follow_up = round(2, &edited, &[], &["F-1-1"]);
    follow_up.scope = Some(vec!["src/lib.rs".into()]);
    write_round(&fx.work_dir, STAGE, &follow_up).unwrap();
    check(&fx.stage, &fx.work_dir, &edited).unwrap();
}

#[test]
fn the_due_problem_lists_each_reason_group() {
    let before = fingerprint::fingerprint_from(
        "base",
        &[
            ("a_dropped.rs".into(), Some(b"dropped".to_vec())),
            ("b_shared.rs".into(), Some(b"shared".to_vec())),
            ("c_edited.rs".into(), Some(b"before".to_vec())),
        ],
    );
    let current = fingerprint::fingerprint_from(
        "other",
        &[
            ("b_shared.rs".into(), Some(b"shared".to_vec())),
            ("c_edited.rs".into(), Some(b"after".to_vec())),
        ],
    );
    let moved = MovedBase {
        between: BTreeSet::from(["b_shared.rs".into()]),
        held: BTreeMap::new(),
    };
    let exempt = Exempt {
        moves: BTreeMap::from([("base".into(), Ok(moved))]),
        ..Exempt::default()
    };

    assert_eq!(
        coverage_problems(&[round(1, &before, &[], &[])], &current, &exempt),
        [
            "3 file(s) due for review (the base commit moved from base to other): \
          changed since: c_edited.rs; also changed on the target branch: b_shared.rs; \
          no longer changed by the stage, which only an unscoped round covers: a_dropped.rs"
        ]
    );
}

#[test]
fn the_gate_covers_only_the_current_frozen_replacement_on_the_same_base() {
    let fx = fixture();
    freeze(&fx.stage, &fx.work_dir, CONTRACT_FILE, CONTRACT_CONTENT);
    let seen = round(1, &current(&fx), &[], &[]);
    write_round(&fx.work_dir, STAGE, &seen).unwrap();
    let rounds = store::load_rounds(&fx.work_dir, STAGE).unwrap();
    let replacement = b"#[test]\nfn replacement() { assert!(true); }\n";
    let file = fx.worktree.join(CONTRACT_FILE);
    std::fs::write(&file, replacement).unwrap();
    refreeze_set(
        &fx.work_dir,
        STAGE,
        &[(CONTRACT_FILE.to_string(), replacement.to_vec())],
        &[],
    )
    .unwrap();
    let exempt = Exempt {
        frozen: frozen_digests(&fx.stage, &fx.work_dir).unwrap(),
        ..Exempt::default()
    };
    let due = |now: &ChangeFingerprint| due_files(&rounds, now, &exempt);
    assert!(due(&current(&fx)).is_empty());

    let moved = fingerprint::fingerprint_from(
        "other",
        &[(CONTRACT_FILE.to_string(), Some(replacement.to_vec()))],
    );
    assert_eq!(due(&moved), [CONTRACT_FILE]);

    std::fs::write(&file, "fn arbitrary_edit() {}\n").unwrap();
    assert_eq!(due(&current(&fx)), [CONTRACT_FILE]);
    std::fs::write(&file, replacement).unwrap();
    std::fs::write(fx.worktree.join("src/lib.rs"), "pub fn added() {}\n").unwrap();
    assert_eq!(due(&current(&fx)), ["src/lib.rs"]);
}

#[test]
fn gate_fails_with_open_finding() {
    let fx = fixture();
    let seen = current(&fx);
    write_round(
        &fx.work_dir,
        STAGE,
        &round(1, &seen, &["unwrap on input"], &[]),
    )
    .unwrap();

    let error = gate(&fx).unwrap_err().to_string();
    assert!(
        error.contains("open finding F-1-1 (major) src/a.rs:42: unwrap on input"),
        "{error}"
    );
    assert!(
        error.contains("fix them and run a re-review, or dispute them"),
        "{error}"
    );
    assert!(
        error.contains("loom stage dispute-findings s1 --finding <id> ... --reason ..."),
        "{error}"
    );
    assert!(error.contains("loom stage review status s1"), "{error}");
    assert!(!error.contains(" saw "), "the review is current: {error}");
}

#[test]
fn gate_flattens_reviewer_text_in_its_message() {
    let fx = fixture();
    let claim = "first line\nsecond \u{1b}[31mred";
    write_round(&fx.work_dir, STAGE, &round(1, &current(&fx), &[claim], &[])).unwrap();

    let error = gate(&fx).unwrap_err().to_string();
    assert!(!error.contains('\u{1b}'), "{error:?}");
    assert!(
        error.contains("open finding F-1-1 (major) src/a.rs:42: first line second [31mred\n"),
        "{error:?}"
    );
}

#[test]
fn gate_passes_when_later_round_resolves_finding() {
    let fx = fixture();
    let earlier = ChangeFingerprint {
        value: "sha256:earlier".to_string(),
        behaviour: BTreeMap::new(),
        base: "a".repeat(40),
        files: BTreeMap::new(),
    };
    write_round(
        &fx.work_dir,
        STAGE,
        &round(1, &earlier, &["unwrap on input"], &[]),
    )
    .unwrap();
    write_round(
        &fx.work_dir,
        STAGE,
        &round(2, &current(&fx), &[], &["F-1-1"]),
    )
    .unwrap();

    gate(&fx).unwrap();
}

#[test]
fn a_malformed_latest_round_is_quoted_and_is_not_a_review() {
    let fx = fixture();
    let mut malformed = round(1, &current(&fx), &[], &[]);
    malformed.malformed = Some("no loom-review block".to_string());
    write_round(&fx.work_dir, STAGE, &malformed).unwrap();

    let error = gate(&fx).unwrap_err().to_string();
    assert!(
        error.contains("no well-formed review round is recorded"),
        "{error}"
    );
    assert!(
        error.contains("round (1) is malformed: \"no loom-review block\""),
        "{error}"
    );
}

#[test]
fn only_v2_standard_and_integration_verify_stages_are_gated() {
    let fx = fixture();
    let v1 = Stage {
        plan_version: 1,
        ..fx.stage.clone()
    };
    check_at_completion(&v1, &fx.work_dir, None, "main").unwrap();
    let knowledge = Stage {
        stage_type: StageType::Knowledge,
        ..fx.stage.clone()
    };
    check_at_completion(&knowledge, &fx.work_dir, None, "main").unwrap();

    let error = check_at_completion(&fx.stage, &fx.work_dir, None, "main").unwrap_err();
    assert!(error.to_string().contains("no worktree"), "{error}");
    let iv = Stage {
        stage_type: StageType::IntegrationVerify,
        ..fx.stage.clone()
    };
    let worktree = Some(fx.worktree.as_path());
    let error = check_at_completion(&iv, &fx.work_dir, worktree, "main").unwrap_err();
    assert!(
        error.to_string().contains("no well-formed review round"),
        "{error}"
    );
}

#[test]
fn rulings_and_carried_findings_decide_what_stays_open() {
    let fx = fixture();
    let seen = current(&fx);
    let claims = ["dismissed", "upheld", "resolved by itself"];
    let own = round(1, &seen, &claims, &["F-1-3", "origin/F-2-1"]);
    write_round(&fx.work_dir, STAGE, &own).unwrap();
    write_record(
        &fx,
        "rulings.json",
        r#"{ "version": 1, "rulings": [
            { "finding": "F-1-1", "ruling": "dismiss", "target_stage": null, "dispute": 3 },
            { "finding": "F-1-2", "ruling": "uphold", "target_stage": null, "dispute": 3 },
            { "finding": "origin/F-1-4", "ruling": "defer", "target_stage": "later", "dispute": 4 }
        ] }"#,
    );
    let entries = ["origin/F-1-1", "origin/F-2-1", "origin/F-1-4"].map(carried_json);
    let json = format!(r#"{{ "version": 1, "carried": [{}] }}"#, entries.join(","));
    write_record(&fx, "carried.json", &json);

    let open = open_findings(&fx.work_dir, STAGE).unwrap();
    let ids: Vec<&str> = open.iter().map(|finding| finding.id.as_str()).collect();
    assert_eq!(ids, ["F-1-2", "F-1-3", "origin/F-1-1"]);
    assert_eq!(open[0].origin_stage, None);
    assert_eq!(open[2].origin_stage.as_deref(), Some("origin"));
}

#[test]
fn rounds_are_numbered_in_order_and_never_replaced() {
    let tmp = TempDir::new().unwrap();
    let work_dir = tmp.path();
    let seen = ChangeFingerprint {
        value: "sha256:x".to_string(),
        behaviour: BTreeMap::new(),
        base: "b".to_string(),
        files: BTreeMap::from([("src/a.rs".to_string(), "deleted".to_string())]),
    };
    assert_eq!(next_round(work_dir, STAGE).unwrap(), 1);
    write_round(work_dir, STAGE, &round(1, &seen, &["c"], &[])).unwrap();
    assert_eq!(next_round(work_dir, STAGE).unwrap(), 2);

    let again = write_round(work_dir, STAGE, &round(1, &seen, &[], &[])).unwrap_err();
    assert!(again.to_string().contains("already recorded"), "{again:#}");
    let mut misnumbered = round(2, &seen, &["c"], &[]);
    misnumbered.findings[0].id = "F-1-1".to_string();
    assert!(write_round(work_dir, STAGE, &misnumbered).is_err());
    assert!(write_round(work_dir, "../escape", &round(3, &seen, &[], &[])).is_err());

    let raw = std::fs::read_to_string(work_dir.join("reviews/s1/round-1.json")).unwrap();
    let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(json["findings"][0]["id"], "F-1-1");
    assert_eq!(json["findings"][0]["severity"], "major");
    assert_eq!(json["malformed"], serde_json::Value::Null);
    assert_eq!(json["files"]["src/a.rs"], "deleted");
}

/// Writes the round a harvest of a report listing `severities` records.
fn write_parsed_round(fx: &Fixture, number: u32, severities: &[&str]) {
    let findings: Vec<_> = severities
        .iter()
        .map(|severity| {
            serde_json::json!({ "severity": severity, "file": "src/a.rs", "line": 42,
                "claim": "c", "scenario": "s", "rule": null })
        })
        .collect();
    let block = serde_json::json!({ "findings": findings, "suggestions": [],
        "resolved": [], "unresolved": [] });
    let parsed = parse_review(&format!("```loom-review\n{block}\n```\n")).unwrap();
    let record = |(index, finding): (usize, Finding)| RecordedFinding {
        id: finding_id(number, index + 1),
        finding,
    };
    let seen = ReviewRound {
        findings: parsed
            .findings
            .into_iter()
            .enumerate()
            .map(record)
            .collect(),
        resolved: parsed.resolved,
        unresolved: parsed.unresolved,
        ..round(number, &current(fx), &[], &[])
    };
    write_round(&fx.work_dir, STAGE, &seen).unwrap();
}

fn churn(fx: &Fixture) -> ReviewChurn {
    load_review_churn(&fx.work_dir, STAGE, None).unwrap()
}

#[test]
fn four_minor_only_rounds_never_exhaust_the_review_cap_and_the_gate_passes() {
    let fx = fixture();
    for (number, severity) in (1..).zip(["minor", "Minor", " minor ", "MINOR"]) {
        write_parsed_round(&fx, number, &[severity]);
    }

    let churn = churn(&fx);
    assert_eq!((churn.counted, churn.open), (4, 0));
    assert!(!churn.exhausted());
    assert!(open_findings(&fx.work_dir, STAGE).unwrap().is_empty());
    gate(&fx).unwrap();
}

#[test]
fn one_open_major_exhausts_the_cap_after_four_rounds() {
    let fx = fixture();
    write_parsed_round(&fx, 1, &["minor"]);
    write_parsed_round(&fx, 2, &["major", "Minor"]);
    write_parsed_round(&fx, 3, &[" minor "]);
    write_parsed_round(&fx, 4, &["MINOR"]);

    let churn = churn(&fx);
    assert_eq!((churn.counted, churn.open), (4, 1));
    assert!(churn.exhausted());
    let error = gate(&fx).unwrap_err().to_string();
    assert!(error.contains("open finding F-2-1 (major)"), "{error}");
}
