use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};
use chrono::{DateTime, Duration, Utc};
use tempfile::TempDir;

use super::*;
use crate::host_verify::test_jobs::{TestRequest, TestResult, TestState};
use crate::models::stage::units::{Lane, UnitFacts};
use crate::models::stage::{AcceptanceCriterion, Implementers, StageStatus};
use crate::native_worker::admission::AdmissionOutcome;
use crate::native_worker::model::{Outcome, Ownership, Phase};
use crate::orchestrator::core::unit_dispatch::fake_ports::{ended_result, native_state, FakePorts};
use crate::orchestrator::core::unit_dispatch::ports::{ClaudeWorker, NativeStart, SubmitAnswer};
use crate::quota::{ProviderQuota, QuotaSnapshot};
use crate::units::admission::{AdmissionState, Ceilings, ProviderAdmission, TickFacts};
use crate::units::bind::{BindReport, Binding, UnboundStart};
use crate::units::place::{PlaceView, Placement, ProviderView};
use crate::units::queue::{AttemptEnd, Worker};
use crate::units::throttle::{ClaudeRead, ThrottleSource, MAX_CLAUDE_READ_BYTES};

const STAGE: &str = "alpha";
const SESSION: &str = "session-lead";

pub(in super::super) fn at(secs: i64) -> DateTime<Utc> {
    DateTime::UNIX_EPOCH + Duration::days(20_000) + Duration::seconds(secs)
}

pub(in super::super) fn unit(id: &str, lane: Lane, owns: &[&str]) -> UnitSpec {
    UnitSpec {
        id: id.to_string(),
        owns: owns.iter().map(ToString::to_string).collect(),
        creates: Vec::new(),
        changes: Vec::new(),
        brief: format!("briefs/{id}.md"),
        after: Vec::new(),
        lane,
        effort: None,
        facts: UnitFacts::default(),
        check: Vec::new(),
        why: String::new(),
    }
}

/// `<tmp>/.loom/work`, the worktree of one executing stage with its units'
/// briefs, and the stage's filled queue.
pub(in super::super) struct Fx {
    _tmp: TempDir,
    repo: PathBuf,
    pub(in super::super) work: PathBuf,
    pub(in super::super) stage: Stage,
    pub(in super::super) ports: FakePorts,
    state: UnitTickState,
}

impl Fx {
    pub(in super::super) fn new(units: Vec<UnitSpec>) -> Self {
        Self::in_dir(None, units)
    }

    fn in_dir(working_dir: Option<&str>, units: Vec<UnitSpec>) -> Self {
        let tmp = TempDir::new().unwrap();
        let repo = tmp.path().canonicalize().unwrap();
        let work = repo.join(".loom").join("work");
        let briefs = repo.join(".worktrees").join(STAGE).join("briefs");
        fs::create_dir_all(&work).unwrap();
        fs::create_dir_all(&briefs).unwrap();
        for unit in &units {
            let text = format!("Own brief of {}.\n", unit.id);
            fs::write(briefs.join(format!("{}.md", unit.id)), text).unwrap();
        }
        let mut stage = Stage::new(STAGE.to_string(), Some("Keep carts whole.".to_string()));
        stage.id = STAGE.to_string();
        stage.worktree = Some(STAGE.to_string());
        stage.status = StageStatus::Executing;
        stage.working_dir = working_dir.map(str::to_string);
        stage.unit_record.units = units.clone();
        let entries = fill::fill_entries(&fill::rooted(units, working_dir), &Default::default());
        queue::update(&work, STAGE, |queue| {
            queue.units = entries;
            Ok(())
        })
        .unwrap();
        Self {
            _tmp: tmp,
            repo,
            work,
            stage,
            ports: FakePorts::default(),
            state: UnitTickState::default(),
        }
    }

    pub(in super::super) fn queue(&self) -> UnitQueue {
        queue::load(&self.work, STAGE).unwrap().unwrap()
    }

    pub(in super::super) fn get(&self, id: &str) -> QueueEntry {
        let found = self.queue().units.into_iter().find(|entry| entry.id == id);
        found.unwrap_or_else(|| panic!("no entry {id}"))
    }

