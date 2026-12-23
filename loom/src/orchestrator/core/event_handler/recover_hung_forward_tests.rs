//! The subagent hold on a stall kill follows the running starts of the hung
//! session, whatever the lifecycle journal says about earlier workers.

use std::fs;
use std::io::Write;
use std::path::Path;

use chrono::{Duration, Utc};

use super::governor_tests::assign_stage_session;
use super::recover_hung_tests::{report, ESCALATING_SILENCE_SECS};
use super::tests::{executing_stage, handoff_work_dir, orchestrator_for, recorded_session};
use crate::orchestrator::monitor::hung_latch::queue_hold::tests::{admit, entry, write_queue};
use crate::subagent_lifecycle::claude_running::tests::{append_stop, write_start};
use crate::subagent_lifecycle::tests::append_idle_teammate;
use crate::units::queue::{UnitState, Verdict};

const STAGE: &str = "test-stage";
const PARENT: &str = "parent-uuid-a";

/// Whether the kill is held for a session whose evidence `arrange` writes.
fn kill_held(arrange: impl FnOnce(&Path, &str)) -> bool {
    let temp = handoff_work_dir();
    let root = temp.path().canonicalize().unwrap();
    let work = root.join(".loom").join("work");
    executing_stage(&work);
    let session = recorded_session(&work);
    assign_stage_session(&work, &session.id);
    arrange(&work, &session.id);
    let mut orchestrator = orchestrator_for(&work, &root);
    let hung = report(&session.id, ESCALATING_SILENCE_SECS);
    let (_, held) =
        orchestrator.foreground_stall_facts(STAGE, Some(&session), None, &hung, Utc::now());
    held
}

fn start(work: &Path, session: &str, agent: &str, secs_ago: i64) {
    let started = Utc::now() - Duration::seconds(secs_ago);
    write_start(work, STAGE, session, PARENT, agent, started).unwrap();
}

/// `agent` starts, stops, and then its transcript grows, which leaves the
/// journal record stale.
fn stopped_then_grown(work: &Path, session: &str, agent: &str) {
    start(work, session, agent, 120);
    let stopped = Utc::now() - Duration::seconds(60);
    append_stop(work, STAGE, session, PARENT, agent, stopped).unwrap();
    let transcript = work
        .join("claude-project")
        .join(PARENT)
        .join("subagents")
        .join(format!("agent-{agent}.jsonl"));
    let mut file = fs::OpenOptions::new()
        .append(true)
        .open(transcript)
        .unwrap();
    writeln!(file, "{{\"type\":\"assistant\"}}").unwrap();
}

#[test]
fn a_woken_agent_holds_the_kill_despite_its_stale_stop_record() {
    assert!(kill_held(|work, session| {
        stopped_then_grown(work, session, "agent-a");
        start(work, session, "agent-a", 10);
    }));
}

#[test]
fn a_new_agent_holds_the_kill_beside_a_stale_stop_record() {
    assert!(kill_held(|work, session| {
        stopped_then_grown(work, session, "agent-a");
        start(work, session, "agent-b", 10);
    }));
}

#[test]
fn an_idle_teammate_does_not_hold_the_kill() {
    assert!(!kill_held(|work, session| {
        append_idle_teammate(work, STAGE, session).unwrap();
    }));
}

/// One unit in its check beside one the daemon has admitted.
fn checking_beside_admitted(work: &Path) {
    let units = vec![
        entry("w1", UnitState::Ended, Some(Verdict::Checking)),
        entry("w2", UnitState::Admitted, None),
    ];
    write_queue(work, STAGE, units);
}

#[test]
fn a_moving_queue_holds_the_kill() {
    assert!(kill_held(|work, _| checking_beside_admitted(work)));
    assert!(!kill_held(|work, _| {
        let passed = entry("w1", UnitState::Ended, Some(Verdict::Passed));
        write_queue(work, STAGE, vec![passed]);
    }));
}

#[test]
fn an_admitted_unspawned_unit_does_not() {
    assert!(!kill_held(|work, _| {
        checking_beside_admitted(work);
        admit(work, STAGE, "w2");
    }));
}
