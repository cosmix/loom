use std::cell::RefCell;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};
use chrono::{DateTime, Duration, TimeZone, Utc};
use tempfile::TempDir;

use super::super::fake_ports::{native_state, FakePorts};
use super::super::ports::{ClaudeWorker, NativeStart, SubmitAnswer, UnitPorts};
use super::super::{placeable, StagePassReport, UnitTickState};
use super::place_pass;
use crate::fs::stage_store::{create_stage, update_stage};
use crate::host_verify::test_jobs::{TestRequest, TestResult};
use crate::models::session::Session;
use crate::models::stage::units::{Lane, UnitFacts, UnitSpec};
use crate::models::stage::{Implementer, Implementers, Stage, StageStatus};
use crate::native_worker::admission::AdmissionOutcome;
use crate::native_worker::model::{CancelRequest, NativeChild, NativeUnitState, Ownership, Phase};
use crate::orchestrator::core::{Orchestrator, OrchestratorConfig};
use crate::plan::ExecutionGraph;
use crate::quota::QuotaSnapshot;
use crate::units::admission::{self, AdmissionState, Ceilings, ProviderAdmission, TickFacts};
use crate::units::bind::BindReport;
use crate::units::decide::fill::entry_for;
use crate::units::place::{PlaceView, Placement, ProviderView};
use crate::units::queue::{
    self, AttemptEnd, AttemptRecord, QueueEntry, StartRefusal, UnitQueue, UnitState, Verdict,
    Worker,
};
use crate::units::throttle::{ClaudeRead, ThrottleSignal, ThrottleSource};
use crate::units::token::{self, ClaimToken};
use crate::units::waits::{self, ShiftReason, WaitReason, WaitTotal, Waits};

const STAGE: &str = "orders-api";
const SESSION: &str = "session-1";
const PLAN: &str = "plan-a";

fn at(secs: i64) -> DateTime<Utc> {
    let start = Utc.with_ymd_and_hms(2026, 5, 6, 7, 0, 0);
    start.single().unwrap() + Duration::seconds(secs)
}

fn entry(id: &str, lane: Lane) -> QueueEntry {
    entry_for(&UnitSpec {
        id: id.to_string(),
        owns: vec![format!("src/{id}")],
        creates: Vec::new(),
        changes: Vec::new(),
        brief: format!("briefs/{id}.md"),
        after: Vec::new(),
        lane,
        facts: UnitFacts::default(),
        check: Vec::new(),
        why: String::new(),
    })
}

fn numbered(count: usize, lane: Lane) -> Vec<QueueEntry> {
    (1..=count).map(|n| entry(&format!("u{n}"), lane)).collect()
}

fn started(entry: QueueEntry, worker: Worker) -> QueueEntry {
    QueueEntry {
        state: UnitState::Started,
        started_at: Some(at(-60)),
        worker: Some(worker),
        ..entry
    }
}

fn native(invocation_id: &str) -> Worker {
    Worker::Native {
        invocation_id: invocation_id.to_string(),
    }
}

/// `<tmp>/repo/.loom/work` with the executing stage `STAGE`.
struct Fx {
    _tmp: TempDir,
    repo: PathBuf,
    work: PathBuf,
    stages: Vec<(Stage, String)>,
    state: UnitTickState,
}

impl Fx {
    fn new(entries: Vec<QueueEntry>) -> Self {
        let tmp = TempDir::new().unwrap();
        let repo = tmp.path().canonicalize().unwrap().join("repo");
        let work = repo.join(".loom").join("work");
        fs::create_dir_all(&work).unwrap();
        let mut fx = Self {
            _tmp: tmp,
            repo,
            work,
            stages: Vec::new(),
            state: UnitTickState::default(),
        };
        let stage = fx.add_stage(STAGE, StageStatus::Executing, entries);
        fx.stages.push((stage, SESSION.to_string()));
        fx
    }