    pub(in super::super) fn edit(&self, id: &str, change: impl FnOnce(&mut QueueEntry)) {
        queue::update(&self.work, STAGE, |queue| {
            change(queue.units.iter_mut().find(|entry| entry.id == id).unwrap());
            Ok(())
        })
        .unwrap();
    }

    pub(in super::super) fn reviews(&self) -> Vec<QueueEntry> {
        let entries = self.queue().units.into_iter();
        entries.filter(|e| e.kind == UnitKind::Review).collect()
    }

    /// The entry's native worker `inv-<id>` runs since `at(-60)`.
    fn start_native(&self, id: &str) {
        let invocation_id = format!("inv-{id}");
        let state = native_state(id, &invocation_id);
        let mut native = self.ports.native.borrow_mut();
        native.insert(invocation_id.clone(), (state, None));
        self.start(id, Worker::Native { invocation_id });
    }

    /// The entry's worker `agent-<id>` runs since `at(-60)`.
    pub(in super::super) fn start_claude(&self, id: &str) {
        let agent_id = format!("agent-{id}");
        self.start(id, Worker::Claude { agent_id });
    }

    fn start(&self, id: &str, worker: Worker) {
        self.edit(id, |entry| {
            entry.state = UnitState::Started;
            entry.started_at = Some(at(-60));
            entry.worker = Some(worker);
        });
    }

    fn change_native(&self, id: &str, change: impl FnOnce(&mut NativeUnitState)) {
        let mut native = self.ports.native.borrow_mut();
        change(&mut native.get_mut(&format!("inv-{id}")).unwrap().0);
    }

    fn end_native(&self, id: &str, outcome: Outcome, reason: &str) {
        self.change_native(id, |state| {
            state.phase = Phase::Terminal;
            state.outcome = Some(outcome);
            state.outcome_reason = Some(reason.to_string());
            state.ownership = Ownership::Released;
        });
    }

    /// The next pass's binding reports these ends.
    pub(in super::super) fn end_claude(&self, ends: &[(&str, ClaudeEnd)]) {
        self.ports.bind.borrow_mut().ended = ends
            .iter()
            .map(|(id, end)| (id.to_string(), end.clone()))
            .collect();
    }

    pub(in super::super) fn pass(&mut self, secs: i64) -> StagePassReport {
        let (work, repo) = (&self.work, &self.repo);
        let (state, stage) = (&mut self.state, &self.stage);
        stage_pass(&self.ports, state, work, repo, stage, SESSION, at(secs)).unwrap()
    }

    fn pass_unread(&mut self, secs: i64) -> StagePassReport {
        let ports = UnreadClaims(&self.ports);
        let (work, repo) = (&self.work, &self.repo);
        let (state, stage) = (&mut self.state, &self.stage);
        stage_pass(&ports, state, work, repo, stage, SESSION, at(secs)).unwrap()
    }
}

/// `FakePorts` with a unit-claims record nobody can read.
struct UnreadClaims<'a>(&'a FakePorts);

