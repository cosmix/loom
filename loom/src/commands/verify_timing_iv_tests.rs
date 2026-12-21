//! The timing rule of an integration-verify stage's `loom check`: a full check
//! is refused only while a writing worker is out; every other selection, and a
//! full check whatever the review holds, is never refused.

use std::path::Path;

use tempfile::TempDir;

use super::tests::{context, stage, start, stop, SESSION, STAGE};
use super::{next_step, refusal};
use crate::commands::verify::CheckSelection;
use crate::host_verify::JobState;
use crate::models::review::Finding;
use crate::models::stage::{Stage, StageType};
use crate::verify::review::store::{write_round, RecordedFinding, ReviewRound, RECORD_VERSION};

fn iv_stage(plan_version: u32) -> Stage {
    let mut stage = stage(StageType::IntegrationVerify);
    stage.plan_version = plan_version;
    stage
}

/// A well-formed unscoped round `number` that raises `findings` open findings
/// (ids `F-<number>-<k>`).
fn round(work: &Path, number: u32, findings: usize) {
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
        scope: None,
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
        resolved: Vec::new(),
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
fn a_full_check_without_a_round_is_requested() {
    let work = TempDir::new().unwrap();

    assert_eq!(full(work.path()), None);
}

#[test]
fn a_reviewer_out_does_not_refuse_a_full_check() {
    let work = TempDir::new().unwrap();
    start(work.path(), "loom-code-reviewer", "reviewer-9", SESSION);

    assert_eq!(full(work.path()), None);
}

#[test]
fn an_open_finding_does_not_refuse_a_full_check() {
    let work = TempDir::new().unwrap();
    round(work.path(), 1, 1);

    assert_eq!(full(work.path()), None);
}

#[test]
fn a_worker_out_refuses_a_full_check() {
    let work = TempDir::new().unwrap();
    start(work.path(), "loom-software-engineer", "agent-7", SESSION);

    let text = full(work.path()).expect("refused");

    assert!(text.contains("loom-software-engineer agent-7"), "{text}");

    stop(work.path(), "agent-7");
    assert_eq!(full(work.path()), None);
}

#[test]
fn no_other_selection_is_ever_refused() {
    let work = TempDir::new().unwrap();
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
    start(work.path(), "loom-software-engineer", "agent-7", SESSION);
    let all = CheckSelection::All;

    assert!(refused(work.path(), &iv_stage(2), &all, false).is_some());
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