    /// A stage record, its worktree with every entry's brief, and its queue.
    fn add_stage(&self, id: &str, status: StageStatus, entries: Vec<QueueEntry>) -> Stage {
        let mut stage = Stage::new(id.to_string(), None);
        stage.id = id.to_string();
        stage.status = status;
        stage.session = Some(SESSION.to_string());
        stage.worktree = Some(id.to_string());
        stage.implementers = Implementers::new(vec![
            Implementer::Claude,
            Implementer::Codex,
            Implementer::Agy,
        ]);
        create_stage(&stage, &self.work).unwrap();
        let briefs = self.repo.join(".worktrees").join(id);
        fs::create_dir_all(briefs.join("briefs")).unwrap();
        for entry in &entries {
            fs::write(briefs.join(&entry.plan_brief), &entry.id).unwrap();
        }
        queue::update(&self.work, id, |queue| {
            queue.units = entries;
            Ok(())
        })
        .unwrap();
        stage
    }

    fn place(&mut self, ports: &dyn UnitPorts, secs: i64) {
        self.place_after(ports, &[], secs);
    }

    fn place_after(&mut self, ports: &dyn UnitPorts, reports: &[StagePassReport], secs: i64) {
        let (work, repo) = (&self.work, &self.repo);
        let (state, stages) = (&mut self.state, &self.stages);
        place_pass(ports, state, work, repo, PLAN, stages, reports, at(secs)).unwrap();
    }

    fn edit(&self, id: &str, change: impl FnOnce(&mut QueueEntry)) {
        queue::update(&self.work, STAGE, |queue| {
            change(queue.units.iter_mut().find(|e| e.id == id).unwrap());
            Ok(())
        })
        .unwrap();
    }

    fn get(&self, id: &str) -> QueueEntry {
        self.get_in(STAGE, id)
    }

    fn get_in(&self, stage_id: &str, id: &str) -> QueueEntry {
        let queue = queue::load(&self.work, stage_id).unwrap().unwrap();
        queue.units.into_iter().find(|e| e.id == id).unwrap()
    }

    fn tokens(&self) -> Vec<ClaimToken> {
        token::admitted(&self.work, STAGE).unwrap()
    }

    fn waits(&self) -> Waits {
        waits::load(&self.work, PLAN).unwrap()
    }

    /// Claims a token as the spawn guard does.
    fn claim(&self, id: &str) {
        let claimed = token::claimed_dir(&self.work, STAGE).unwrap();
        fs::create_dir_all(&claimed).unwrap();
        let name = format!("{id}.json");
        let admitted = token::admitted_dir(&self.work, STAGE).unwrap();
        fs::rename(admitted.join(&name), claimed.join(&name)).unwrap();
    }
}

fn admitted_ids(ports: &FakePorts) -> Vec<String> {
    let admitted = ports.admitted.borrow();
    admitted.iter().map(|start| start.unit_id.clone()).collect()
}

#[test]
fn twelve_independent_units_start_on_the_first_tick() {
    let mut fx = Fx::new(numbered(12, Lane::Haiku));
    fx.place(&FakePorts::default(), 0);
    let tokens = fx.tokens();
    assert_eq!(tokens.len(), 12);
    for token in tokens {
        let entry = fx.get(&token.unit_id);
        assert_eq!(entry.state, UnitState::Admitted, "{}", entry.id);
        assert_eq!(entry.started_at, None, "{}", entry.id);
        assert_eq!(Some(&token.agent_type), entry.agent_type.as_ref());
        assert_eq!(token.model.as_deref(), Some("haiku"));
        assert_eq!(token.admitted_at, at(0));
        let head = token::prompt_head(STAGE, &entry.id, 1, &entry.brief);
        assert_eq!(token.prompt_head, head);
    }
}