impl UnitPorts for UnreadClaims<'_> {
    fn held_units(&self, _: &Path, _: &str) -> Result<HashSet<String>> {
        Err(anyhow!("not a record"))
    }
    fn effective_units(&self, work: &Path, stage: &Stage) -> Result<Vec<UnitSpec>> {
        self.0.effective_units(work, stage)
    }
    fn bind_starts(
        &self,
        work: &Path,
        stage: &str,
        session: &str,
        queue: &UnitQueue,
        now: DateTime<Utc>,
    ) -> Result<BindReport> {
        self.0.bind_starts(work, stage, session, queue, now)
    }
    fn apply_report(&self, queue: &mut UnitQueue, report: &BindReport) {
        self.0.apply_report(queue, report);
    }
    fn give_back(&self, work: &Path, stage: &str, unit: &str) -> Result<bool> {
        self.0.give_back(work, stage, unit)
    }
    fn claimed_at(&self, work: &Path, stage: &str, unit: &str) -> Result<Option<DateTime<Utc>>> {
        self.0.claimed_at(work, stage, unit)
    }
    fn claude_worker(&self, work: &Path, s: &str, ses: &str, agent: &str) -> Option<ClaudeWorker> {
        self.0.claude_worker(work, s, ses, agent)
    }
    fn claude_rows(&self, worker: &ClaudeWorker, agent: &str, offset: u64) -> Result<ClaudeRead> {
        self.0.claude_rows(worker, agent, offset)
    }
    fn native_unit(
        &self,
        work: &Path,
        stage: &str,
        invocation: &str,
    ) -> Result<Option<(NativeUnitState, Option<CancelRequest>)>> {
        self.0.native_unit(work, stage, invocation)
    }
    fn report_tail(&self, work: &Path, s: &str, ses: &str, entry: &QueueEntry) -> Option<String> {
        self.0.report_tail(work, s, ses, entry)
    }
    fn native_since(
        &self,
        work: &Path,
        stage: &str,
        unit: &str,
        since: DateTime<Utc>,
    ) -> Result<Option<String>> {
        self.0.native_since(work, stage, unit, since)
    }
    fn submit_test(&self, work: &Path, job: &str, request: TestRequest) -> Result<SubmitAnswer> {
        self.0.submit_test(work, job, request)
    }
    fn load_test(&self, work: &Path, stage: &str, job: &str) -> Result<Option<TestResult>> {
        self.0.load_test(work, stage, job)
    }
    fn test_log_tail(
        &self,
        work: &Path,
        stage: &str,
        job: &str,
        result: &TestResult,
        limit: usize,
    ) -> Result<String> {
        self.0.test_log_tail(work, stage, job, result, limit)
    }
    fn test_streams(&self, work: &Path, s: &str, job: &str) -> Result<Option<(String, String)>> {
        self.0.test_streams(work, s, job)
    }
    fn due_files(&self, work: &Path, stage: &Stage) -> Result<Vec<String>> {
        self.0.due_files(work, stage)
    }
    fn family_record(
        &self,
        work: &Path,
        stage: &Stage,
        entry: &QueueEntry,
        changed: &[String],
    ) -> Option<String> {
        self.0.family_record(work, stage, entry, changed)
    }
    fn changed_paths(&self, work: &Path, stage: &Stage) -> Result<Vec<String>> {
        self.0.changed_paths(work, stage)
    }
    fn admit_unit(
        &self,
        work: &Path,
        stage: &Stage,
        unit: &NativeStart,
    ) -> Result<AdmissionOutcome, String> {
        self.0.admit_unit(work, stage, unit)
    }
    fn contract_writer_out(&self, work: &Path, stage: &Stage) -> bool {
        self.0.contract_writer_out(work, stage)
    }
    fn lanes_available(&self) -> (bool, bool) {
        self.0.lanes_available()
    }
    fn quota(&self, work: &Path) -> QuotaSnapshot {
        self.0.quota(work)
    }
    fn provider_view(
        &self,
        reading: Option<&ProviderQuota>,
        now: i64,
        shift: f64,
        lane: bool,
        count: usize,
        state: &ProviderAdmission,
    ) -> ProviderView {
        self.0
            .provider_view(reading, now, shift, lane, count, state)
    }
    fn place(&self, entry: &QueueEntry, licensed: &Implementers, view: &PlaceView) -> Placement {
        self.0.place(entry, licensed, view)
    }
    fn fresh_admission(&self, ceilings: &Ceilings) -> AdmissionState {
        self.0.fresh_admission(ceilings)
    }
    fn apply_ceilings(&self, state: &AdmissionState, ceilings: &Ceilings) -> AdmissionState {
        self.0.apply_ceilings(state, ceilings)
    }
    fn apply_tick(&self, state: &AdmissionState, facts: &TickFacts) -> AdmissionState {
        self.0.apply_tick(state, facts)
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(ToString::to_string).collect()
}

fn admit(fx: &Fx, id: &str) {
    fx.edit(id, |entry| entry.state = UnitState::Admitted);
}

