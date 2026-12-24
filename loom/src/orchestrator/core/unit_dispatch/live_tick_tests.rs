//! The merged tick over the real ports and files: queue, admission file, claim
//! tokens, native records, review store and statistics archive. Scripted are the
//! installed provider programs, the provider at the far end of a native worker's
//! stream, and the stage session.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};

use anyhow::Result;
use chrono::{DateTime, Utc};
use serde_json::{json, Value};
use tempfile::TempDir;

use super::live_ports::LivePorts;
use super::ports::{ClaudeWorker, NativeStart, SubmitAnswer, UnitPorts};
use super::{fill_queue, Orchestrator, OrchestratorConfig};
use crate::commands::hook::unit_claim::{decide, ClaimVerdict};
use crate::fs::session_files::load_session_exact;
use crate::fs::stage_store::{load_stage, update_stage};
use crate::host_verify::test_jobs::{TestRequest, TestResult};
use crate::host_verify::tests_complete_support::{Fixture, SESSION, STAGE};
use crate::models::stage::units::{Lane, UnitSpec};
use crate::models::stage::{AcceptanceCriterion, Implementer, Implementers, Stage, StageType};
use crate::native_worker::admission::AdmissionOutcome;
use crate::native_worker::boundary::Quiescence;
use crate::native_worker::index;
use crate::native_worker::model::{CancelRequest, NativeEvent, NativeUnitState, Outcome};
use crate::native_worker::protocol::wire::SandboxMode;
use crate::native_worker::store::{invocation_dir, read_events};
use crate::native_worker::supervisor::{run_session, settle};
use crate::plan::ExecutionGraph;
use crate::plan_stats::waits::{figure_line, project_of_workspace};
use crate::plan_stats::{finish_plan, Published};
use crate::quota::{ProviderQuota, QuotaSnapshot};
use crate::units::admission::{self, AdmissionState, Ceilings, ProviderAdmission, TickFacts};
use crate::units::bind::BindReport;
use crate::units::place::{PlaceView, Placement, ProviderView};
use crate::units::queue::{self, QueueEntry, UnitKind, UnitQueue, UnitState, Verdict, Worker};
use crate::units::throttle::ClaudeRead;
use crate::units::token::{self, ClaimToken};
use crate::units::waits::{self, ProviderWaits, Waits};
use crate::user_config::{redirect_user_config, UserConfigRedirect};

// The harness is declared privately by each test module that uses it; this copy
// uses only the scripted peers and the clock.
#[allow(clippy::duplicate_mod, dead_code)]
#[path = "../../../native_worker/testkit/mod.rs"]
mod testkit;

use testkit::peer::{acp_chunk, line, AcpPrompt, SESSION as ACP_SESSION};
use testkit::{End, ScriptedPeer, SteppingClock, THREAD};

/// The `plan_id` the fixture's `config.toml` names.
const PLAN: &str = "host";
/// The Claude session that spawns the workers.
const PARENT: &str = "parent-a";
/// Ticks the review entries have to drain the queue in.
const REVIEW_TICKS: usize = 6;

/// The daemon's own ports with the lane verdicts scripted: without that the
/// result depends on whether the machine has Codex or agy installed.
struct TestLanes {
    live: LivePorts,
    /// (codex available, agy available).
    lanes: (bool, bool),
}

/// Methods of `UnitPorts` that call the same method of `self.live`.
macro_rules! delegate {
    ($(fn $name:ident($($arg:ident: $kind:ty),*) $(-> $answer:ty)?;)*) => {
        $(fn $name(&self, $($arg: $kind),*) $(-> $answer)? {
            self.live.$name($($arg),*)
        })*
    };
}

impl UnitPorts for TestLanes {
    fn lanes_available(&self) -> (bool, bool) {
        self.lanes
    }