#[test]
fn with_six_codex_workers_set_the_seventh_waits_and_its_wait_is_recorded() {
    let mut fx = Fx::new(numbered(7, Lane::CodexTerra));
    let ports = FakePorts::default();
    fx.state.limits.ceilings.codex = Some(6);
    fx.place(&ports, 0);
    assert_eq!(ports.admitted.borrow().len(), 6);
    let seventh = fx.get("u7");
    assert_eq!(seventh.state, UnitState::Waiting);
    assert_eq!(seventh.ready_since, Some(at(0)));

    fx.place(&ports, 10);
    assert_eq!(ports.admitted.borrow().len(), 6);
    assert!(ports.ticks.borrow()[1].codex.waiting_for_room);

    fx.edit("u1", |entry| {
        entry.state = UnitState::Ended;
        entry.verdict = Some(Verdict::Passed);
    });
    fx.place(&ports, 40);
    let seventh = fx.get("u7");
    assert_eq!(seventh.state, UnitState::Started);
    assert_eq!(seventh.ready_since, None);
    let codex = fx.waits().codex;
    assert_eq!(codex.behind_ceiling, WaitTotal { secs: 40, count: 1 });
    assert_eq!(codex.behind_limit, WaitTotal::default());
}

#[test]
fn the_longest_waiting_entry_of_any_stage_takes_the_room() {
    let mut fx = Fx::new(numbered(1, Lane::CodexTerra));
    let waiting = QueueEntry {
        ready_since: Some(at(-30)),
        ..entry("older", Lane::CodexTerra)
    };
    let stage = fx.add_stage("zz-stage", StageStatus::Executing, vec![waiting]);
    fx.stages.push((stage, SESSION.to_string()));
    fx.state.limits.ceilings.codex = Some(1);
    let ports = FakePorts::default();
    fx.place(&ports, 0);
    assert_eq!(admitted_ids(&ports), ["older"]);
    assert_eq!(fx.get("u1").state, UnitState::Waiting);
}

fn shift_to_codex(ports: &FakePorts, id: &str) {
    let shifted = Placement::Admit {
        lane: Lane::CodexTerra,
        shift: Some(ShiftReason::LeadingSignal),
    };
    ports.forced.borrow_mut().insert(id.to_string(), shifted);
}

#[test]
fn a_shift_is_counted_with_its_reason() {
    let mut fx = Fx::new(numbered(1, Lane::Haiku));
    let ports = FakePorts::default();
    shift_to_codex(&ports, "u1");
    fx.place(&ports, 0);
    let entry = fx.get("u1");
    assert_eq!(entry.state, UnitState::Started);
    assert_eq!(entry.lane, Lane::CodexTerra);
    assert_eq!(entry.agent_type, None);
    assert_eq!(entry.worker, Some(native("inv-u1-1")));
    let waits = fx.waits();
    assert_eq!(waits.claude.shifted_leading, 1);
    assert_eq!(waits.codex, Default::default());
}

#[test]
fn a_refused_native_admission_is_kept_on_the_entry() {
    let mut fx = Fx::new(numbered(1, Lane::Haiku));
    let ports = FakePorts::default();
    shift_to_codex(&ports, "u1");
    for (secs, text) in [(0, "an invocation is held"), (5, "an unverified record")] {
        *ports.refusal.borrow_mut() = Some(text.to_string());
        fx.place(&ports, secs);
        let entry = fx.get("u1");
        assert_eq!(entry.state, UnitState::Waiting, "{text}");
        assert_eq!(entry.lane, Lane::Haiku, "{text}");
        assert_eq!(entry.started_at, None, "{text}");
        let refusal = StartRefusal {
            since: at(0),
            text: text.to_string(),
        };
        assert_eq!(entry.refused, Some(refusal));
        assert_eq!(fx.waits().claude, Default::default(), "{text}");
    }
    *ports.refusal.borrow_mut() = None;
    fx.place(&ports, 10);
    let entry = fx.get("u1");
    assert_eq!(entry.state, UnitState::Started);
    assert_eq!(entry.refused, None);
    assert_eq!(fx.waits().claude.shifted_leading, 1);
}