#[test]
fn a_bound_start_moves_its_entry_to_started() {
    let mut fx = Fx::new(vec![unit("u1", Lane::Haiku, &["src/a"])]);
    admit(&fx, "u1");
    fx.ports.bind.borrow_mut().bindings = vec![Binding {
        unit_id: "u1".into(),
        agent_id: "agent-1".into(),
        started_at: at(-3),
    }];
    fx.pass(0);
    let entry = fx.get("u1");
    assert_eq!(entry.state, UnitState::Started);
    assert_eq!(entry.started_at, Some(at(-3)));
    let agent_id = "agent-1".to_string();
    assert_eq!(entry.worker, Some(Worker::Claude { agent_id }));
}

#[test]
fn a_give_back_is_passed_on() {
    let mut fx = Fx::new(vec![unit("u1", Lane::Haiku, &["src/a"])]);
    fx.ports.bind.borrow_mut().give_backs = strings(&["u1"]);
    fx.pass(0);
    assert_eq!(*fx.ports.given_back.borrow(), ["u1"]);
}

#[test]
fn an_unbound_entry_that_ended_settles_as_a_returned_worker() {
    let mut fx = Fx::new(vec![unit("u1", Lane::Haiku, &["src/a"])]);
    admit(&fx, "u1");
    fx.ports.bind.borrow_mut().unbound = vec![UnboundStart {
        unit_id: "u1".into(),
        agent_type: "loom-software-developer".into(),
        since: at(-120),
    }];
    fx.end_claude(&[("u1", ClaudeEnd::Returned)]);
    let report = fx.pass(0);
    assert_eq!(fx.get("u1").verdict, Some(Verdict::Passed));
    assert_eq!(report.ended, [(Implementer::Claude, Some(at(-120)))]);
}

#[test]
fn a_held_entry_is_flagged_and_released_on_the_next_tick() {
    let mut fx = Fx::new(vec![unit("u1", Lane::Haiku, &["src/a"])]);
    fx.ports.held.borrow_mut().insert("u1".into());
    fx.pass(0);
    assert!(fx.get("u1").held);
    fx.ports.held.borrow_mut().clear();
    fx.pass(1);
    assert!(!fx.get("u1").held);
}

#[test]
fn an_amend_reaches_the_entry_on_the_next_tick() {
    let mut fx = Fx::new(vec![unit("u1", Lane::Haiku, &["a"])]);
    fx.ports.held.borrow_mut().insert("u1".into());
    fx.pass(0);
    assert_eq!(fx.get("u1").owns, ["a"]);
    fx.ports.held.borrow_mut().clear();
    *fx.ports.units.borrow_mut() = Some(vec![unit("u1", Lane::Haiku, &["b"])]);
    fx.pass(1);
    let entry = fx.get("u1");
    assert!(!entry.held);
    assert_eq!(entry.owns, ["b"]);

    *fx.ports.due.borrow_mut() = strings(&["a", "b"]);
    fx.start_claude("u1");
    fx.end_claude(&[("u1", ClaudeEnd::Returned)]);
    fx.pass(2);
    assert_eq!(fx.get("review-1").scope, Some(strings(&["b"])));
}

#[test]
fn owns_are_mapped_from_the_working_directory() {
    let mut fx = Fx::in_dir(Some("web"), vec![unit("u1", Lane::Haiku, &["src/cart/**"])]);
    fx.edit("u1", |entry| entry.owns = strings(&["stale"]));
    *fx.ports.due.borrow_mut() = strings(&["web/src/cart/a.ts", "src/cart/b.ts"]);
    fx.start_claude("u1");
    fx.end_claude(&[("u1", ClaudeEnd::Returned)]);
    fx.pass(0);
    assert_eq!(fx.get("u1").owns, ["web/src/cart/**"]);
    let scope = fx.get("review-1").scope;
    assert_eq!(scope, Some(strings(&["web/src/cart/a.ts"])));
}

