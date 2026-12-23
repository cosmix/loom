//! Contracts of stage claude-units; written by its contract writer. This file runs the
//! installed spawn guard, with the built loom binary, in a stage that has a unit queue.

use super::helpers::{clear_relay_env, run_hook_process};
use chrono::Utc;
use loom::fs::permissions::constants::LOOM_HOOKS;
use loom::models::stage::units::Lane;
use loom::process::sandbox_probe::{process_tree_visible, skip_unless};
use loom::units::queue::{self, QueueEntry, UnitKind, UnitState};
use loom::units::token::{self, ClaimToken};
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::Barrier;
use std::thread;
use tempfile::TempDir;

const STAGE: &str = "test-stage";
const SESSION: &str = "test-session";
const UNIT: &str = "w1";
const AGENT: &str = "loom-software-developer";
const BRIEF: &str = "doc/plans/briefs/store/w1-store.md";
const RULE: &str =
    "Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents";

/// A stage directory and the installed hooks, all beneath one physical temp root.
struct Fixture {
    _temp: TempDir,
    root: PathBuf,
}

impl Fixture {
    /// Installed hooks and a stage bound to the session, with no unit queue.
    fn bare() -> Self {
        let temp = TempDir::new().expect("create temp dir");
        let root = temp.path().canonicalize().expect("canonical temp root");
        let fixture = Self { _temp: temp, root };
        fixture.install_hooks();
        fixture.write_stage();
        fixture.write_agent_def();
        fixture
    }

    /// `bare` plus a queue that holds `w1` and its admitted token.
    fn queued() -> Self {
        let fixture = Self::bare();
        let work = fixture.work();
        queue::update(&work, STAGE, |unit_queue| {
            unit_queue.units.push(queue_entry());
            Ok(())
        })
        .expect("write the unit queue");
        token::write(&work, STAGE, &claim_token()).expect("write the token of w1");
        fixture
    }

    fn work(&self) -> PathBuf {
        self.root.join(".loom/work")
    }

    fn install_hooks(&self) {
        for (name, content) in LOOM_HOOKS {
            let path = self.root.join("hooks").join(name);
            let parent = path.parent().expect("a hook path has a parent");
            fs::create_dir_all(parent).expect("create the hooks directory");
            fs::write(&path, content).unwrap_or_else(|e| panic!("write hook {name}: {e}"));
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("chmod hook");
        }
    }

    fn write_stage(&self) {
        let stages = self.work().join("stages");
        fs::create_dir_all(&stages).expect("create the stages directory");
        let stage = format!(
            "---\nid: {STAGE}\nname: Units\ndescription: Fixture\nstatus: executing\ndependencies: []\nparallel_group: null\nacceptance: []\nfiles: []\nplan_id: null\nworktree: {STAGE}\nsession: {SESSION}\nparent_stage: null\nchild_stages: []\ncreated_at: \"2026-09-14T10:00:00Z\"\nupdated_at: \"2026-09-14T10:00:00Z\"\ncompleted_at: null\nclose_reason: null\n---\n"
        );
        fs::write(stages.join(format!("01-{STAGE}.md")), stage).expect("write the stage file");
    }

    fn write_agent_def(&self) {
        let dir = self.root.join(".claude/agents");
        fs::create_dir_all(&dir).expect("create the agents directory");
        let content = format!("---\nname: {AGENT}\nmodel: haiku\n---\n\nBody.\n");
        fs::write(dir.join(format!("{AGENT}.md")), content).expect("write the agent definition");
    }

    /// An Agent call as the main agent's payload carries it.
    fn payload(&self, tool_input: Value) -> Value {
        json!({
            "tool_name": "Agent",
            "session_id": "claude-1",
            "transcript_path": self.root.join("claude-1.jsonl"),
            "tool_input": tool_input,
        })
    }

    /// The same call made by a subagent of the given type.
    fn payload_from(&self, caller: &str, tool_input: Value) -> Value {
        let mut payload = self.payload(tool_input);
        payload["agent_type"] = json!(caller);
        payload["agent_id"] = json!("a1");
        payload
    }