#[test]
fn one_unreadable_brief_does_not_stop_the_others() {
    let mut fx = Fx::new(numbered(3, Lane::CodexTerra));
    let worktree = fx.repo.join(".worktrees").join(STAGE);
    fs::remove_file(worktree.join("briefs/u2.md")).unwrap();
    let ports = FakePorts::default();
    fx.place(&ports, 0);
    assert_eq!(fx.get("u1").state, UnitState::Started);
    assert_eq!(fx.get("u3").state, UnitState::Started);
    let second = fx.get("u2");
    assert_eq!(second.state, UnitState::Waiting);
    let text = second.refused.unwrap().text;
    assert!(text.contains("brief cannot be read"), "{text}");
    assert_eq!(admitted_ids(&ports), ["u1", "u3"]);
}

#[test]
fn a_start_cut_short_is_finished_once() {
    let cases = [(Some(-10), 0), (Some(-30), 1), (None, 1)];
    for (created, admissions) in cases {
        let cut_short = QueueEntry {
            state: UnitState::Admitted,
            started_at: Some(at(-20)),
            ..entry("u1", Lane::CodexTerra)
        };
        let mut fx = Fx::new(vec![cut_short]);
        let ports = FakePorts::default();
        if let Some(created) = created {
            let ran = ("inv-ran".to_string(), at(created));
            ports.started.borrow_mut().insert("u1".to_string(), ran);
            let mut state = native_state("u1", "inv-ran");
            state.phase = Phase::Terminal;
            state.ownership = Ownership::Released;
            let mut native = ports.native.borrow_mut();
            native.insert("inv-ran".to_string(), (state, None));
        }
        // What placement would answer now moves no start that was decided.
        let elsewhere = Placement::Admit {
            lane: Lane::Haiku,
            shift: Some(ShiftReason::NoRoom),
        };
        ports.forced.borrow_mut().insert("u1".into(), elsewhere);
        fx.place(&ports, 0);
        fx.place(&ports, 5);

        assert_eq!(admitted_ids(&ports).len(), admissions, "{created:?}");
        let entry = fx.get("u1");
        assert_eq!(entry.state, UnitState::Started, "{created:?}");
        assert_eq!(entry.lane, Lane::CodexTerra, "{created:?}");
        assert_eq!(entry.started_at, Some(at(-20)), "{created:?}");
        let worker = if admissions == 0 {
            "inv-ran"
        } else {
            "inv-u1-1"
        };
        assert_eq!(entry.worker, Some(native(worker)), "{created:?}");
        assert!(fx.tokens().is_empty(), "{created:?}");
    }
}

#[test]
fn a_refused_unfinished_start_waits_for_the_next_tick() {
    let cut_short = QueueEntry {
        state: UnitState::Admitted,
        started_at: Some(at(-20)),
        ..entry("u1", Lane::CodexTerra)
    };
    let mut fx = Fx::new(vec![cut_short]);
    let ports = FakePorts::default();
    *ports.refusal.borrow_mut() = Some("held".to_string());
    fx.place(&ports, 0);
    assert_eq!(admitted_ids(&ports).len(), 1, "one attempt a tick");
    let entry = fx.get("u1");
    assert_eq!(entry.state, UnitState::Waiting);
    assert_eq!(entry.started_at, None);
    assert_eq!(entry.refused.unwrap().since, at(0));
}

#[test]
fn the_queue_is_saved_before_a_start() {
    let mut fx = Fx::new(numbered(1, Lane::Haiku));
    let inner = FakePorts::default();
    shift_to_codex(&inner, "u1");
    let ports = Watching {
        inner,
        seen: RefCell::default(),
    };
    fx.place(&ports, 0);
    let seen = ports.seen.borrow();
    assert_eq!(
        *seen,
        [(UnitState::Admitted, Lane::CodexTerra, Some(at(0)))]
    );
}

