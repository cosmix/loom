//! Contracts of stage claude-units: the spawn guard's unit claim denies an unnamed spawn,
//! a racing claim and an unreadable queue, and passes a stage that has no queue.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::sync::Barrier;

use chrono::Utc;
use serde_json::{json, Value};
use tempfile::{tempdir, TempDir};

use super::unit_claim::{decide, ClaimVerdict};
use crate::models::stage::units::Lane;
use crate::units::queue::{self, QueueEntry, UnitKind, UnitState};
use crate::units::token::{self, ClaimToken};

const STAGE: &str = "orders";
const UNIT: &str = "w1";
const BRIEF: &str = "docs/briefs/w1.md";
const AGENT_TYPE: &str = "loom-software-developer";
const MODEL: &str = "haiku";
const EFFORT: &str = "high";
const PROMPT_HEAD: &str =
    "Unit w1, attempt 1, stage orders. Your brief: docs/briefs/w1.md. Read it in full before anything else.";
const SPAWN_LINE_W1: &str = "- w1: subagent_type \"loom-software-developer\", model \"haiku\", effort \"high\", description \"w1: <a few words>\", prompt first line \"Unit w1, attempt 1, stage orders. Your brief: docs/briefs/w1.md. Read it in full before anything else.\"";
const RULE: &str =
    "Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents";
const RACERS: usize = 8;
const RACE_ROUNDS: usize = 20;

fn w1_entry() -> QueueEntry {
    QueueEntry {
        id: UNIT.to_owned(),
        kind: UnitKind::Implement,
        lane: Lane::Haiku,
        agent_type: Some(AGENT_TYPE.to_owned()),
        model: Some(MODEL.to_owned()),
        effort: Some(EFFORT.to_owned()),
        brief: BRIEF.to_owned(),
        plan_brief: BRIEF.to_owned(),
        after: Vec::new(),
        owns: vec!["src/store.rs".to_owned()],
        check: Vec::new(),
        scope: None,
        mechanical: false,
        open_design: false,
        attempt: 1,
        same_rung_requeues: 0,
        state: UnitState::Admitted,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict: None,
        attempts: Vec::new(),
    }
}

fn w1_token() -> ClaimToken {
    ClaimToken {
        unit_id: UNIT.to_owned(),
        attempt: 1,
        kind: UnitKind::Implement,
        agent_type: AGENT_TYPE.to_owned(),
        model: Some(MODEL.to_owned()),
        effort: Some(EFFORT.to_owned()),
        prompt_head: PROMPT_HEAD.to_owned(),
        scope: None,
        admitted_at: Utc::now(),
    }
}

/// A canonical work directory whose stage queue names w1, with w1 admitted.
fn admitted_stage() -> (TempDir, PathBuf) {
    let dir = tempdir().unwrap();
    let work = fs::canonicalize(dir.path()).unwrap();
    queue::update(&work, STAGE, |q| {
        q.units.push(w1_entry());
        Ok(())
    })
    .unwrap();
    token::write(&work, STAGE, &w1_token()).unwrap();
    (dir, work)
}

/// The Agent call of a typed writer spawn whose prompt starts with w1's prompt head.
fn spawn_call(description: &str) -> Value {
    json!({
        "tool_name": "Agent",
        "session_id": "claude-1",
        "transcript_path": "/t/claude-1.jsonl",
        "tool_input": {
            "subagent_type": AGENT_TYPE,
            "model": MODEL,
            "effort": EFFORT,
            "description": description,
            "prompt": format!("{PROMPT_HEAD}\n\nDo the work."),
        },
    })
}

fn deny_text(verdict: ClaimVerdict) -> String {
    match verdict {
        ClaimVerdict::Deny(text) => text,
        other => panic!("expected a denial, got {other:?}"),
    }
}

fn assert_denied(verdict: &ClaimVerdict, spawn: &str) {
    assert!(
        matches!(verdict, ClaimVerdict::Deny(_)),
        "{spawn} must be denied while the stage's queue is a symlink, got {verdict:?}"
    );
}

fn unit_ids(tokens: Vec<ClaimToken>) -> Vec<String> {
    tokens.into_iter().map(|t| t.unit_id).collect()
}