    /// Runs the installed guard on one payload, with the enforcement gate passing.
    fn guard(&self, payload: &Value) -> Output {
        let mut command = Command::new("bash");
        clear_relay_env(&mut command)
            .arg(self.root.join("hooks/spawn-guard.sh"))
            .current_dir(&self.root)
            .env_remove("LOOM_HOOK_DEBUG")
            .env_remove("COMMIT_FILTER_DEBUG")
            .env("HOME", &self.root)
            .env("TMPDIR", &self.root)
            .env("PATH", "/usr/bin:/bin")
            .env("LOOM_STAGE_ID", STAGE)
            .env("LOOM_SESSION_ID", SESSION)
            .env("LOOM_SESSION_TYPE", "stage")
            .env("LOOM_WORK_DIR", self.work())
            .env("LOOM_MAIN_AGENT_PID", std::process::id().to_string())
            .env("LOOM_BIN", env!("CARGO_BIN_EXE_loom"));
        run_hook_process(&mut command, payload.to_string().as_bytes())
    }

    fn assert_still_admitted(&self, after: &str) {
        let (admitted, claimed) = tokens(&self.work());
        assert_eq!(admitted, [UNIT], "w1 must still be admitted after {after}");
        assert!(claimed.is_empty(), "claimed after {after}: {claimed:?}");
    }

    fn assert_claimed(&self, after: &str) {
        let (admitted, claimed) = tokens(&self.work());
        assert_eq!(claimed, [UNIT], "w1 must be claimed once after {after}");
        assert!(admitted.is_empty(), "admitted after {after}: {admitted:?}");
    }
}

/// The unit ids of the admitted and of the claimed tokens.
fn tokens(work: &Path) -> (Vec<String>, Vec<String>) {
    let ids = |list: Vec<ClaimToken>| list.into_iter().map(|t| t.unit_id).collect();
    (
        ids(token::admitted(work, STAGE).expect("list admitted tokens")),
        ids(token::claimed(work, STAGE).expect("list claimed tokens")),
    )
}

fn head() -> String {
    token::prompt_head(STAGE, UNIT, 1, BRIEF)
}