#[test]
fn a_success_without_a_check_passes_and_queues_its_review() {
    let mut fx = Fx::new(vec![
        unit("u1", Lane::CodexTerra, &["src/a"]),
        unit("u2", Lane::Haiku, &["src/b"]),
    ]);
    *fx.ports.due.borrow_mut() = strings(&["src/a", "src/b"]);
    *fx.ports.changed.borrow_mut() = strings(&["src/a", "src/z"]);
    fx.start_native("u1");
    fx.end_native("u1", Outcome::Succeeded, "done");
    let report = fx.pass(0);
    assert_eq!(report.ended, [(Implementer::Codex, Some(at(-60)))]);
    assert_eq!(fx.get("u1").verdict, Some(Verdict::Passed));
    assert_eq!(fx.reviews().len(), 1);
    let review = fx.get("review-1");
    assert_eq!(review.scope, Some(strings(&["src/a"])));
    assert_eq!(review.brief, review.plan_brief);
    assert!(fs::read_to_string(&review.brief).unwrap().contains("src/a"));
    let stray = attempt::load_stray(&fx.work, STAGE).unwrap();
    assert_eq!(stray, ["src/z"]);
}

/// Ends the entry's worker as an own failure, with a report tail.
fn fail(fx: &Fx, id: &str, lane: Lane) {
    let tail = "REPORT TAIL".to_string();
    fx.ports.reports.borrow_mut().insert(id.into(), tail);
    if lane.provider() == Implementer::Claude {
        fx.start_claude(id);
        fx.end_claude(&[(id, ClaudeEnd::Failed("it broke".into()))]);
    } else {
        fx.start_native(id);
        fx.end_native(id, Outcome::Failed, "it broke");
    }
}

#[test]
fn an_own_failure_is_queued_one_rung_up_with_its_evidence() {
    let rungs = [
        (Lane::Haiku, Lane::Sonnet),
        (Lane::Sonnet, Lane::Opus),
        (Lane::CodexLuna, Lane::CodexTerra),
        (Lane::CodexTerra, Lane::CodexSol),
        (Lane::CodexSol, Lane::CodexAstra),
        (Lane::AgyHelium, Lane::AgyNeon),
        (Lane::AgyNeon, Lane::AgyCarbon),
    ];
    for (from, to) in rungs {
        let mut fx = Fx::new(vec![unit("u1", from, &["src/a"])]);
        fx.edit("u1", |entry| {
            fill::set_lane(entry, from, &Default::default())
        });
        fail(&fx, "u1", from);
        let report = fx.pass(0);
        let ended = [(from.provider(), Some(at(-60)))];
        assert_eq!(report.ended, ended, "{from:?}");
        let entry = fx.get("u1");
        assert_eq!(entry.state, UnitState::Waiting, "{from:?}");
        assert_eq!((entry.lane, entry.attempt), (to, 2), "{from:?}");
        assert_ne!(entry.brief, entry.plan_brief, "{from:?}");
        let brief = fs::read_to_string(&entry.brief).unwrap();
        for part in ["Own brief of u1.", "REPORT TAIL", "it broke"] {
            assert!(brief.contains(part), "{from:?}: no {part} in {brief}");
        }
    }
}

fn signal(provider: Implementer, secs: i64, source: ThrottleSource) -> ThrottleSignal {
    ThrottleSignal {
        provider,
        at: at(secs),
        source,
    }
}

#[test]
fn an_attempt_ended_by_a_throttle_is_queued_on_the_same_rung() {
    let mut fx = Fx::new(vec![
        unit("u1", Lane::CodexTerra, &["src/a"]),
        unit("u2", Lane::Haiku, &["src/b"]),
    ]);
    fail(&fx, "u1", Lane::CodexTerra);
    fx.change_native("u1", |state| state.throttle = Some((at(-5), false)));
    fail(&fx, "u2", Lane::Haiku);
    let worker = ClaudeWorker {
        transcript: "/transcript".into(),
        parent_session_id: SESSION.into(),
    };
    let claude = signal(Implementer::Claude, -4, ThrottleSource::ClaudeApiError);
    let (workers, rows) = (&fx.ports.workers, &fx.ports.rows);
    workers.borrow_mut().insert("agent-u2".into(), worker);
    let read = vec![claude.clone()];
    rows.borrow_mut().insert("agent-u2".into(), read);

    let report = fx.pass(0);
    let codex = signal(Implementer::Codex, -5, ThrottleSource::CodexTurnFailed);
    assert_eq!(report.signals, [claude, codex]);
    for (id, lane) in [("u1", Lane::CodexTerra), ("u2", Lane::Haiku)] {
        let entry = fx.get(id);
        assert_eq!(entry.state, UnitState::Waiting, "{id}");
        assert_eq!((entry.lane, entry.attempt), (lane, 2), "{id}");
        assert_eq!(entry.attempts[0].end, AttemptEnd::Throttled, "{id}");
    }
}