#[test]
fn a_stage_whose_holds_are_unread_places_nothing() {
    let mut fx = Fx::new(numbered(1, Lane::Haiku));
    let read = fx.add_stage("read", StageStatus::Executing, numbered(1, Lane::Haiku));
    let failed = fx.add_stage("failed", StageStatus::Executing, numbered(1, Lane::Haiku));
    let session = || SESSION.to_string();
    let unread = StagePassReport {
        holds_unread: true,
        ..Default::default()
    };
    let (stages, reports) = placeable(vec![
        (fx.stages.remove(0), Ok(unread)),
        ((read, session()), Ok(StagePassReport::default())),
        ((failed, session()), Err(anyhow!("the lock is held"))),
    ]);
    assert_eq!(reports.len(), 2);
    fx.stages = stages;
    fx.place_after(&FakePorts::default(), &reports, 0);
    assert_eq!(fx.get("u1").state, UnitState::Waiting);
    assert_eq!(fx.get_in("failed", "u1").state, UnitState::Waiting);
    assert_eq!(fx.get_in("read", "u1").state, UnitState::Admitted);
}

#[test]
fn a_stage_that_changed_since_its_pass_places_nothing() {
    let entries = vec![entry("u1", Lane::Haiku), entry("u2", Lane::CodexTerra)];
    let mut fx = Fx::new(entries);
    update_stage(STAGE, &fx.work, |stage| {
        stage.session = Some("session-2".to_string());
        Ok(())
    })
    .unwrap();
    let ports = FakePorts::default();
    fx.place(&ports, 0);
    assert!(fx.tokens().is_empty());
    assert!(admitted_ids(&ports).is_empty());
    assert_eq!(fx.get("u1").state, UnitState::Waiting);
}

#[test]
fn an_admitted_entry_whose_token_is_gone_gets_it_again() {
    let mut fx = Fx::new(numbered(1, Lane::Haiku));
    let ports = FakePorts::default();
    fx.place(&ports, 0);
    let admitted = token::admitted_dir(&fx.work, STAGE).unwrap();
    fs::remove_file(admitted.join("u1.json")).unwrap();
    fx.place(&ports, 5);
    let tokens = fx.tokens();
    assert_eq!(tokens.len(), 1);
    assert_eq!(tokens[0].admitted_at, at(5));
}

#[test]
fn a_claimed_token_is_not_written_twice() {
    let mut fx = Fx::new(numbered(1, Lane::Haiku));
    let ports = FakePorts::default();
    fx.place(&ports, 0);
    fx.claim("u1");
    fx.place(&ports, 5);
    assert!(fx.tokens().is_empty());
    assert_eq!(token::claimed(&fx.work, STAGE).unwrap().len(), 1);
}

#[test]
fn a_claimed_token_of_an_earlier_attempt_is_no_claim() {
    let mut fx = Fx::new(numbered(1, Lane::Haiku));
    let ports = FakePorts::default();
    fx.place(&ports, 0);
    fx.claim("u1");
    fx.edit("u1", |entry| entry.attempt = 2);
    fx.place(&ports, 5);
    let attempts: Vec<u32> = fx.tokens().iter().map(|token| token.attempt).collect();
    assert_eq!(attempts, [2]);
}

#[test]
fn a_held_entry_is_not_placed() {
    let held = QueueEntry {
        held: true,
        ..entry("u1", Lane::Haiku)
    };
    let mut fx = Fx::new(vec![held.clone()]);
    fx.place(&FakePorts::default(), 0);
    assert!(fx.tokens().is_empty());
    assert_eq!(fx.get("u1"), held);
}

/// An entry whose first attempt a throttle ended at 0.
fn throttled(id: &str) -> QueueEntry {
    QueueEntry {
        attempt: 2,
        same_rung_requeues: 1,
        attempts: vec![AttemptRecord {
            attempt: 1,
            lane: Lane::Haiku.as_str().to_string(),
            started_at: Some(at(-60)),
            ended_at: at(0),
            end: AttemptEnd::Throttled,
            evidence: None,
        }],
        ..entry(id, Lane::Haiku)
    }
}