    delegate! {
        fn held_units(work_dir: &Path, stage_id: &str) -> Result<HashSet<String>>;
        fn effective_units(work_dir: &Path, stage: &Stage) -> Result<Vec<UnitSpec>>;
        fn bind_starts(
            work_dir: &Path,
            stage_id: &str,
            session_id: &str,
            queue: &UnitQueue,
            now: DateTime<Utc>
        ) -> Result<BindReport>;
        fn apply_report(queue: &mut UnitQueue, report: &BindReport);
        fn give_back(work_dir: &Path, stage_id: &str, unit_id: &str) -> Result<bool>;
        fn claimed_at(
            work_dir: &Path,
            stage_id: &str,
            unit_id: &str
        ) -> Result<Option<DateTime<Utc>>>;
        fn claude_worker(
            work_dir: &Path,
            stage_id: &str,
            session_id: &str,
            agent_id: &str
        ) -> Option<ClaudeWorker>;
        fn claude_rows(worker: &ClaudeWorker, agent_id: &str, offset: u64) -> Result<ClaudeRead>;
        fn native_unit(
            work_dir: &Path,
            stage_id: &str,
            invocation_id: &str
        ) -> Result<Option<(NativeUnitState, Option<CancelRequest>)>>;
        fn report_tail(
            work_dir: &Path,
            stage_id: &str,
            session_id: &str,
            entry: &QueueEntry
        ) -> Option<String>;
        fn native_since(
            work_dir: &Path,
            stage_id: &str,
            unit_id: &str,
            since: DateTime<Utc>
        ) -> Result<Option<String>>;
        fn submit_test(work_dir: &Path, job_id: &str, request: TestRequest) -> Result<SubmitAnswer>;
        fn load_test(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<TestResult>>;
        fn test_log_tail(
            work_dir: &Path,
            stage_id: &str,
            job_id: &str,
            result: &TestResult,
            limit: usize
        ) -> Result<String>;
        fn test_streams(
            work_dir: &Path,
            stage_id: &str,
            job_id: &str
        ) -> Result<Option<(String, String)>>;
        fn due_files(work_dir: &Path, stage: &Stage) -> Result<Vec<String>>;
        fn family_record(
            work_dir: &Path,
            stage: &Stage,
            entry: &QueueEntry,
            changed: &[String]
        ) -> Option<String>;
        fn changed_paths(work_dir: &Path, stage: &Stage) -> Result<Vec<String>>;
        fn admit_unit(
            work_dir: &Path,
            stage: &Stage,
            unit: &NativeStart
        ) -> Result<AdmissionOutcome, String>;
        fn contract_writer_out(work_dir: &Path, stage: &Stage) -> bool;
        fn quota(work_dir: &Path) -> QuotaSnapshot;
        fn provider_view(
            reading: Option<&ProviderQuota>,
            now: i64,
            shift_percent: f64,
            lane_available: bool,
            count: usize,
            state: &ProviderAdmission
        ) -> ProviderView;
        fn place(entry: &QueueEntry, licensed: &Implementers, view: &PlaceView) -> Placement;
        fn fresh_admission(ceilings: &Ceilings) -> AdmissionState;
        fn apply_ceilings(state: &AdmissionState, ceilings: &Ceilings) -> AdmissionState;
        fn apply_tick(state: &AdmissionState, facts: &TickFacts) -> AdmissionState;
    }
}

/// An executing stage with a filled queue, and a loom home of its own.
struct Live {
    fixture: Fixture,
    _redirect: UserConfigRedirect,
    home: TempDir,
}

fn live_fixture(providers: Vec<Implementer>, units: Vec<UnitSpec>) -> Live {
    let fixture = Fixture::new(StageType::Standard, 2);
    let home = TempDir::new().expect("loom home");
    let redirect = redirect_user_config(home.path().join("config.toml"));
    for unit in &units {
        fs::write(fixture.worktree.join(&unit.brief), "Write the file.\n").expect("write a brief");
    }
    update_stage(STAGE, &fixture.work_dir, |stage| {
        stage.implementers = Implementers::new(providers);
        stage.unit_record.units = units;
        stage.description = Some("Write the rows".to_string());
        stage.acceptance = vec![AcceptanceCriterion::Simple("true".to_string())];
        Ok(())
    })
    .expect("save the stage's units");
    let stage = load_stage(STAGE, &fixture.work_dir).expect("load the stage");
    assert!(fill_queue(&fixture.work_dir, &stage).expect("fill the queue"));
    Live {
        fixture,
        _redirect: redirect,
        home,
    }
}

fn unit(id: &str, lane: Lane, owns: &str) -> UnitSpec {
    UnitSpec {
        id: id.to_string(),
        owns: vec![owns.to_string()],
        creates: Vec::new(),
        changes: Vec::new(),
        brief: format!("{id}.md"),
        after: Vec::new(),
        lane,
        effort: None,
        facts: Default::default(),
        check: Vec::new(),
        why: String::new(),
    }
}

/// A daemon that adopted the stage's session. A restart is a second call.
fn daemon(fixture: &Fixture) -> Orchestrator {
    let config = OrchestratorConfig {
        work_dir: fixture.work_dir.clone(),
        repo_root: fixture.repo.clone(),
        plan_id: Some(PLAN.to_string()),
        enable_skill_routing: false,
        ..Default::default()
    };
    let graph = ExecutionGraph::build(Vec::new()).expect("an empty graph");
    let mut daemon = Orchestrator::new(config, graph).expect("an orchestrator");
    let session = load_session_exact(&fixture.work_dir, SESSION)
        .expect("load the session")
        .expect("the session record");
    daemon.active_sessions.insert(STAGE.to_string(), session);
    daemon
}

impl Live {
    fn work(&self) -> &Path {
        &self.fixture.work_dir
    }