/// One race: eight threads, released together by one barrier, each call `decide`
/// for the matching spawn of w1.
fn race_for_w1(work: &Path) -> Vec<ClaimVerdict> {
    let call = spawn_call("w1: build the store");
    let barrier = Barrier::new(RACERS);
    std::thread::scope(|scope| {
        let racers: Vec<_> = (0..RACERS)
            .map(|_| {
                scope.spawn(|| {
                    barrier.wait();
                    decide(work, STAGE, &call)
                })
            })
            .collect();
        racers
            .into_iter()
            .map(|racer| racer.join().unwrap())
            .collect()
    })
}

fn assert_one_claim(round: usize, verdicts: &[ClaimVerdict]) {
    let allows = verdicts
        .iter()
        .filter(|v| {
            **v == ClaimVerdict::Allow {
                unit_id: UNIT.to_owned(),
            }
        })
        .count();
    let denies = verdicts
        .iter()
        .filter(|v| matches!(v, ClaimVerdict::Deny(_)))
        .count();
    assert!(
        !verdicts.contains(&ClaimVerdict::Pass),
        "round {round}: a racing spawn passed without a claim, verdicts: {verdicts:?}"
    );
    assert_eq!(
        allows, 1,
        "round {round}: exactly one spawn may be allowed for w1, verdicts: {verdicts:?}"
    );
    assert_eq!(
        denies,
        RACERS - 1,
        "round {round}: the other spawns must be denied, verdicts: {verdicts:?}"
    );
}

/// Moves the stage's queue file out of the stage directory and leaves a symlink to it.
fn queue_behind_symlink(work: &Path) {
    let stage = queue::stage_dir(work, STAGE).unwrap();
    let elsewhere = work.join("elsewhere");
    fs::create_dir(&elsewhere).unwrap();
    let target = elsewhere.join("queue.json");
    fs::rename(stage.join("queue.json"), &target).unwrap();
    symlink(&target, stage.join("queue.json")).unwrap();
}

#[test]
fn a_spawn_the_queue_does_not_name_is_denied() {
    let (_dir, work) = admitted_stage();
    let text = deny_text(decide(&work, STAGE, &spawn_call("w9: x")));
    assert!(
        text.contains(SPAWN_LINE_W1),
        "the denial must list the spawn line of w1, got: {text}"
    );
    assert!(
        text.contains(RULE),
        "the denial must state the rule, got: {text}"
    );
    assert_eq!(
        unit_ids(token::admitted(&work, STAGE).unwrap()),
        vec![UNIT.to_owned()],
        "w1 must stay admitted after a refused spawn"
    );
    assert!(
        token::claimed(&work, STAGE).unwrap().is_empty(),
        "a refused spawn must claim nothing"
    );
}

#[test]
fn concurrent_claims_admit_one_spawn() {
    for round in 0..RACE_ROUNDS {
        let (_dir, work) = admitted_stage();
        let verdicts = race_for_w1(&work);
        assert_one_claim(round, &verdicts);
        assert_eq!(
            unit_ids(token::claimed(&work, STAGE).unwrap()),
            vec![UNIT.to_owned()],
            "round {round}: w1 must be claimed exactly once, verdicts: {verdicts:?}"
        );
        assert!(
            token::admitted(&work, STAGE).unwrap().is_empty(),
            "round {round}: w1 must not stay admitted after its claim"
        );
    }
}

#[test]
fn a_symlinked_queue_denies() {
    let (_dir, work) = admitted_stage();
    queue_behind_symlink(&work);
    let matching = decide(&work, STAGE, &spawn_call("w1: build the store"));
    assert_denied(&matching, "the matching spawn of w1");
    let other = decide(&work, STAGE, &spawn_call("w9: x"));
    assert_denied(&other, "a writer spawn of w9");
    assert_eq!(
        unit_ids(token::admitted(&work, STAGE).unwrap()),
        vec![UNIT.to_owned()],
        "w1 must stay admitted while the queue is unreadable"
    );
}

#[test]
fn a_stage_without_a_queue_passes() {
    let dir = tempdir().unwrap();
    let work = fs::canonicalize(dir.path()).unwrap();
    let verdict = decide(&work, STAGE, &spawn_call("w1: build the store"));
    assert_eq!(
        verdict,
        ClaimVerdict::Pass,
        "a stage without a queue must pass a typed writer spawn"
    );
    assert!(
        !work.join("units").exists(),
        "the guard must not create units/ for a stage without a queue"
    );
}