#[test]
fn a_throttled_retry_waits_its_hold() {
    for beside in [true, false] {
        let mut entries = vec![throttled("u1")];
        entries.extend(beside.then(|| entry("u2", Lane::Haiku)));
        let mut fx = Fx::new(entries);
        let ports = FakePorts::default();
        fx.place(&ports, 30);
        let retry = fx.get("u1");
        assert_eq!(retry.state, UnitState::Waiting, "beside: {beside}");
        assert_eq!(retry.ready_since, Some(at(30)), "beside: {beside}");
        let key = (STAGE.to_string(), "u1".to_string());
        let reason = fx.state.wait_reasons.get(&key);
        assert_eq!(reason, Some(&WaitReason::WorkingLimit), "beside: {beside}");
        if beside {
            assert_eq!(fx.get("u2").state, UnitState::Admitted);
        }

        fx.place(&ports, 61);
        assert_eq!(fx.get("u1").state, UnitState::Admitted, "beside: {beside}");
        let waited = fx.waits().claude.behind_limit;
        assert_eq!(waited, WaitTotal { secs: 31, count: 1 }, "beside: {beside}");
    }
}

#[test]
fn the_admission_state_is_updated_before_placement() {
    let out = started(entry("u1", Lane::CodexTerra), native("inv-1"));
    let mut fx = Fx::new(vec![out, entry("u2", Lane::CodexTerra)]);
    let signal = ThrottleSignal {
        provider: Implementer::Codex,
        at: at(-2),
        source: ThrottleSource::CodexError,
    };
    let report = StagePassReport {
        signals: vec![signal.clone()],
        ended: vec![(Implementer::Codex, Some(at(-50)))],
        holds_unread: false,
    };
    let ports = FakePorts::default();
    fx.place_after(&ports, &[report], 0);
    let ticks = ports.ticks.borrow();
    assert_eq!(ticks[0].throttles, [signal]);
    assert_eq!(ticks[0].codex.ended_starts, [Some(at(-50))]);
    assert_eq!(ticks[0].codex.count, 2);
    assert_eq!(*ports.calls.borrow(), ["apply_tick", "place", "admit_unit"]);
}

#[test]
fn an_unreadable_admission_file_starts_fresh() {
    let mut fx = Fx::new(numbered(1, Lane::Haiku));
    fs::write(fx.work.join("units/admission.json"), "{ not json").unwrap();
    fx.state.limits.ceilings.agy = Some(4);
    fx.place(&FakePorts::default(), 0);
    assert_eq!(fx.get("u1").state, UnitState::Admitted);
    let saved = admission::load(&fx.work).unwrap().unwrap();
    assert_eq!(saved.agy.ceiling, Some(4));
}

#[test]
fn counts_cover_live_stages_and_live_children() {
    let parent = started(entry("u1", Lane::CodexTerra), native("inv-parent"));
    let mut fx = Fx::new(vec![parent]);
    let ports = FakePorts::default();
    let mut parent = native_state("u1", "inv-parent");
    parent.children = [("a", true), ("b", false), ("c", true)]
        .map(|(id, live)| NativeChild {
            id: id.to_string(),
            title: None,
            parent: None,
            live,
            ended: !live,
            first_seen: at(-30),
        })
        .to_vec();
    let mut released = native_state("n2", "inv-released");
    released.phase = Phase::Terminal;
    released.ownership = Ownership::Released;
    let running = native_state("n1", "inv-running");
    for (id, state) in [
        ("inv-parent", parent),
        ("inv-running", running),
        ("inv-released", released),
    ] {
        let mut native = ports.native.borrow_mut();
        native.insert(id.to_string(), (state, None));
    }
    let admitted = QueueEntry {
        state: UnitState::Admitted,
        ..entry("u1", Lane::Haiku)
    };
    fx.add_stage("other", StageStatus::Executing, vec![admitted]);
    let agent = Worker::Claude {
        agent_id: "agent-1".to_string(),
    };
    let blocked = vec![
        started(entry("c1", Lane::Haiku), agent),
        started(entry("n1", Lane::AgyHelium), native("inv-running")),
        started(entry("n2", Lane::AgyHelium), native("inv-released")),
    ];
    fx.add_stage("blocked", StageStatus::Blocked, blocked);
    fx.place(&ports, 0);
    let ticks = ports.ticks.borrow();
    let counts = [
        ticks[0].claude.count,
        ticks[0].codex.count,
        ticks[0].agy.count,
    ];
    assert_eq!(counts, [1, 3, 1]);
}