    fn tick(&self, daemon: &mut Orchestrator, lanes: (bool, bool)) {
        let live = LivePorts::new(self.work());
        daemon.tick_with(&TestLanes { live, lanes });
    }

    /// The queue file's entries.
    fn entries(&self) -> Vec<QueueEntry> {
        let queue = queue::load(self.work(), STAGE).expect("read the queue");
        queue.expect("the queue file").units
    }

    /// The record directory of the entry's native worker; the entry must be started.
    fn record_of(&self, entry: &QueueEntry) -> PathBuf {
        assert_eq!(entry.state, UnitState::Started, "{entry:?}");
        let Some(Worker::Native { invocation_id }) = &entry.worker else {
            panic!("no native worker: {entry:?}");
        };
        invocation_dir(self.work(), STAGE, invocation_id)
    }

    fn records(&self) -> usize {
        let records = index::stage_units(self.work(), STAGE);
        let read: Vec<_> = records.into_iter().map(|r| r.expect("a record")).collect();
        read.len()
    }

    fn admission(&self) -> AdmissionState {
        let state = admission::load(self.work()).expect("read admission.json");
        state.expect("admission.json")
    }

    /// Finishes the plan and reads the archived record from its file.
    fn finish(&self) -> (PathBuf, Value) {
        let path = match finish_plan(self.work()).expect("finish the plan") {
            Published::Written(path) => path,
            Published::AlreadyPublished(path) => panic!("{} already existed", path.display()),
        };
        let bytes = fs::read(&path).expect("read the archive");
        let record = serde_json::from_slice(&bytes).expect("the archive is JSON");
        (path, record)
    }
}

/// What a Claude worker leaves behind, written as the hooks and Claude Code do.
impl Live {
    fn queue(&self) -> UnitQueue {
        let queue = queue::load(self.work(), STAGE).expect("read the queue");
        queue.expect("the queue file")
    }

    fn offered(&self) -> Vec<ClaimToken> {
        token::admitted(self.work(), STAGE).expect("read the tokens")
    }

    fn transcript(&self, agent: &str) -> PathBuf {
        let project = self.work().join("claude-project").join(PARENT);
        project
            .join("subagents")
            .join(format!("agent-{agent}.jsonl"))
    }