#[test]
fn a_running_native_units_throttle_reaches_the_report() {
    let cases = [
        (Lane::CodexTerra, true, ThrottleSource::CodexError),
        (Lane::AgyHelium, false, ThrottleSource::AgyPromptError),
    ];
    for (lane, will_retry, source) in cases {
        let mut fx = Fx::new(vec![unit("u1", lane, &["src/a"])]);
        fx.start_native("u1");
        fx.change_native("u1", |state| state.throttle = Some((at(-5), will_retry)));
        let report = fx.pass(0);
        assert_eq!(report.signals, [signal(lane.provider(), -5, source)]);
        assert_eq!(fx.get("u1").state, UnitState::Started, "{lane:?}");
    }
}

#[test]
fn a_top_rung_failure_queues_the_exception() {
    let mut fx = Fx::new(vec![unit("u1", Lane::Opus, &["src/a"])]);
    fail(&fx, "u1", Lane::Opus);
    fx.pass(0);
    let entry = fx.get("u1");
    assert_eq!(entry.state, UnitState::Waiting);
    assert_eq!(entry.kind, UnitKind::Lead);
    let agent = entry.agent_type.as_deref();
    assert_eq!(agent, Some("loom-senior-software-engineer"));
    assert_eq!(entry.effort.as_deref(), Some("high"));
}

#[test]
fn a_daemon_stop_requeues_without_a_clean_end() {
    let mut fx = Fx::new(vec![unit("u1", Lane::CodexTerra, &["src/a"])]);
    fx.start_native("u1");
    fx.end_native("u1", Outcome::Cancelled, "daemon stopped");
    let cancel = CancelRequest {
        reason: "daemon stopped".into(),
        requested_at: at(-1),
        by: "daemon".into(),
    };
    fx.ports.native.borrow_mut().get_mut("inv-u1").unwrap().1 = Some(cancel);
    let report = fx.pass(0);
    assert!(report.ended.is_empty());
    let entry = fx.get("u1");
    assert_eq!(entry.state, UnitState::Waiting);
    assert_eq!((entry.lane, entry.attempt), (Lane::CodexTerra, 2));
}

#[test]
fn a_lost_record_is_requeued() {
    let mut fx = Fx::new(vec![unit("u1", Lane::CodexTerra, &["src/a"])]);
    fx.start_native("u1");
    fx.ports.native.borrow_mut().clear();
    let report = fx.pass(0);
    assert!(report.ended.is_empty());
    let entry = fx.get("u1");
    assert_eq!(entry.state, UnitState::Waiting);
    assert_eq!(entry.attempts[0].end, AttemptEnd::Lost);
    assert_eq!(entry.lane, Lane::CodexTerra);
}

#[test]
fn an_unreadable_claims_record_places_nothing() {
    let mut fx = Fx::new(vec![unit("u1", Lane::Haiku, &["src/a"])]);
    assert!(fx.pass_unread(0).holds_unread);
    assert!(fx.pass_unread(30).holds_unread);
    let refused = fx.get("u1").refused.unwrap();
    assert_eq!(refused.since, at(0));
    let text = "the unit-claims record cannot be read: not a record";
    assert_eq!(refused.text, text);
    assert!(!fx.pass(40).holds_unread);
    assert_eq!(fx.get("u1").refused, None);
}

