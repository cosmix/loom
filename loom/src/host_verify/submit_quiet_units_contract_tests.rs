//! Contracts of stage dispatch; written by its contract writer.

use std::path::Path;

use chrono::{DateTime, TimeZone, Utc};
use tempfile::TempDir;

use crate::fs::stage_store::create_stage;
use crate::host_verify::submit::quiet::tree_writers;
use crate::models::stage::units::Lane;
use crate::models::stage::Stage;
use crate::units::queue::{
    self, AttemptEnd, AttemptRecord, QueueEntry, UnitKind, UnitState, Verdict,
};

const STAGE: &str = "s1";
const SESSION: &str = "session-1";

fn at(minute: u32) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 4, 5, minute, 6)
        .single()
        .expect("fixed test time")
}

fn entry(id: &str, kind: UnitKind) -> QueueEntry {
    QueueEntry {
        id: id.to_string(),
        kind,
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
        state: UnitState::Waiting,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict: None,
        attempts: Vec::new(),
    }
}

/// An entry of `kind` that has ended with `verdict`.
fn ended(id: &str, kind: UnitKind, verdict: Verdict) -> QueueEntry {
    let mut unit = entry(id, kind);
    unit.state = UnitState::Ended;
    unit.verdict = Some(verdict);
    unit
}

/// A passed implement entry beside a waiting implement entry at attempt 2,
/// queued again one rung up after one own failure on haiku.
fn passed_beside_a_retry() -> Vec<QueueEntry> {
    let passed = ended("w1", UnitKind::Implement, Verdict::Passed);
    let mut retry = entry("w2", UnitKind::Implement);
    retry.attempt = 2;
    retry.lane = Lane::Sonnet;
    retry.attempts = vec![AttemptRecord {
        attempt: 1,
        lane: "haiku".to_string(),
        started_at: Some(at(1)),
        ended_at: at(2),
        end: AttemptEnd::OwnFailure,
        evidence: None,
    }];
    vec![passed, retry]
}

/// A work directory holding the stage record of `STAGE`, run by `SESSION`.
fn stage_work(tmp: &TempDir) -> &Path {
    let work = tmp.path();
    let stage = Stage {
        id: STAGE.to_owned(),
        session: Some(SESSION.to_owned()),
        ..Stage::new(STAGE.to_owned(), None)
    };
    create_stage(&stage, work).expect("the stage record is written");
    work
}

fn write_queue(work: &Path, units: Vec<QueueEntry>) {
    queue::update(work, STAGE, |unit_queue| {
        unit_queue.units = units;
        Ok(())
    })
    .expect("the queue is written");
}

fn update_first(work: &Path, change: impl FnOnce(&mut QueueEntry)) {
    queue::update(work, STAGE, |unit_queue| {
        let unit = unit_queue
            .units
            .first_mut()
            .expect("the queue holds an entry");
        change(unit);
        Ok(())
    })
    .expect("the queue is updated");
}

/// What the stage session does with an undecided entry: a fix request takes it
/// over as a waiting fix entry on Sonnet, one attempt higher, with no verdict.
fn take_over_as_fix(work: &Path) {
    update_first(work, |unit| {
        unit.kind = UnitKind::Fix;
        unit.lane = Lane::Sonnet;
        unit.attempt += 1;
        unit.state = UnitState::Waiting;
        unit.verdict = None;
    });
}

fn end_with(work: &Path, verdict: Verdict) {
    update_first(work, |unit| {
        unit.state = UnitState::Ended;
        unit.verdict = Some(verdict);
    });
}

/// Asserts that no subagent is out and that `writing()` is `holds` for `case`.
fn assert_gate(case: &str, work: &Path, holds: bool) {
    let writers = tree_writers(work, STAGE, SESSION);
    assert!(
        writers.out.is_empty(),
        "{case}: no subagent ledger is written, so no worker is out; got {:?}",
        writers.out
    );
    assert_eq!(
        writers.writing(),
        holds,
        "{case}: writing() must be {holds} for this queue"
    );
}

/// A queue whose entries must hold the gate.
fn holds_with(case: &str, units: Vec<QueueEntry>) {
    let tmp = TempDir::new().expect("temp dir");
    let work = stage_work(&tmp);
    write_queue(work, units);
    assert_gate(case, work, true);
}

/// A queue whose entries must leave the gate free.
fn frees_with(case: &str, units: Vec<QueueEntry>) {
    let tmp = TempDir::new().expect("temp dir");
    let work = stage_work(&tmp);
    write_queue(work, units);
    assert_gate(case, work, false);
}

/// The stage has no queue file at all.
fn without_a_queue(case: &str) {
    let tmp = TempDir::new().expect("temp dir");
    assert_gate(case, stage_work(&tmp), false);
}

/// An undecided entry holds the gate; a fix request takes it over and it still
/// holds; once it passes the gate is free.
fn undecided_entry_holds_until_it_passes() {
    let tmp = TempDir::new().expect("temp dir");
    let work = stage_work(&tmp);
    write_queue(
        work,
        vec![ended("w1", UnitKind::Implement, Verdict::Undecided)],
    );
    assert_gate("sequence: undecided entry", work, true);
    take_over_as_fix(work);
    assert_gate("sequence: waiting fix entry taken over", work, true);
    end_with(work, Verdict::Passed);
    assert_gate("sequence: fix entry passed", work, false);
}

#[test]
fn pending_and_undecided_units_hold_the_gate() {
    holds_with(
        "case 1: one waiting implement entry",
        vec![entry("w1", UnitKind::Implement)],
    );
    holds_with(
        "case 2: one passed entry beside one waiting entry at attempt 2",
        passed_beside_a_retry(),
    );
    holds_with(
        "case 3: one entry ended with verdict checking",
        vec![ended("w1", UnitKind::Implement, Verdict::Checking)],
    );
    holds_with(
        "case 4: one entry ended with verdict unconfirmed",
        vec![ended("w1", UnitKind::Implement, Verdict::Unconfirmed)],
    );
    holds_with(
        "case 5: one entry ended with verdict undecided",
        vec![ended("w1", UnitKind::Implement, Verdict::Undecided)],
    );
    frees_with(
        "case 6: two implement and one fix entry, all ended and passed",
        vec![
            ended("w1", UnitKind::Implement, Verdict::Passed),
            ended("w2", UnitKind::Implement, Verdict::Passed),
            ended("w3", UnitKind::Fix, Verdict::Passed),
        ],
    );
    frees_with(
        "case 7: one entry ended and passed beside one ended and exhausted",
        vec![
            ended("w1", UnitKind::Implement, Verdict::Passed),
            ended("w2", UnitKind::Implement, Verdict::Exhausted),
        ],
    );
    without_a_queue("case 8: no queue file");
    frees_with(
        "case 9: all writers passed beside one waiting review entry",
        vec![
            ended("w1", UnitKind::Implement, Verdict::Passed),
            ended("w2", UnitKind::Fix, Verdict::Passed),
            entry("w3", UnitKind::Review),
        ],
    );
    undecided_entry_holds_until_it_passes();
}
