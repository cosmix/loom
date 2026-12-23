//! Contracts of stage dispatch; written by its contract writer.

use std::path::Path;

use tempfile::TempDir;

use super::timing::worker_refusal;
use crate::fs::stage_store::create_stage;
use crate::models::stage::units::Lane;
use crate::models::stage::{Stage, StageStatus};
use crate::units::queue::{self, QueueEntry, UnitKind, UnitState, Verdict};

const STAGE: &str = "s1";
const SESSION: &str = "session-1";

fn entry(id: &str, state: UnitState, verdict: Option<Verdict>) -> QueueEntry {
    QueueEntry {
        id: id.to_string(),
        kind: UnitKind::Implement,
        lane: Lane::Sonnet,
        agent_type: None,
        model: None,
        effort: None,
        brief: format!("briefs/{id}.md"),
        plan_brief: format!("briefs/{id}.md"),
        after: Vec::new(),
        owns: Vec::new(),
        check: Vec::new(),
        scope: None,
        mechanical: false,
        open_design: false,
        attempt: 1,
        same_rung_requeues: 0,
        state,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict,
        attempts: Vec::new(),
    }
}

fn write_stage(work_dir: &Path) {
    let stage = Stage {
        id: STAGE.to_string(),
        status: StageStatus::Executing,
        session: Some(SESSION.to_string()),
        ..Stage::default()
    };
    create_stage(&stage, work_dir).expect("the stage record is written");
}

fn write_queue(work_dir: &Path, units: Vec<QueueEntry>, drained: bool) {
    queue::update(work_dir, STAGE, |queue| {
        queue.units = units;
        queue.unscoped_review_queued = drained;
        queue.drained_at = drained.then(chrono::Utc::now);
        Ok(())
    })
    .expect("the unit queue is written");
}

fn refusal_or_panic(work_dir: &Path) -> String {
    worker_refusal(work_dir, STAGE, SESSION).unwrap_or_else(|| {
        panic!("a queued unit must refuse the check: worker_refusal returned None")
    })
}

fn line_index(text: &str, line: &str) -> Option<usize> {
    text.lines().position(|candidate| candidate.trim() == line)
}

fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn assert_one_queued_unit_is_named(work_dir: &Path) {
    let text = refusal_or_panic(work_dir);
    assert!(
        line_index(&text, "queued unit w2").is_some(),
        "the refusal must name the queued unit w2 on a line of its own; refusal text:\n{text}"
    );
    assert!(
        collapsed(&text).contains("the gate runs when the queue has drained"),
        "the refusal must say the gate runs when the queue has drained; refusal text:\n{text}"
    );
    for line in text.lines().filter(|line| line.starts_with("  ")) {
        assert_eq!(
            line, "  queued unit w2",
            "a worker line must name only the queued unit w2; refusal text:\n{text}"
        );
    }
    assert!(
        !collapsed(&text).contains("If a named worker has in fact returned"),
        "a queued-only refusal must not tell the session to look for a named worker; refusal text:\n{text}"
    );
}

fn assert_both_pending_units_are_named(work_dir: &Path) {
    let text = refusal_or_panic(work_dir);
    let w2 = line_index(&text, "queued unit w2");
    let w3 = line_index(&text, "queued unit w3");
    assert!(
        matches!((w2, w3), (Some(first), Some(second)) if first < second),
        "the refusal must name queued unit w2, then queued unit w3, on lines of their own; refusal text:\n{text}"
    );
}

fn assert_drained_queue_does_not_refuse(work_dir: &Path) {
    let result = worker_refusal(work_dir, STAGE, SESSION);
    assert!(
        result.is_none(),
        "a drained queue must not refuse the check; refusal text:\n{}",
        result.as_deref().unwrap_or("<none>")
    );
}

#[test]
fn a_queued_unit_is_named_by_the_check_refusal() {
    let tmp = TempDir::new().expect("a temporary work directory");
    let work_dir = tmp.path();
    write_stage(work_dir);

    write_queue(work_dir, vec![entry("w2", UnitState::Waiting, None)], false);
    assert_one_queued_unit_is_named(work_dir);

    write_queue(
        work_dir,
        vec![
            entry("w2", UnitState::Waiting, None),
            entry("w3", UnitState::Ended, Some(Verdict::Undecided)),
        ],
        false,
    );
    assert_both_pending_units_are_named(work_dir);

    write_queue(
        work_dir,
        vec![
            entry("w2", UnitState::Ended, Some(Verdict::Passed)),
            entry("w3", UnitState::Ended, Some(Verdict::Passed)),
        ],
        true,
    );
    assert_drained_queue_does_not_refuse(work_dir);
}
