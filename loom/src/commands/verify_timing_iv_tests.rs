//! The timing rules of an integration-verify stage's `loom check`: a full
//! check waits for returned workers and a clean review round; every other
//! selection is never refused.

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::tests::{context, damage_round, stage, start, stop, SESSION, STAGE};
use super::{next_step, refusal};
use crate::commands::verify::CheckSelection;
use crate::host_verify::JobState;
use crate::models::review::Finding;
use crate::models::stage::{Stage, StageType};
use crate::verify::review::report::parse_review;
use crate::verify::review::store::{
    finding_id, load_rounds, write_round, RecordedFinding, ReviewRound, RECORD_VERSION,
};

fn iv_stage(plan_version: u32) -> Stage {
    let mut stage = stage(StageType::IntegrationVerify);
    stage.plan_version = plan_version;
    stage
}

/// A well-formed round `number`: it raises `findings` (ids `F-<number>-<k>`),
/// resolves `resolved`, and covers `scope` files only when given.
fn round(work: &Path, number: u32, findings: usize, resolved: &[&str], scope: Option<&str>) {
    let round = ReviewRound {
        version: RECORD_VERSION,
        round: number,
        agent_id: format!("reviewer-{number}"),
        harvested_at: chrono::Utc::now(),
        fingerprint: "sha256:0000".to_string(),
        base: String::new(),
        behaviour: Default::default(),
        files: Default::default(),
        malformed: None,
        scope: scope.map(|file| vec![file.to_string()]),
        findings: (1..=findings)
            .map(|k| RecordedFinding {
                id: format!("F-{number}-{k}"),
                finding: Finding {
                    severity: "high".to_string(),
                    file: "a.rs".to_string(),
                    line: 1,
                    claim: "claim".to_string(),
                    scenario: None,
                    rule: None,
                },
            })
            .collect(),
        resolved: resolved.iter().map(|id| id.to_string()).collect(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    };
    write_round(work, STAGE, &round).unwrap();
}

fn refused(work: &Path, stage: &Stage, selection: &CheckSelection, force: bool) -> Option<String> {
    refusal(&context("stage"), stage, work, (selection, force), || false)
}

fn full(work: &Path) -> Option<String> {
    refused(work, &iv_stage(2), &CheckSelection::All, false)
}

#[test]
fn a_full_check_without_a_round_is_refused() {
    let work = TempDir::new().unwrap();

    let text = full(work.path()).expect("refused");

    assert!(text.contains("no review round is recorded"), "{text}");
    assert!(text.contains("loom check s1 --static"), "{text}");
    assert!(text.contains("loom check s1 --criterion <n>"), "{text}");
}

#[test]
fn a_clean_round_lets_a_full_check_through() {
    let work = TempDir::new().unwrap();
    round(work.path(), 1, 0, &[], None);

    assert_eq!(full(work.path()), None);
}

#[test]
fn a_round_whose_only_item_was_a_minor_suggestion_does_not_refuse() {
    let work = TempDir::new().unwrap();
    let parsed = parse_review(
        r#"```loom-review
{"findings":[{"severity":"minor","file":"a.rs","line":1,
              "claim":"The name is unclear","scenario":"Two counters have similar names"}]}
```"#,
    )
    .unwrap();
    let round = ReviewRound {
        version: RECORD_VERSION,
        round: 1,
        agent_id: "reviewer-1".to_string(),
        harvested_at: chrono::Utc::now(),
        fingerprint: "sha256:0000".to_string(),
        base: String::new(),
        behaviour: Default::default(),
        files: Default::default(),
        malformed: None,
        scope: parsed.scope,
        findings: parsed
            .findings
            .into_iter()
            .enumerate()
            .map(|(index, finding)| RecordedFinding {
                id: finding_id(1, index + 1),
                finding,
            })
            .collect(),
        resolved: parsed.resolved,
        unresolved: parsed.unresolved,
        suggestion_memory_ids: Vec::new(),
    };
    write_round(work.path(), STAGE, &round).unwrap();

    assert_eq!(full(work.path()), None);
}

#[test]
fn a_legacy_minor_finding_refuses() {
    let (scratch, work) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    round(scratch.path(), 1, 1, &[], None);
    let mut recorded = load_rounds(scratch.path(), STAGE).unwrap().remove(0);
    recorded.findings[0].finding.severity = "minor".to_string();
    write_round(work.path(), STAGE, &recorded).unwrap();

    let text = full(work.path()).expect("refused");

    assert!(text.contains("F-1-1"), "{text}");
}

#[test]
fn an_unreadable_round_store_refuses() {
    let work = TempDir::new().unwrap();
    damage_round(work.path());
    let text = full(work.path()).expect("damaged round refused");
    assert!(text.contains("cannot be read"), "{text}");

    let work = TempDir::new().unwrap();
    let reviews = work.path().join("reviews");
    fs::create_dir_all(&reviews).unwrap();
    fs::write(reviews.join(STAGE), "file").unwrap();
    let text = full(work.path()).expect("failed directory listing refused");
    assert!(text.contains("cannot be read"), "{text}");

    let work = TempDir::new().unwrap();
    round(work.path(), 1, 0, &[], None);
    let rulings = work.path().join("reviews").join(STAGE).join("rulings.json");
    fs::write(rulings, "{").unwrap();
    let text = full(work.path()).expect("failed open findings read refused");
    assert!(text.contains("cannot be read"), "{text}");
    assert!(text.contains("invalid rulings.json"), "{text}");
}

#[test]
fn a_scoped_round_alone_counts_as_no_round() {
    let work = TempDir::new().unwrap();
    round(work.path(), 1, 0, &[], Some("a.rs"));

    let text = full(work.path()).expect("refused");

    assert!(text.contains("no review round is recorded"), "{text}");
}

#[test]
fn an_open_finding_refuses_and_is_named() {
    let work = TempDir::new().unwrap();
    round(work.path(), 1, 1, &[], None);

    let text = full(work.path()).expect("refused");

    assert!(text.contains("1 finding(s)"), "{text}");
    assert!(text.contains("F-1-1"), "{text}");
    assert!(text.contains("--criterion <n>"), "{text}");
}

#[test]
fn a_later_round_resolving_the_finding_lets_a_full_check_through() {
    let work = TempDir::new().unwrap();
    round(work.path(), 1, 1, &[], None);
    round(work.path(), 2, 0, &["F-1-1"], None);

    assert_eq!(full(work.path()), None);
}

#[test]
fn the_open_finding_list_stops_at_ten() {
    let work = TempDir::new().unwrap();
    round(work.path(), 1, 12, &[], None);

    let text = full(work.path()).expect("refused");

    assert!(text.contains("12 finding(s)"), "{text}");
    assert!(text.contains("F-1-10"), "{text}");
    assert!(!text.contains("F-1-11"), "{text}");
    assert!(text.contains("and 2 more"), "{text}");
}

#[test]
fn a_worker_out_refuses_a_full_check_even_with_a_clean_round() {
    let work = TempDir::new().unwrap();
    round(work.path(), 1, 0, &[], None);
    start(work.path(), "loom-software-engineer", "agent-7", SESSION);

    let text = full(work.path()).expect("refused");

    assert!(text.contains("loom-software-engineer agent-7"), "{text}");

    stop(work.path(), "agent-7");
    assert_eq!(full(work.path()), None);
}

#[test]
fn a_reviewer_out_refuses_a_full_check_even_with_a_clean_round() {
    let work = TempDir::new().unwrap();
    round(work.path(), 1, 0, &[], None);
    start(work.path(), "loom-code-reviewer", "reviewer-9", SESSION);

    let text = full(work.path()).expect("refused");

    assert!(
        text.contains("a reviewer of this session has not returned"),
        "{text}"
    );
    assert!(text.contains("loom-code-reviewer reviewer-9"), "{text}");

    stop(work.path(), "reviewer-9");
    assert_eq!(full(work.path()), None);
}

#[test]
fn a_reviewer_with_a_recorded_stop_does_not_refuse() {
    let work = TempDir::new().unwrap();
    round(work.path(), 1, 0, &[], None);
    start(work.path(), "loom-code-reviewer", "reviewer-9", SESSION);
    stop(work.path(), "reviewer-9");

    assert_eq!(full(work.path()), None);
}

#[test]
fn a_reviewer_out_does_not_refuse_a_criterion_check() {
    let work = TempDir::new().unwrap();
    start(work.path(), "loom-code-reviewer", "reviewer-9", SESSION);

    assert_eq!(
        refused(
            work.path(),
            &iv_stage(2),
            &CheckSelection::Criteria(vec![0]),
            false
        ),
        None
    );
}

#[test]
fn force_passes_a_reviewer_out() {
    let work = TempDir::new().unwrap();
    round(work.path(), 1, 0, &[], None);
    start(work.path(), "loom-code-reviewer", "reviewer-9", SESSION);

    assert_eq!(
        refused(work.path(), &iv_stage(2), &CheckSelection::All, true),
        None
    );
}

#[test]
fn no_other_selection_is_ever_refused() {
    let work = TempDir::new().unwrap();
    round(work.path(), 1, 1, &[], None);
    start(work.path(), "loom-software-engineer", "agent-7", SESSION);

    for selection in [
        CheckSelection::Criteria(vec![0]),
        CheckSelection::Contracts,
        CheckSelection::Trial(Vec::new()),
        CheckSelection::AtBase(vec![0]),
    ] {
        assert_eq!(refused(work.path(), &iv_stage(2), &selection, false), None);
    }
}

#[test]
fn force_passes_every_refusal() {
    let work = TempDir::new().unwrap();
    let all = CheckSelection::All;
    assert_eq!(refused(work.path(), &iv_stage(2), &all, true), None);
    round(work.path(), 1, 1, &[], None);
    assert_eq!(refused(work.path(), &iv_stage(2), &all, true), None);
    start(work.path(), "loom-software-engineer", "agent-7", SESSION);
    assert_eq!(refused(work.path(), &iv_stage(2), &all, true), None);
}

#[test]
fn a_stage_the_review_gate_does_not_cover_is_refused_only_for_a_worker() {
    let work = TempDir::new().unwrap();
    let all = CheckSelection::All;
    assert_eq!(refused(work.path(), &iv_stage(1), &all, false), None);

    start(work.path(), "loom-software-engineer", "agent-7", SESSION);

    assert!(refused(work.path(), &iv_stage(1), &all, false).is_some());
}

#[test]
fn the_next_step_after_a_full_pass_points_at_the_completion() {
    let (context, stage) = (context("stage"), iv_stage(2));

    let text = next_step(
        (&context, &stage),
        &CheckSelection::All,
        JobState::Passed,
        &[],
    )
    .expect("a next step");

    assert!(text.contains("loom stage complete"), "{text}");
    assert!(!text.contains("stored"), "{text}");
}