fn queue_entry() -> QueueEntry {
    QueueEntry {
        id: UNIT.to_owned(),
        kind: UnitKind::Implement,
        lane: Lane::Haiku,
        agent_type: Some(AGENT.to_owned()),
        model: Some("haiku".to_owned()),
        effort: Some("high".to_owned()),
        brief: BRIEF.to_owned(),
        plan_brief: BRIEF.to_owned(),
        after: Vec::new(),
        owns: vec!["src/store.py".to_owned()],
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

fn claim_token() -> ClaimToken {
    ClaimToken {
        unit_id: UNIT.to_owned(),
        attempt: 1,
        kind: UnitKind::Implement,
        agent_type: AGENT.to_owned(),
        model: Some("haiku".to_owned()),
        effort: Some("high".to_owned()),
        prompt_head: head(),
        scope: None,
        admitted_at: Utc::now(),
    }
}

/// The tool input that names w1 exactly, under the given description.
fn unit_call(description: &str) -> Value {
    json!({
        "subagent_type": AGENT,
        "model": "haiku",
        "effort": "high",
        "description": description,
        "prompt": format!("{}\n\nDo the work.", head()),
    })
}

fn matching_call() -> Value {
    unit_call("w1: build the store")
}

fn explore_call() -> Value {
    json!({
        "subagent_type": "Explore",
        "model": "haiku",
        "description": "find the parser",
        "prompt": "Find the parser.",
    })
}

fn report(output: &Output) -> String {
    format!(
        "exit {:?}\nstdout: {}\nstderr: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn assert_exit(output: &Output, code: i32, case: &str) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "{case}: expected exit {code}\n{}",
        report(output)
    );
}

fn assert_stderr_holds(output: &Output, text: &str, case: &str) {
    assert!(
        String::from_utf8_lossy(&output.stderr).contains(text),
        "{case}: stderr does not hold `{text}`\n{}",
        report(output)
    );
}

fn skip_without_process_tree(test: &str) -> bool {
    skip_unless(
        process_tree_visible(),
        &format!("hooks_spawn_guard_units_contract_tests::{test}"),
        "the enforcement gate needs a visible process tree",
    )
}

#[test]
fn the_installed_guard_denies_an_unnamed_spawn() {
    if skip_without_process_tree("the_installed_guard_denies_an_unnamed_spawn") {
        return;
    }
    let fixture = Fixture::queued();
    let spawn_line = format!(
        "- w1: subagent_type \"loom-software-developer\", model \"haiku\", effort \"high\", description \"w1: <a few words>\", prompt first line \"{}\"",
        head()
    );

    let denied = fixture.guard(&fixture.payload(unit_call("w9: x")));
    assert_exit(&denied, 2, "a spawn of w9, which the queue does not name");
    assert_stderr_holds(&denied, &spawn_line, "the denial of w9");
    assert_stderr_holds(&denied, RULE, "the denial of w9");
    fixture.assert_still_admitted("the denial of w9");

    let allowed = fixture.guard(&fixture.payload(matching_call()));
    assert_exit(&allowed, 0, "the matching spawn of w1");
    fixture.assert_claimed("the matching spawn of w1");
}

#[test]
fn two_guard_processes_claim_one_unit() {
    if skip_without_process_tree("two_guard_processes_claim_one_unit") {
        return;
    }
    let fixture = Fixture::queued();
    let payload = fixture.payload(matching_call());
    let barrier = Barrier::new(2);
    let run = || {
        barrier.wait();
        fixture.guard(&payload)
    };

    let outputs = thread::scope(|scope| {
        let first = scope.spawn(run);
        let second = scope.spawn(run);
        [
            first.join().expect("first guard thread"),
            second.join().expect("second guard thread"),
        ]
    });

    let mut codes: Vec<Option<i32>> = outputs.iter().map(|o| o.status.code()).collect();
    codes.sort();
    assert_eq!(
        codes,
        [Some(0), Some(2)],
        "exactly one of two matching spawns may pass\nfirst: {}\nsecond: {}",
        report(&outputs[0]),
        report(&outputs[1])
    );
    fixture.assert_claimed("two concurrent spawns");
}

/// Every payload a worker can send for w1's matching call, each with its name.
fn worker_spawns(fixture: &Fixture) -> Vec<(&'static str, Value)> {
    let mut spawns: Vec<(&'static str, Value)> = [
        "loom-software-developer",
        "loom-software-engineer",
        "loom-senior-software-engineer",
        "loom-code-reviewer",
    ]
    .into_iter()
    .map(|caller| (caller, fixture.payload_from(caller, matching_call())))
    .collect();

    let mut by_transcript = fixture.payload(matching_call());
    by_transcript["transcript_path"] =
        json!(fixture.root.join("claude-1/subagents/agent-a1.jsonl"));
    spawns.push(("a subagent transcript with no agent type", by_transcript));
    spawns
}

/// The stage has a queue: workers are refused, Explore and a lead engineer pass.
fn assert_queued_stage_judges_the_caller() {
    let fixture = Fixture::queued();
    for (caller, payload) in worker_spawns(&fixture) {
        let refused = fixture.guard(&payload);
        assert_exit(&refused, 2, caller);
        assert_stderr_holds(&refused, RULE, caller);
        fixture.assert_still_admitted(caller);
    }

    let explore = fixture.guard(&fixture.payload_from(AGENT, explore_call()));
    assert_exit(&explore, 0, "a worker asking for Explore");

    let lead = fixture.guard(&fixture.payload_from("loom-lead-engineer", matching_call()));
    assert_exit(&lead, 0, "a lead engineer's spawn");
    fixture.assert_still_admitted("a lead engineer's spawn, which asks for no claim");
}

#[test]
fn a_workers_spawn_is_refused_and_a_leads_passes() {
    if skip_without_process_tree("a_workers_spawn_is_refused_and_a_leads_passes") {
        return;
    }
    assert_queued_stage_judges_the_caller();

    let bare = Fixture::bare();
    assert!(
        !bare.work().join("units").exists(),
        "the fixture without a queue must hold no units directory"
    );
    let unchanged = bare.guard(&bare.payload_from(AGENT, matching_call()));
    assert_exit(
        &unchanged,
        0,
        "a worker's spawn in a stage with no queue file",
    );
}