    /// The Agent call the token names, through the spawn guard, then the start
    /// hook's row and the transcript's first rows.
    fn spawn_claude(&self, token: &ClaimToken, agent: &str) {
        let mut input = json!({
            "subagent_type": token.agent_type,
            "description": format!("{}: do the unit", token.unit_id),
            "prompt": format!("{}\nDo the unit.", token.prompt_head),
        });
        for (key, value) in [("model", &token.model), ("effort", &token.effort)] {
            if let Some(value) = value {
                input[key] = json!(value);
            }
        }
        let payload = json!({ "tool_input": input });
        let unit_id = token.unit_id.clone();
        let verdict = decide(self.work(), STAGE, &payload);
        assert_eq!(verdict, ClaimVerdict::Allow { unit_id });
        let again = decide(self.work(), STAGE, &payload);
        assert!(
            matches!(&again, ClaimVerdict::Deny(why) if why.contains("is not admitted")),
            "{again:?}"
        );
        self.write_start(&token.agent_type, agent, &token.prompt_head);
    }

    fn write_start(&self, agent_type: &str, agent: &str, head: &str) {
        let transcript = self.transcript(agent);
        fs::create_dir_all(transcript.parent().expect("a parent")).expect("transcript dir");
        let content = format!("{head}\nDo the unit.");
        let prompt = json!({"type": "user", "message": {"role": "user", "content": content}});
        append(&transcript, &prompt);
        let dir = self.work().join("subagents").join(STAGE);
        fs::create_dir_all(&dir).expect("ledger dir");
        let row = json!({
            "agent_id": agent,
            "agent_type": agent_type,
            "stage_id": STAGE,
            "parent_session_id": PARENT,
            "loom_session_id": SESSION,
            // Whole seconds, as the start hook writes them.
            "ts": Utc::now().format("%Y-%m-%dT%H:%M:%S.000Z").to_string(),
            "worker_transcript_path": transcript,
        });
        append(&dir.join("starts.jsonl"), &row);
    }

    fn hand_back(&self, agent: &str) {
        let row = json!({
            "type": "assistant",
            "message": {"content": [{
                "type": "tool_use",
                "id": "call-1",
                "name": "SubagentHandback",
                "input": {"message": "done"},
            }]},
        });
        append(&self.transcript(agent), &row);
    }

    /// Spawns the offered unit and ticks until the daemon has bound its worker.
    fn start_claude(&self, daemon: &mut Orchestrator, token: &ClaimToken) -> String {
        let agent = format!("a-{}", token.unit_id);
        self.spawn_claude(token, &agent);
        self.tick(daemon, (false, false));
        let entries = self.entries();
        let entry = entries.iter().find(|entry| entry.id == token.unit_id);
        let entry = entry.expect("the token's entry");
        assert_eq!(entry.state, UnitState::Started, "{entry:?}");
        let agent_id = agent.clone();
        assert_eq!(entry.worker, Some(Worker::Claude { agent_id }));
        agent
    }