#[test]
fn a_worker_with_unproven_processes_settles_after_the_release() {
    let mut check = unit("u1", Lane::CodexTerra, &["src/a"]);
    check.check = vec![AcceptanceCriterion::Simple("true".into())];
    let mut fx = Fx::new(vec![check, unit("u2", Lane::CodexTerra, &["src/b"])]);
    for id in ["u1", "u2"] {
        fx.start_native(id);
        fx.end_native(id, Outcome::Succeeded, "done");
        fx.change_native(id, |state| state.ownership = Ownership::Unverified);
    }
    fx.pass(0);
    fx.pass(5);
    for id in ["u1", "u2"] {
        let entry = fx.get(id);
        assert_eq!(entry.state, UnitState::Started, "{id}");
        let refused = entry.refused.unwrap();
        assert_eq!(refused.since, at(0), "{id}");
        let command = format!("loom subagents release --stage {STAGE} --invocation inv-{id}");
        assert!(refused.text.contains(&command), "{}", refused.text);
    }
    let run = attempt::load_check_run(&fx.work, STAGE, "u1", 1).unwrap();
    assert_eq!(run, None);
    assert!(fx.reviews().is_empty());

    fx.change_native("u2", |state| state.ownership = Ownership::Released);
    fx.pass(9);
    let entry = fx.get("u2");
    assert_eq!(entry.verdict, Some(Verdict::Passed));
    assert_eq!(entry.refused, None);
}

#[test]
fn one_entrys_unreadable_brief_does_not_stop_the_pass() {
    let mut fx = Fx::new(vec![
        unit("u1", Lane::CodexTerra, &["src/a"]),
        unit("u2", Lane::CodexTerra, &["src/b"]),
    ]);
    let briefs = fx.repo.join(".worktrees").join(STAGE).join("briefs");
    fs::remove_file(briefs.join("u1.md")).unwrap();
    for id in ["u1", "u2"] {
        fail(&fx, id, Lane::CodexTerra);
    }
    fx.pass(0);
    for id in ["u1", "u2"] {
        let entry = fx.get(id);
        assert_eq!(entry.state, UnitState::Waiting, "{id}");
        assert_eq!(entry.lane, Lane::CodexSol, "{id}");
        assert_eq!(entry.brief == entry.plan_brief, id == "u1", "{id}");
    }
}

#[test]
fn a_lost_reviewer_is_queued_again_with_its_brief() {
    let mut fx = Fx::new(vec![unit("u1", Lane::Haiku, &["src/a"])]);
    *fx.ports.due.borrow_mut() = strings(&["src/a"]);
    fx.start_claude("u1");
    fx.end_claude(&[("u1", ClaudeEnd::Returned)]);
    fx.pass(0);
    let brief = fx.get("review-1").brief;
    fx.start_claude("review-1");
    fx.end_claude(&[("review-1", ClaudeEnd::Lost)]);
    fx.pass(1);
    let review = fx.get("review-1");
    assert_eq!((review.state, review.attempt), (UnitState::Waiting, 2));
    assert_eq!(review.brief, brief);
}

#[test]
fn a_stage_whose_lock_is_held_is_passed_over() {
    let mut fx = Fx::new(vec![unit("u1", Lane::Haiku, &["src/a"])]);
    fx.ports.held.borrow_mut().insert("u1".into());
    let file = fx.work.join("units").join(STAGE).join("queue.json");
    let before = fs::read(&file).unwrap();
    let _holder = stage_admission::lock(&fx.work, STAGE).unwrap();
    let (state, stage) = (&mut fx.state, &fx.stage);
    let passed = stage_pass(&fx.ports, state, &fx.work, &fx.repo, stage, SESSION, at(0));
    assert!(passed.is_err());
    assert_eq!(fs::read(&file).unwrap(), before);
}

#[test]
fn a_queue_dropped_by_a_reset_stays_dropped() {
    let mut fx = Fx::new(vec![unit("u1", Lane::Haiku, &["src/a"])]);
    queue::discard(&fx.work, STAGE).unwrap();
    assert_eq!(fx.pass(0), StagePassReport::default());
    assert_eq!(queue::load(&fx.work, STAGE).unwrap(), None);
}