fn orchestrator(fx: &Fx) -> Orchestrator {
    let config = OrchestratorConfig {
        work_dir: fx.work.clone(),
        repo_root: fx.repo.clone(),
        enable_skill_routing: false,
        ..Default::default()
    };
    Orchestrator::new(config, ExecutionGraph::build(Vec::new()).unwrap()).unwrap()
}

#[test]
fn the_keys_are_read_again_on_every_tick() {
    let fx = Fx::new(Vec::new());
    let mut orchestrator = orchestrator(&fx);
    let config = fx.work.join("config.toml");
    let first =
        "[ceilings]\nclaude_workers = 0\ncodex_workers = 3\nmax_parallel = 2\nshift_percent = 60\n";
    fs::write(&config, first).unwrap();
    orchestrator.read_limits();
    let limits = orchestrator.units.limits.clone();
    let codex = Ceilings {
        codex: Some(3),
        ..Default::default()
    };
    assert_eq!(limits.ceilings, codex);
    assert_eq!((limits.stages_at_once, limits.shift_percent), (2, 60.0));

    fs::write(
        &config,
        "[ceilings]\ncodex_workers = \"many\"\nagy_workers = 1\n",
    )
    .unwrap();
    orchestrator.read_limits();
    orchestrator.read_limits();
    let limits = &orchestrator.units.limits;
    assert_eq!(
        limits.ceilings.codex,
        Some(3),
        "an unreadable key keeps its value"
    );
    assert_eq!(limits.ceilings.agy, Some(1));
    assert_eq!(limits.shift_percent, 75.0, "a removed key is its default");
    assert_eq!(orchestrator.units.warned.len(), 1);
}

#[test]
fn only_executing_stages_of_their_tracked_session_with_a_queue_are_passed() {
    let fx = Fx::new(numbered(1, Lane::Haiku));
    fx.add_stage("blocked", StageStatus::Blocked, Vec::new());
    fx.add_stage("replaced", StageStatus::Executing, Vec::new());
    fx.add_stage("no-queue", StageStatus::Executing, Vec::new());
    queue::discard(&fx.work, "no-queue").unwrap();
    let mut orchestrator = orchestrator(&fx);
    for stage_id in [STAGE, "blocked", "replaced", "no-queue"] {
        let mut session = Session::new();
        if stage_id != "replaced" {
            session.id = SESSION.to_string();
        }
        let sessions = &mut orchestrator.active_sessions;
        sessions.insert(stage_id.to_string(), session);
    }
    let found = orchestrator.unit_stages();
    let ids: Vec<&str> = found.iter().map(|(stage, _)| stage.id.as_str()).collect();
    assert_eq!(ids, [STAGE]);
}

/// The saved state, lane and start time of an entry, as a port call saw it.
type Seen = (UnitState, Lane, Option<DateTime<Utc>>);

/// `FakePorts` that reads the queue file whenever a native unit is admitted.
struct Watching {
    inner: FakePorts,
    seen: RefCell<Vec<Seen>>,
}

macro_rules! delegate {
    ($(fn $name:ident($($arg:ident: $ty:ty),*) -> $ret:ty;)*) => {
        $(fn $name(&self, $($arg: $ty),*) -> $ret { self.inner.$name($($arg),*) })*
    };
}