    /// Runs every review the daemon offers until the queue drains; gives each
    /// review's id and scope.
    fn drain_reviews(&self, daemon: &mut Orchestrator) -> Vec<(String, Option<Vec<String>>)> {
        let mut reviewed = Vec::new();
        for _ in 0..REVIEW_TICKS {
            if self.queue().drained_at.is_some() {
                return reviewed;
            }
            for token in self.offered() {
                assert_eq!(token.kind, UnitKind::Review, "{token:?}");
                let agent = self.start_claude(daemon, &token);
                self.hand_back(&agent);
                reviewed.push((token.unit_id, token.scope));
            }
            self.tick(daemon, (false, false));
        }
        panic!("the queue did not drain: {:#?}", self.entries());
    }
}

fn append(path: &Path, row: &Value) {
    let file = OpenOptions::new().create(true).append(true).open(path);
    writeln!(file.expect("open for append"), "{row}").expect("append a row");
}

/// The supervisor's own loop over the record; it appends no terminal event.
fn run_worker(dir: &Path, mut peer: ScriptedPeer) -> (Outcome, String) {
    let clock = SteppingClock::new(&[]);
    run_session(dir, &mut peer, &clock, SandboxMode::WorkspaceWrite).expect("run the session")
}

#[test]
#[serial_test::serial]
fn an_unavailable_lane_shifts_once_into_the_archive_and_the_figure() {
    let units = vec![unit("w1", Lane::CodexTerra, "src/a.txt")];
    let live = live_fixture(vec![Implementer::Codex], units);
    let lanes = (false, true);
    let mut first = daemon(&live.fixture);
    live.tick(&mut first, lanes);

    let entries = live.entries();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].state, UnitState::Admitted);
    assert_eq!(entries[0].lane, Lane::Haiku);
    let agent_type = entries[0].agent_type.as_deref();
    assert_eq!(agent_type, Some("loom-software-developer"));
    let tokens = token::admitted(live.work(), STAGE).expect("read the tokens");
    let offered: Vec<_> = tokens.iter().map(|t| (&*t.unit_id, t.attempt)).collect();
    assert_eq!(offered, [("w1", 1)]);
    assert_eq!(live.records(), 0);

    live.tick(&mut first, lanes);
    drop(first);
    live.tick(&mut daemon(&live.fixture), lanes);
    let expected = Waits {
        plan_id: PLAN.to_string(),
        codex: ProviderWaits {
            shifted_unavailable: 1,
            ..Default::default()
        },
        ..Default::default()
    };
    let noted = waits::load(live.work(), PLAN).expect("read waits.json");
    assert_eq!(noted, expected);

    let (path, record) = live.finish();
    assert_eq!(record["waits"]["codex"]["shifted_unavailable"], 1);
    let retried = finish_plan(live.work()).expect("finish again");
    assert_eq!(retried, Published::AlreadyPublished(path));
    let project = project_of_workspace(live.work()).expect("the project's name");
    let line = figure_line("ceilings.shift_percent", live.home.path(), Some(&project));
    let expected = "units shifted (runs: 1): 1 from codex for an unavailable lane";
    assert_eq!(line.as_deref(), Some(expected));
}

/// A Codex peer that reports one rate limit it retries by itself, then closes.
fn retrying_codex() -> ScriptedPeer {
    let error = line(&json!({
        "method": "error",
        "params": {
            "threadId": THREAD,
            "error": { "message": "Rate limit reached; retrying in 2s" },
            "willRetry": true,
        },
    }));
    ScriptedPeer::through_turn_start(vec![error], End::Close)
}

#[test]
#[serial_test::serial]
fn a_running_codex_retry_cuts_admission_once_across_a_restart() {
    let units = ["w1", "w2", "w3", "w4"]
        .map(|id| unit(id, Lane::CodexTerra, &format!("src/{id}.txt")))
        .to_vec();
    let live = live_fixture(vec![Implementer::Codex], units);
    let lanes = (true, true);
    let mut first = daemon(&live.fixture);
    live.tick(&mut first, lanes);
    let dirs: Vec<_> = live.entries().iter().map(|e| live.record_of(e)).collect();
    assert_eq!((dirs.len(), live.records()), (4, 4));
    let fresh = live.admission();
    for provider in [&fresh.claude, &fresh.codex, &fresh.agy] {
        assert_eq!(provider.limit, None);
    }

    run_worker(&dirs[0], retrying_codex());
    let events = read_events(&dirs[0]).expect("read the journal");
    let marks: Vec<_> = events
        .iter()
        .map(|record| &record.event)
        .filter(|e| {
            matches!(
                e,
                NativeEvent::Throttled { .. } | NativeEvent::Terminal { .. }
            )
        })
        .collect();
    assert_eq!(marks, [&NativeEvent::Throttled { will_retry: true }]);

    live.tick(&mut first, lanes);
    let cut = live.admission();
    assert_eq!((cut.codex.limit, cut.codex.cut_from), (Some(2), Some(4)));
    assert_eq!((cut.claude.limit, cut.agy.limit), (None, None));
    let after: Vec<_> = live.entries().iter().map(|e| live.record_of(e)).collect();
    assert_eq!(after, dirs, "the four workers still run");

    drop(first);
    live.tick(&mut daemon(&live.fixture), lanes);
    assert_eq!(live.admission().codex, cut.codex);
}