#[test]
fn a_native_success_with_a_check_goes_to_checking() {
    let mut checked = unit("u1", Lane::CodexTerra, &["src/a"]);
    checked.check = vec![AcceptanceCriterion::Simple("true".into())];
    let mut fx = Fx::new(vec![checked]);
    fx.start_native("u1");
    fx.end_native("u1", Outcome::Succeeded, "done");
    fx.pass(7);
    let entry = fx.get("u1");
    assert_eq!(entry.state, UnitState::Ended);
    assert_eq!(entry.verdict, Some(Verdict::Checking));
    let run = attempt::load_check_run(&fx.work, STAGE, "u1", 1).unwrap();
    let run = run.unwrap();
    assert_eq!((run.commands.len(), run.worker_ended_at), (1, at(7)));
    assert!(fx.reviews().is_empty());
}

#[test]
fn a_tick_cut_short_after_submission_submits_the_check_once() {
    let mut checked = unit("u1", Lane::Haiku, &["src/a"]);
    checked.check = vec![AcceptanceCriterion::Simple("./check.sh".into())];
    let mut fx = Fx::new(vec![checked]);
    fx.start_claude("u1");
    fx.end_claude(&[("u1", ClaudeEnd::Returned)]);
    let before = fx.get("u1");
    fx.pass(0);
    let job_id = fx.ports.submitted.borrow()[0].0.clone();
    let mut running = ended_result(TestState::Running, None, at(0), at(0));
    running.finished_at = None;
    fx.ports
        .results
        .borrow_mut()
        .insert(job_id.clone(), running);

    // The queue write is lost: the entry is still started on the next tick.
    fx.edit("u1", |entry| *entry = before);
    fx.end_claude(&[("u1", ClaudeEnd::Returned)]);
    fx.pass(5);

    assert_eq!(fx.ports.submitted.borrow().len(), 1);
    let run = attempt::load_check_run(&fx.work, STAGE, "u1", 1).unwrap();
    let run = run.unwrap();
    assert_eq!(run.commands[0].job_id.as_deref(), Some(job_id.as_str()));
    assert_eq!(run.worker_ended_at, at(0));
}

/// `u1` runs on a Claude worker whose transcript is more than two read windows
/// long and ends on a throttle at `at(-4)`.
fn long_throttled_worker() -> Fx {
    let fx = Fx::new(vec![unit("u1", Lane::Haiku, &["src/a"])]);
    fx.start_claude("u1");
    let dir = fx.work.join(SESSION).join("subagents");
    fs::create_dir_all(&dir).unwrap();
    let transcript = dir.join("agent-agent-u1.jsonl");
    let filler = format!("{{\"type\":\"user\",\"text\":\"{}\"}}\n", "x".repeat(1000));
    let rows = 2 * MAX_CLAUDE_READ_BYTES as usize / filler.len() + 1;
    let error = serde_json::json!({
        "type": "assistant",
        "timestamp": at(-4).to_rfc3339(),
        "isApiErrorMessage": true,
        "error": "server_error",
        "message": {"content": [{"type": "text", "text": "API Error: 529 Overloaded"}]},
    });
    fs::write(&transcript, format!("{}{error}\n", filler.repeat(rows))).unwrap();
    let worker = ClaudeWorker {
        transcript,
        parent_session_id: SESSION.into(),
    };
    fx.ports
        .workers
        .borrow_mut()
        .insert("agent-u1".into(), worker);
    fx
}

#[test]
fn an_ended_workers_transcript_is_read_to_its_end_before_the_end_is_settled() {
    let mut fx = long_throttled_worker();
    fx.end_claude(&[("u1", ClaudeEnd::Failed("ended on an API error".into()))]);
    let report = fx.pass(0);
    let throttle = signal(Implementer::Claude, -4, ThrottleSource::ClaudeApiError);
    assert_eq!(report.signals, [throttle]);
    assert_eq!(fx.get("u1").attempts[0].end, AttemptEnd::Throttled);
}

#[test]
fn a_running_workers_transcript_is_read_one_window_a_tick() {
    let mut fx = long_throttled_worker();
    assert!(fx.pass(0).signals.is_empty());
    assert!(fx.pass(5).signals.is_empty());
    assert_eq!(fx.pass(10).signals.len(), 1);
}