impl UnitPorts for Watching {
    fn admit_unit(
        &self,
        work_dir: &Path,
        stage: &Stage,
        unit: &NativeStart,
    ) -> Result<AdmissionOutcome, String> {
        let queue = queue::load(work_dir, &stage.id).unwrap().unwrap();
        let entries = queue.units.iter().filter(|entry| entry.id == unit.unit_id);
        let seen = entries.map(|entry| (entry.state, entry.lane, entry.started_at));
        self.seen.borrow_mut().extend(seen);
        self.inner.admit_unit(work_dir, stage, unit)
    }
    fn apply_report(&self, queue: &mut UnitQueue, report: &BindReport) {
        self.inner.apply_report(queue, report);
    }
    delegate! {
        fn held_units(work: &Path, stage: &str) -> Result<HashSet<String>>;
        fn effective_units(work: &Path, stage: &Stage) -> Result<Vec<UnitSpec>>;
        fn bind_starts(work: &Path, stage: &str, session: &str, queue: &UnitQueue, now: DateTime<Utc>) -> Result<BindReport>;
        fn give_back(work: &Path, stage: &str, unit: &str) -> Result<bool>;
        fn claimed_at(work: &Path, stage: &str, unit: &str) -> Result<Option<DateTime<Utc>>>;
        fn claude_worker(work: &Path, stage: &str, session: &str, agent: &str) -> Option<ClaudeWorker>;
        fn claude_rows(worker: &ClaudeWorker, agent: &str, offset: u64) -> Result<ClaudeRead>;
        fn native_unit(work: &Path, stage: &str, invocation: &str) -> Result<Option<(NativeUnitState, Option<CancelRequest>)>>;
        fn report_tail(work: &Path, stage: &str, session: &str, entry: &QueueEntry) -> Option<String>;
        fn native_since(work: &Path, stage: &str, unit: &str, since: DateTime<Utc>) -> Result<Option<String>>;
        fn submit_test(work: &Path, job: &str, request: TestRequest) -> Result<SubmitAnswer>;
        fn load_test(work: &Path, stage: &str, job: &str) -> Result<Option<TestResult>>;
        fn test_log_tail(work: &Path, stage: &str, job: &str, result: &TestResult, limit: usize) -> Result<String>;
        fn test_streams(work: &Path, stage: &str, job: &str) -> Result<Option<(String, String)>>;
        fn due_files(work: &Path, stage: &Stage) -> Result<Vec<String>>;
        fn family_record(work: &Path, stage: &Stage, entry: &QueueEntry, changed: &[String]) -> Option<String>;
        fn changed_paths(work: &Path, stage: &Stage) -> Result<Vec<String>>;
        fn contract_writer_out(work: &Path, stage: &Stage) -> bool;
        fn lanes_available() -> (bool, bool);
        fn quota(work: &Path) -> QuotaSnapshot;
        fn provider_view(snapshot: &QuotaSnapshot, provider: Implementer, now: i64, shift: f64, available: bool, count: usize, state: &ProviderAdmission) -> ProviderView;
        fn place(entry: &QueueEntry, licensed: &Implementers, view: &PlaceView) -> Placement;
        fn fresh_admission(ceilings: &Ceilings) -> AdmissionState;
        fn apply_ceilings(state: &AdmissionState, ceilings: &Ceilings) -> AdmissionState;
        fn apply_tick(state: &AdmissionState, facts: &TickFacts) -> AdmissionState;
    }
}

#[test]
fn a_failed_admission_save_reads_the_transcripts_again() {
    let mut fx = Fx::new(numbered(1, Lane::Haiku));
    fs::create_dir_all(fx.work.join("units/admission.json")).unwrap();
    let key = (STAGE.to_string(), "agent-1".to_string());
    fx.state.claude_offsets.insert(key, 128);
    let ports = FakePorts::default();

    let (work, repo) = (&fx.work, &fx.repo);
    let (state, stages) = (&mut fx.state, &fx.stages);
    let placed = place_pass(&ports, state, work, repo, PLAN, stages, &[], at(0));

    assert!(placed.is_err());
    assert!(fx.state.claude_offsets.is_empty());
}