/// A `subagent_update` of the worker's own session.
// constructed from the ACP draft; not observed
fn child_update(state: Value) -> Vec<u8> {
    line(&json!({
        "jsonrpc": "2.0",
        "method": "session/update",
        "params": {
            "sessionId": ACP_SESSION,
            "update": {
                "sessionUpdate": "subagent_update",
                "sessionId": "sess-child-1",
                "title": "Count the rows",
                "state": state,
            },
        },
    }))
}

/// An agy peer whose one prompt starts a child and sees it end; the answer's
/// usage is the worker's own, and no frame carries figures of the child.
fn agy_with_a_child() -> ScriptedPeer {
    let updates = vec![
        // constructed from the ACP draft; not observed
        child_update(json!({ "state": "running" })),
        acp_chunk("The rows are counted."),
        // constructed from the ACP draft; not observed
        child_update(json!({ "state": "idle", "stopReason": "end_turn" })),
    ];
    let prompt = AcpPrompt {
        updates,
        stop_reason: "end_turn",
    };
    ScriptedPeer::acp(vec![prompt], End::Silent)
}

#[test]
#[serial_test::serial]
fn a_childs_work_reaches_the_review_brief_and_the_statistics() {
    let units = vec![unit("w1", Lane::AgyHelium, "src/a.txt")];
    let live = live_fixture(vec![Implementer::Agy], units);
    let lanes = (true, true);
    let mut daemon = daemon(&live.fixture);
    live.tick(&mut daemon, lanes);
    let dir = live.record_of(&live.entries()[0]);

    let src = live.fixture.worktree.join("src");
    fs::create_dir_all(&src).expect("create src");
    fs::write(src.join("a.txt"), "3 rows\n").expect("write the unit's file");
    let (outcome, reason) = run_worker(&dir, agy_with_a_child());
    assert_eq!(outcome, Outcome::Succeeded, "{reason}");
    settle(&dir, outcome, &reason, Quiescence::Released).expect("settle the worker");

    // The unscoped review names no scope; the unit's own review names its files.
    let scoped = |entry: &QueueEntry| entry.kind == UnitKind::Review && entry.scope.is_some();
    let review = (0..3).find_map(|_| {
        live.tick(&mut daemon, lanes);
        live.entries().into_iter().find(scoped)
    });
    let review = review.expect("a review entry of the unit within three ticks");
    assert_eq!(review.scope, Some(vec!["src/a.txt".to_string()]));
    let brief = fs::read_to_string(&review.brief).expect("read the review's brief");
    let (_, family) = brief
        .split_once("## Subagents of this unit")
        .expect("the brief holds the family section");
    for text in ["Count the rows", "src/a.txt"] {
        assert!(family.contains(text), "no {text:?} in {brief}");
    }

    let (_, record) = live.finish();
    assert_eq!(record["native_children_unreported"], 1);
}

#[test]
#[serial_test::serial]
fn a_claude_unit_runs_from_fill_to_drain() {
    let units = vec![unit("w1", Lane::Haiku, "src/a.txt")];
    let live = live_fixture(vec![Implementer::Claude], units);
    let mut daemon = daemon(&live.fixture);
    live.tick(&mut daemon, (false, false));

    assert_eq!(live.entries()[0].state, UnitState::Admitted);
    let tokens = live.offered();
    let offered: Vec<_> = tokens.iter().map(|t| (&*t.unit_id, t.attempt)).collect();
    assert_eq!(offered, [("w1", 1)]);
    let agent = live.start_claude(&mut daemon, &tokens[0]);

    let source = live.fixture.worktree.join("src");
    fs::create_dir_all(&source).expect("create src");
    fs::write(source.join("a.txt"), "rows\n").expect("write the unit's file");
    live.hand_back(&agent);
    live.tick(&mut daemon, (false, false));
    let entries = live.entries();
    assert_eq!(entries[0].verdict, Some(Verdict::Passed), "{entries:#?}");

    let reviewed = live.drain_reviews(&mut daemon);
    let scoped = Some(vec!["src/a.txt".to_string()]);
    let expected = [
        ("review-1".to_string(), scoped),
        ("review-final".to_string(), None),
    ];
    assert_eq!(reviewed, expected, "{:#?}", live.entries());
    assert_eq!(live.records(), 0);
}
