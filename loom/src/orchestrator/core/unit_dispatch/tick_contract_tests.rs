//! Contracts of stage dispatch; written by its contract writer.
//!
//! The scheduler's tick, driven over a private double of its ports: which
//! entries one placement starts, what a restart may not repeat, when a failed
//! check is charged, and what a reviewer is told.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Result;
use chrono::{DateTime, Duration, TimeZone, Utc};
use tempfile::TempDir;

use super::check_jobs::drive_checks;
use super::fill_queue;
use super::place_pass::{place_pass, PlaceSite};
use super::ports::{ClaudeWorker, NativeStart, SubmitAnswer, UnitPorts};
use super::stage_pass::{stage_pass, StagePassReport};
use super::UnitTickState;
use crate::fs::stage_store::create_stage;
use crate::host_verify::test_jobs::{TestRequest, TestResult, TestState};
use crate::models::stage::units::{Lane, UnitFacts, UnitSpec};
use crate::models::stage::{
    AcceptanceCriterion, Implementer, Implementers, Stage, StageStatus, StageType,
};
use crate::native_worker::admission::AdmissionOutcome;
use crate::native_worker::index::fold;
use crate::native_worker::model::{
    CancelRequest, EventRecord, NativeEvent, NativeManifest, NativeUnitState, Outcome, Ownership,
    Phase, Provider,
};
use crate::quota::{ProviderQuota, QuotaSnapshot};
use crate::unit_claims::{self, AmendedClaims, ClaimState, UnitClaim, UnitClaims};
use crate::units::admission::{self, AdmissionState, Ceilings, ProviderAdmission, TickFacts};
use crate::units::bind::BindReport;
use crate::units::lane::{self, Starts};
use crate::units::place::{PlaceView, Placement, ProviderView};
use crate::units::queue::{
    self, AttemptEnd, AttemptRecord, QueueEntry, UnitKind, UnitQueue, UnitState, Verdict, Worker,
};
use crate::units::throttle::ClaudeRead;
use crate::units::token;
use crate::units::waits::{self, ShiftReason, WaitReason, WaitTotal};

const STAGE: &str = "dispatch-contracts";
const SESSION: &str = "session-lead";
const PLAN: &str = "plan-a";
const ALL_LANES: [Implementer; 3] = [Implementer::Claude, Implementer::Codex, Implementer::Agy];

/// Recorded output of a run whose one test failed, and the command it stands for.
const RUNNER_COMMAND: &str = "cargo test --lib";
const RUNNER_STDOUT: &str =
    include_str!("../../../testrun/fixtures/cargo-test/one-fail.nocolor.stdout");
const RUNNER_STDERR: &str =
    include_str!("../../../testrun/fixtures/cargo-test/one-fail.nocolor.stderr");
const RUNNER_FAILED_TEST: &str = "tests::beta_fails";

/// `secs` after the scenario's start.
fn at(secs: i64) -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 3, 4, 5, 0, 0)
        .single()
        .expect("fixed test time")
        + Duration::seconds(secs)
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

/// A private double of the tick's ports. Its placement rule is the least that
/// a tick can be tested with: a forced answer, else the ceiling, else the limit.
#[derive(Default)]
struct Double {
    units: RefCell<Option<Vec<UnitSpec>>>,
    native: RefCell<HashMap<String, NativeUnitState>>,
    /// What `native_since` answers, and the arguments it was asked with.
    since_answer: RefCell<Option<String>>,
    since_asked: RefCell<Vec<(String, DateTime<Utc>)>>,
    submitted: RefCell<Vec<(String, TestRequest)>>,
    /// Submissions whose id no check-run file held when they were made.
    unstored: RefCell<Vec<String>>,
    finished: RefCell<HashMap<String, (TestResult, String, String)>>,
    due: RefCell<Vec<String>>,
    changed: RefCell<Vec<String>>,
    families: RefCell<HashMap<String, String>>,
    admitted: RefCell<Vec<NativeStart>>,
    codex_missing: Cell<bool>,
    forced: RefCell<HashMap<String, Placement>>,
    ticks: RefCell<Vec<TickFacts>>,
    views: RefCell<Vec<PlaceView>>,
    /// `apply_tick` sets a working limit of one on a provider with a signal.
    limit_on_signal: Cell<bool>,
}

impl UnitPorts for Double {
    fn held_units(&self, _: &Path, _: &str) -> Result<HashSet<String>> {
        Ok(HashSet::new())
    }
    fn effective_units(&self, _: &Path, stage: &Stage) -> Result<Vec<UnitSpec>> {
        let set = self.units.borrow().clone();
        Ok(set.unwrap_or_else(|| stage.unit_record.units.clone()))
    }
    fn bind_starts(
        &self,
        _: &Path,
        _: &str,
        _: &str,
        _: &UnitQueue,
        _: DateTime<Utc>,
    ) -> Result<BindReport> {
        Ok(BindReport::default())
    }
    fn apply_report(&self, _: &mut UnitQueue, _: &BindReport) {}
    fn give_back(&self, _: &Path, _: &str, _: &str) -> Result<bool> {
        Ok(false)
    }
    fn claimed_at(&self, _: &Path, _: &str, _: &str) -> Result<Option<DateTime<Utc>>> {
        Ok(None)
    }
    fn claude_worker(&self, _: &Path, _: &str, _: &str, _: &str) -> Option<ClaudeWorker> {
        None
    }
    fn claude_rows(&self, _: &ClaudeWorker, _: &str, offset: u64) -> Result<ClaudeRead> {
        Ok(ClaudeRead {
            signals: Vec::new(),
            offset,
        })
    }
    fn native_unit(
        &self,
        _: &Path,
        _: &str,
        invocation_id: &str,
    ) -> Result<Option<(NativeUnitState, Option<CancelRequest>)>> {
        let state = self.native.borrow().get(invocation_id).cloned();
        Ok(state.map(|state| (state, None)))
    }
    fn report_tail(&self, _: &Path, _: &str, _: &str, _: &QueueEntry) -> Option<String> {
        None
    }
    fn native_since(
        &self,
        _: &Path,
        _: &str,
        unit_id: &str,
        since: DateTime<Utc>,
    ) -> Result<Option<String>> {
        self.since_asked
            .borrow_mut()
            .push((unit_id.to_string(), since));
        Ok(self.since_answer.borrow().clone())
    }
    fn submit_test(
        &self,
        work_dir: &Path,
        job_id: &str,
        request: TestRequest,
    ) -> Result<SubmitAnswer> {
        if !check_files(work_dir)
            .iter()
            .any(|text| text.contains(job_id))
        {
            self.unstored.borrow_mut().push(job_id.to_string());
        }
        self.submitted
            .borrow_mut()
            .push((job_id.to_string(), request));
        Ok(SubmitAnswer::Queued)
    }
    fn load_test(&self, _: &Path, _: &str, job_id: &str) -> Result<Option<TestResult>> {
        if let Some((result, _, _)) = self.finished.borrow().get(job_id) {
            return Ok(Some(result.clone()));
        }
        let known = self.submitted.borrow().iter().any(|(id, _)| id == job_id);
        Ok(known.then(|| job_result(TestState::Running, None, None, None)))
    }
    fn test_log_tail(
        &self,
        _: &Path,
        _: &str,
        job_id: &str,
        _: &TestResult,
        _: usize,
    ) -> Result<String> {
        let finished = self.finished.borrow();
        let (_, stdout, stderr) = finished.get(job_id).expect("log of a finished job");
        Ok(format!("{stdout}{stderr}"))
    }
    fn test_streams(&self, _: &Path, _: &str, job_id: &str) -> Result<Option<(String, String)>> {
        let finished = self.finished.borrow();
        Ok(finished
            .get(job_id)
            .map(|(_, stdout, stderr)| (stdout.clone(), stderr.clone())))
    }
    fn due_files(&self, _: &Path, _: &Stage) -> Result<Vec<String>> {
        Ok(self.due.borrow().clone())
    }
    fn family_record(
        &self,
        _: &Path,
        _: &Stage,
        entry: &QueueEntry,
        _: &[String],
    ) -> Option<String> {
        self.families.borrow().get(&entry.id).cloned()
    }
    fn changed_paths(&self, _: &Path, _: &Stage) -> Result<Vec<String>> {
        Ok(self.changed.borrow().clone())
    }
    fn admit_unit(
        &self,
        _: &Path,
        _: &Stage,
        unit: &NativeStart,
    ) -> Result<AdmissionOutcome, String> {
        let mut admitted = self.admitted.borrow_mut();
        admitted.push(unit.clone());
        let invocation_id = format!("inv-{}-{}", unit.unit_id, admitted.len());
        let state = native_state(&unit.unit_id, &invocation_id, unit.provider);
        self.native
            .borrow_mut()
            .insert(invocation_id.clone(), state);
        Ok(AdmissionOutcome::Admitted { invocation_id })
    }
    fn contract_writer_out(&self, _: &Path, _: &Stage) -> bool {
        false
    }
    fn lanes_available(&self) -> (bool, bool) {
        (!self.codex_missing.get(), true)
    }
    fn quota(&self, _: &Path) -> QuotaSnapshot {
        QuotaSnapshot::default()
    }
    fn provider_view(
        &self,
        _: Option<&ProviderQuota>,
        _: i64,
        _: f64,
        lane_available: bool,
        count: usize,
        state: &ProviderAdmission,
    ) -> ProviderView {
        ProviderView {
            lane_available,
            count,
            ceiling: state.ceiling,
            limit: state.limit,
            under_pressure: false,
            used_percent: None,
        }
    }
    fn place(&self, entry: &QueueEntry, _: &Implementers, view: &PlaceView) -> Placement {
        self.views.borrow_mut().push(view.clone());
        if let Some(forced) = self.forced.borrow().get(&entry.id) {
            return *forced;
        }
        let own = view.of(entry.lane.provider());
        if own.ceiling.is_some_and(|bound| own.count >= bound) {
            return Placement::Wait(Some(WaitReason::Ceiling));
        }
        if own.limit.is_some_and(|bound| own.count >= bound) {
            return Placement::Wait(Some(WaitReason::WorkingLimit));
        }
        Placement::Admit {
            lane: entry.lane,
            shift: None,
        }
    }
    fn fresh_admission(&self, ceilings: &Ceilings) -> AdmissionState {
        self.apply_ceilings(&AdmissionState::default(), ceilings)
    }
    fn apply_ceilings(&self, state: &AdmissionState, ceilings: &Ceilings) -> AdmissionState {
        let mut next = state.clone();
        for provider in ALL_LANES {
            next.of_mut(provider).ceiling = ceilings.of(provider).filter(|bound| *bound > 0);
        }
        next
    }
    fn apply_tick(&self, state: &AdmissionState, facts: &TickFacts) -> AdmissionState {
        self.ticks.borrow_mut().push(facts.clone());
        let mut next = state.clone();
        if self.limit_on_signal.get() {
            for signal in &facts.throttles {
                next.of_mut(signal.provider).limit = Some(1);
            }
        }
        next
    }
}

impl Double {
    /// The ids of the submissions of `command`, oldest first.
    fn jobs_of(&self, command: &str) -> Vec<String> {
        let submitted = self.submitted.borrow();
        let of_command = submitted.iter().filter(|(_, job)| job.command == command);
        of_command.map(|(id, _)| id.clone()).collect()
    }

    fn submissions(&self) -> usize {
        self.submitted.borrow().len()
    }

    /// Gives the newest submission its result: `(exit code, stdout, stderr)`
    /// over the span `(start, end)`.
    fn finish_newest(&self, outcome: (i32, &str, &str), span: (i64, i64)) {
        let submitted = self.submitted.borrow();
        let (id, _) = submitted.last().expect("a submitted job");
        self.finish(id, outcome, span);
    }

    fn finish(&self, job_id: &str, (exit, out, err): (i32, &str, &str), span: (i64, i64)) {
        let result = job_result(
            TestState::Exited,
            Some(exit),
            Some(at(span.0)),
            Some(at(span.1)),
        );
        let kept = (result, out.to_string(), err.to_string());
        self.finished.borrow_mut().insert(job_id.to_string(), kept);
    }

    /// The invocation ended with success and its processes are gone.
    fn end_native(&self, invocation_id: &str) {
        let mut native = self.native.borrow_mut();
        let state = native.get_mut(invocation_id).expect("a known invocation");
        state.phase = Phase::Terminal;
        state.outcome = Some(Outcome::Succeeded);
        state.ownership = Ownership::Released;
    }
}

fn job_result(
    state: TestState,
    exit_code: Option<i32>,
    started_at: Option<DateTime<Utc>>,
    finished_at: Option<DateTime<Utc>>,
) -> TestResult {
    TestResult {
        state,
        exit_code,
        started_at,
        finished_at,
        duration_ms: None,
        waited_ms: 0,
        output: String::new(),
        log: None,
        reason: None,
    }
}

/// The text of every check-run file of the stage, by file name.
fn check_files(work: &Path) -> Vec<String> {
    let Ok(dir) = fs::read_dir(work.join("units").join(STAGE).join("checks")) else {
        return Vec::new();
    };
    dir.map(|item| item.expect("check-run file").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .map(|path| fs::read_to_string(path).expect("read check run"))
        .collect()
}

/// A running invocation, built by the fold the daemon reads states with.
fn native_state(unit_id: &str, invocation_id: &str, provider: Implementer) -> NativeUnitState {
    let manifest = NativeManifest {
        v: 1,
        stage_id: STAGE.to_string(),
        unit_id: unit_id.to_string(),
        invocation_id: invocation_id.to_string(),
        owner_session_id: SESSION.to_string(),
        workspace_root: PathBuf::from("worktree"),
        brief_path: PathBuf::from("brief.md"),
        brief_sha256: String::new(),
        model: "model".to_string(),
        effort: "high".to_string(),
        deadline_secs: 1500,
        created_at: at(-100),
        provider: match provider {
            Implementer::Agy => Provider::Agy,
            _ => Provider::Codex,
        },
        subagents: false,
        subagents_off: None,
    };
    let turn = NativeEvent::TurnStarted {
        turn_id: "turn-1".to_string(),
    };
    let events: Vec<EventRecord> = [(1, NativeEvent::Admitted), (2, turn)]
        .into_iter()
        .map(|(seq, event)| EventRecord {
            seq,
            at: at(-100),
            event,
        })
        .collect();
    fold(manifest, &events)
}

fn unit(id: &str, owns: &[&str]) -> UnitSpec {
    UnitSpec {
        id: id.to_string(),
        owns: strings(owns),
        creates: Vec::new(),
        changes: Vec::new(),
        brief: format!("briefs/{id}.md"),
        after: Vec::new(),
        lane: Lane::Haiku,
        effort: None,
        facts: UnitFacts::default(),
        check: Vec::new(),
        why: String::new(),
    }
}

/// A waiting implement entry on `lane`, first attempt, that owns `src/<id>`.
fn entry(id: &str, on: Lane) -> QueueEntry {
    let spec = lane::spec(on);
    let (agent_type, model) = match spec.starts {
        Starts::Agent { agent_type, model } => (Some(agent_type.to_string()), model),
        Starts::Model { id } => (None, id),
    };
    QueueEntry {
        id: id.to_string(),
        kind: UnitKind::Implement,
        lane: on,
        agent_type,
        model: Some(model.to_string()),
        effort: Some(spec.effort.to_string()),
        brief: format!("briefs/{id}.md"),
        plan_brief: format!("briefs/{id}.md"),
        after: Vec::new(),
        owns: vec![format!("src/{id}")],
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

/// `entry` with its native worker out since `since`.
fn started_native(id: &str, on: Lane, since: i64, double: &Double) -> QueueEntry {
    let invocation_id = format!("inv-{id}");
    let state = native_state(id, &invocation_id, on.provider());
    double
        .native
        .borrow_mut()
        .insert(invocation_id.clone(), state);
    QueueEntry {
        state: UnitState::Started,
        started_at: Some(at(since)),
        worker: Some(Worker::Native { invocation_id }),
        ..entry(id, on)
    }
}

/// A native entry that returned with success and has `command` as its check.
fn returned_with_check(id: &str, command: &str, since: i64, double: &Double) -> QueueEntry {
    let checked = QueueEntry {
        check: vec![AcceptanceCriterion::Simple(command.to_string())],
        ..started_native(id, Lane::CodexTerra, since, double)
    };
    double.end_native(&format!("inv-{id}"));
    checked
}

fn start_claude(entry: &mut QueueEntry, since: i64) {
    entry.state = UnitState::Started;
    entry.started_at = Some(at(since));
    entry.worker = Some(Worker::Claude {
        agent_id: format!("agent-{}", entry.id),
    });
}

/// The entry's worker returned at `ended` and the entry passed.
fn pass(entry: &mut QueueEntry, ended: i64) {
    entry.state = UnitState::Ended;
    entry.verdict = Some(Verdict::Passed);
    entry.attempts.push(AttemptRecord {
        attempt: entry.attempt,
        lane: entry.lane.as_str().to_string(),
        started_at: entry.started_at,
        ended_at: at(ended),
        end: AttemptEnd::Passed,
        evidence: None,
    });
}

/// `<tmp>/repo/.loom/work` with one executing stage and its worktree.
struct Fx {
    _tmp: TempDir,
    repo: PathBuf,
    work: PathBuf,
    stage: Stage,
}

impl Fx {
    fn new(implementers: &[Implementer], working_dir: Option<&str>, units: Vec<UnitSpec>) -> Self {
        let tmp = TempDir::new().expect("temp dir");
        let repo = tmp.path().canonicalize().expect("canonical").join("repo");
        let work = repo.join(".loom").join("work");
        let worktree = repo.join(".worktrees").join(STAGE);
        fs::create_dir_all(&work).expect("work dir");
        fs::create_dir_all(worktree.join("briefs")).expect("briefs dir");
        fs::create_dir_all(worktree.join(working_dir.unwrap_or("."))).expect("working dir");
        let mut stage = Stage {
            id: STAGE.to_string(),
            name: STAGE.to_string(),
            stage_type: StageType::Standard,
            status: StageStatus::Executing,
            session: Some(SESSION.to_string()),
            worktree: Some(STAGE.to_string()),
            working_dir: working_dir.map(str::to_string),
            implementers: Implementers::new(implementers.to_vec()),
            ..Stage::default()
        };
        stage.unit_record.units = units;
        create_stage(&stage, &work).expect("stage record");
        Self {
            _tmp: tmp,
            repo,
            work,
            stage,
        }
    }

    fn licensing_all() -> Self {
        Self::new(&ALL_LANES, None, Vec::new())
    }

    /// Adds entries to the queue, each with its brief in the worktree.
    fn push(&self, entries: Vec<QueueEntry>) {
        let briefs = self.repo.join(".worktrees").join(STAGE);
        for entry in &entries {
            let text = format!("Brief of {}.\n", entry.id);
            fs::write(briefs.join(&entry.plan_brief), text).expect("brief");
        }
        queue::update(&self.work, STAGE, |queue| {
            queue.units.extend(entries);
            Ok(())
        })
        .expect("seed the queue");
    }

    fn edit(&self, id: &str, change: impl FnOnce(&mut QueueEntry)) {
        queue::update(&self.work, STAGE, |queue| {
            let found = queue.units.iter_mut().find(|entry| entry.id == id);
            change(found.expect("entry to edit"));
            Ok(())
        })
        .expect("edit the queue");
    }

    fn entries(&self) -> Vec<QueueEntry> {
        let queue = queue::load(&self.work, STAGE).expect("readable queue");
        queue.expect("queue file").units
    }

    fn get(&self, id: &str) -> QueueEntry {
        let found = self.entries().into_iter().find(|entry| entry.id == id);
        found.unwrap_or_else(|| panic!("no entry {id}"))
    }

    fn queue_bytes(&self) -> Vec<u8> {
        fs::read(self.work.join("units").join(STAGE).join("queue.json")).expect("queue file")
    }

    fn pass_stage(&self, double: &Double, state: &mut UnitTickState, secs: i64) -> StagePassReport {
        let (work, repo) = (self.work.as_path(), self.repo.as_path());
        stage_pass(double, state, work, repo, &self.stage, SESSION, at(secs)).expect("stage pass")
    }

    fn place(
        &self,
        double: &Double,
        state: &mut UnitTickState,
        report: StagePassReport,
        secs: i64,
    ) {
        let stages = [(self.stage.clone(), SESSION.to_string())];
        let (work, repo) = (self.work.as_path(), self.repo.as_path());
        place_pass(
            double,
            state,
            PlaceSite {
                work_dir: work,
                repo_root: repo,
                plan_id: PLAN,
            },
            &stages,
            &[report],
            at(secs),
        )
        .expect("place pass");
    }

    /// One placement with nothing read by a stage pass.
    fn place_alone(&self, double: &Double, state: &mut UnitTickState, secs: i64) {
        self.place(double, state, StagePassReport::default(), secs);
    }

    /// One whole tick over the one stage.
    fn tick(&self, double: &Double, state: &mut UnitTickState, secs: i64) {
        let report = self.pass_stage(double, state, secs);
        self.place(double, state, report, secs);
    }
}

fn numbered(count: usize, on: Lane) -> Vec<QueueEntry> {
    (1..=count).map(|n| entry(&format!("u{n}"), on)).collect()
}

#[test]
fn twelve_independent_units_start_on_the_first_tick() {
    let fx = Fx::licensing_all();
    let double = Double::default();
    fx.push(numbered(12, Lane::Haiku));
    fx.place_alone(&double, &mut UnitTickState::default(), 0);
    let tokens = token::admitted(&fx.work, STAGE).expect("admitted tokens");
    let named: HashSet<String> = tokens.into_iter().map(|token| token.unit_id).collect();
    let expected: HashSet<String> = (1..=12).map(|n| format!("u{n}")).collect();
    assert_eq!(named, expected, "haiku: one token per unit");
    for entry in fx.entries() {
        assert_eq!(entry.state, UnitState::Admitted, "haiku: {}", entry.id);
    }

    for on in [Lane::AgyHelium, Lane::CodexTerra] {
        let fx = Fx::licensing_all();
        let double = Double::default();
        fx.push(numbered(12, on));
        fx.place_alone(&double, &mut UnitTickState::default(), 0);
        let admitted = double.admitted.borrow();
        let named: HashSet<String> = admitted.iter().map(|start| start.unit_id.clone()).collect();
        assert_eq!(admitted.len(), 12, "{on:?}: native admissions");
        assert_eq!(named, expected, "{on:?}: one admission per unit");
        for start in admitted.iter() {
            assert_eq!(start.provider, on.provider(), "{on:?}: {}", start.unit_id);
        }
        for entry in fx.entries() {
            assert_eq!(entry.state, UnitState::Started, "{on:?}: {}", entry.id);
        }
    }
}

/// The record of an amend that gave `u1` other paths.
fn amend(fx: &Fx, owns: &str) {
    let amended = AmendedClaims {
        owns: strings(&[owns]),
        creates: Vec::new(),
        changes: Vec::new(),
    };
    let claim = UnitClaim {
        state: ClaimState::Resolved,
        failures: Vec::new(),
        amended: Some(amended),
        brief: "briefs/u1.md".to_string(),
    };
    let claims = UnitClaims {
        stage_id: STAGE.to_string(),
        units: BTreeMap::from([("u1".to_string(), claim)]),
        notes: Vec::new(),
    };
    unit_claims::save(&fx.work, &claims).expect("claims record");
}

#[test]
fn an_amended_units_owns_reach_its_queued_entry() {
    let cases = [
        (None, "src/b", "src/a", "src/b"),
        (Some("web"), "src/cart/**", "web/src/a", "web/src/cart/**"),
    ];
    for (working_dir, amended, filled, expected) in cases {
        let units = vec![unit("u1", &["src/a"])];
        let fx = Fx::new(&ALL_LANES, working_dir, units.clone());
        amend(&fx, amended);
        let wrote = fill_queue(&fx.work, &fx.stage).expect("fill");
        assert!(wrote, "{working_dir:?}: the fill writes the queue");
        assert_eq!(fx.get("u1").owns, [expected], "{working_dir:?}: filled");

        let fx = Fx::new(&ALL_LANES, working_dir, units);
        fx.push(vec![QueueEntry {
            owns: strings(&[filled]),
            ..entry("u1", Lane::Haiku)
        }]);
        let double = Double::default();
        *double.units.borrow_mut() = Some(vec![unit("u1", &[amended])]);
        fx.pass_stage(&double, &mut UnitTickState::default(), 0);
        assert_eq!(
            fx.get("u1").owns,
            [expected],
            "{working_dir:?}: amended after the fill"
        );
    }
}

fn waiting_ids(fx: &Fx) -> Vec<String> {
    let entries = fx.entries().into_iter();
    entries
        .filter(|entry| entry.state == UnitState::Waiting)
        .map(|entry| entry.id)
        .collect()
}

#[test]
fn codex_ceiling_six_admits_six_and_the_seventh_waits() {
    let fx = Fx::licensing_all();
    let double = Double::default();
    let mut state = UnitTickState::default();
    state.limits.ceilings = Ceilings {
        codex: Some(6),
        ..Ceilings::default()
    };
    fx.push(numbered(7, Lane::CodexTerra));

    fx.place_alone(&double, &mut state, 0);
    assert_eq!(double.admitted.borrow().len(), 6, "first pass: admissions");
    let waiting = waiting_ids(&fx);
    assert_eq!(waiting.len(), 1, "first pass: waiting {waiting:?}");
    let seventh = waiting[0].clone();
    assert_eq!(fx.get(&seventh).ready_since, Some(at(0)), "wait begins");

    fx.place_alone(&double, &mut state, 30);
    assert_eq!(double.admitted.borrow().len(), 6, "no room: admissions");
    assert_eq!(fx.get(&seventh).ready_since, Some(at(0)), "wait goes on");
    let facts = double.ticks.borrow().last().cloned().expect("tick facts");
    assert!(
        facts.codex.waiting_for_room,
        "a Codex entry waits: {facts:?}"
    );
    assert_eq!(facts.codex.count, 6, "Codex workers out: {facts:?}");
    assert!(!facts.claude.waiting_for_room, "no Claude entry: {facts:?}");

    let done = fx.entries().into_iter().find(|e| e.id != seventh);
    let done = done.expect("a started entry").id;
    fx.edit(&done, |entry| pass(entry, 60));
    fx.place_alone(&double, &mut state, 90);
    assert_eq!(double.admitted.borrow().len(), 7, "room: admissions");
    assert_eq!(fx.get(&seventh).state, UnitState::Started, "room: state");
    let codex = waits::load(&fx.work, PLAN).expect("waits file").codex;
    let one_wait = WaitTotal { secs: 90, count: 1 };
    assert_eq!(codex.behind_ceiling, one_wait, "wait behind the ceiling");
    assert_eq!(codex.behind_limit, WaitTotal::default(), "no limit stood");
}

/// Runs `drive_checks` as a daemon does that has just started.
fn drive_after_restart(fx: &Fx, double: &Double, secs: i64) -> Vec<String> {
    queue::update(&fx.work, STAGE, |queue| {
        let warned = &mut HashSet::new();
        drive_checks(
            double,
            warned,
            &fx.work,
            &fx.stage,
            &fx.repo,
            queue,
            at(secs),
        )
    })
    .expect("drive checks")
}

fn a_restart_submits_no_check_twice() {
    let fx = Fx::new(&ALL_LANES, Some("web"), Vec::new());
    let double = Double::default();
    fx.push(vec![QueueEntry {
        state: UnitState::Ended,
        verdict: Some(Verdict::Checking),
        started_at: Some(at(-60)),
        check: vec![AcceptanceCriterion::Simple("./check.sh".to_string())],
        ..entry("u1", Lane::Haiku)
    }]);

    assert!(
        drive_after_restart(&fx, &double, 0).is_empty(),
        "no verdict"
    );
    assert_eq!(double.jobs_of("./check.sh").len(), 1, "one submission");
    let request = double.submitted.borrow()[0].1.clone();
    assert_eq!(request.dir, Path::new("web"), "the stage's directory");
    let unstored = double.unstored.borrow().clone();
    assert!(
        unstored.is_empty(),
        "ids not on disk at submit: {unstored:?}"
    );

    assert!(drive_after_restart(&fx, &double, 5).is_empty(), "running");
    assert_eq!(double.submissions(), 1, "a restart submits nothing twice");
    double.finish_newest((0, "", ""), (1, 6));
    let settled = drive_after_restart(&fx, &double, 10);
    assert_eq!(settled, ["u1"], "the verdict is read from the stored id");
    assert_eq!(fx.get("u1").verdict, Some(Verdict::Passed), "verdict");
    assert_eq!(double.submissions(), 1, "still one submission");
}

fn a_second_fill_leaves_the_queue_alone() {
    let units = vec![unit("u1", &["src/a"]), unit("u2", &["src/b"])];
    let fx = Fx::new(&ALL_LANES, None, units);
    assert!(fill_queue(&fx.work, &fx.stage).expect("fill"), "first fill");
    assert_eq!(fx.entries().len(), 2, "one entry per unit");
    fx.edit("u1", |entry| start_claude(entry, 1));
    let before = fx.queue_bytes();
    let again = fill_queue(&fx.work, &fx.stage).expect("second fill");
    assert!(!again, "a second fill writes nothing");
    assert_eq!(fx.queue_bytes(), before, "the queue file is unchanged");
}

fn a_start_cut_short_is_finished_once(earlier: Option<&str>) {
    let fx = Fx::licensing_all();
    let double = Double::default();
    if let Some(invocation_id) = earlier {
        let state = native_state("u1", invocation_id, Implementer::Codex);
        let mut native = double.native.borrow_mut();
        native.insert(invocation_id.to_string(), state);
        drop(native);
        double.end_native(invocation_id);
        *double.since_answer.borrow_mut() = Some(invocation_id.to_string());
    }
    fx.push(vec![QueueEntry {
        state: UnitState::Admitted,
        started_at: Some(at(-20)),
        ..entry("u1", Lane::CodexTerra)
    }]);
    fx.place_alone(&double, &mut UnitTickState::default(), 0);

    let asked = double.since_asked.borrow().clone();
    let expected = [("u1".to_string(), at(-20))];
    assert_eq!(asked, expected, "{earlier:?}: looks from the decided start");
    let started = usize::from(earlier.is_none());
    assert_eq!(
        double.admitted.borrow().len(),
        started,
        "{earlier:?}: starts"
    );
    let entry = fx.get("u1");
    assert_eq!(entry.state, UnitState::Started, "{earlier:?}: state");
    let Some(Worker::Native { invocation_id }) = entry.worker else {
        panic!("{earlier:?}: worker {:?}", entry.worker);
    };
    if let Some(earlier) = earlier {
        assert_eq!(invocation_id, earlier, "the invocation that already ran");
    }
}

#[test]
fn check_job_ids_survive_a_daemon_restart() {
    a_restart_submits_no_check_twice();
    a_second_fill_leaves_the_queue_alone();
    a_start_cut_short_is_finished_once(Some("inv-before-the-restart"));
    a_start_cut_short_is_finished_once(None);
}

fn own_failures(entry: &QueueEntry) -> usize {
    let records = entry.attempts.iter();
    records
        .filter(|record| record.end == AttemptEnd::OwnFailure)
        .count()
}

/// One confirmation run that writer `w<round>` overlaps, from the tick that
/// submits it to the tick that reads its result.
fn overlapped_confirmation(fx: &Fx, double: &Double, state: &mut UnitTickState, round: i64) {
    let start = round * 100;
    let writer = format!("w{round}");
    fx.push(vec![QueueEntry {
        kind: UnitKind::Fix,
        ..entry(&writer, Lane::Haiku)
    }]);
    fx.tick(double, state, start);
    let submitted = usize::try_from(round).expect("round") + 1;
    assert_eq!(double.submissions(), submitted, "round {round}: one rerun");
    let placed = fx.get(&writer).state;
    assert_eq!(
        placed,
        UnitState::Admitted,
        "round {round}: writer held back"
    );

    fx.edit(&writer, |entry| {
        start_claude(entry, start + 10);
        pass(entry, start + 20);
    });
    let output = format!("failure-of-rerun-{round}\n");
    double.finish_newest((1, &output, ""), (start + 5, start + 30));
    fx.tick(double, state, start + 40);
}

#[test]
fn three_void_confirmations_leave_the_entry_undecided() {
    let fx = Fx::licensing_all();
    let double = Double::default();
    let mut state = UnitTickState::default();
    let mut other = entry("w0", Lane::Haiku);
    start_claude(&mut other, -50);
    let checked = returned_with_check("u1", "./check.sh", -60, &double);
    fx.push(vec![checked, other]);

    fx.tick(&double, &mut state, 0);
    assert_eq!(double.submissions(), 1, "the first run");
    double.finish_newest((1, "failure-of-the-first-run\n", ""), (1, 5));
    fx.tick(&double, &mut state, 10);
    let verdict = fx.get("u1").verdict;
    assert_eq!(verdict, Some(Verdict::Unconfirmed), "after the first run");
    assert_eq!(double.submissions(), 1, "no rerun while w0 is out");
    fx.edit("w0", |entry| pass(entry, 20));

    for round in 1..=3 {
        overlapped_confirmation(&fx, &double, &mut state, round);
        let entry = fx.get("u1");
        assert_eq!(own_failures(&entry), 0, "round {round}: {entry:?}");
    }
    for secs in [400, 500, 600] {
        fx.tick(&double, &mut state, secs);
    }
    let entry = fx.get("u1");
    assert_eq!(entry.state, UnitState::Ended, "state");
    assert_eq!(entry.verdict, Some(Verdict::Undecided), "verdict");
    assert_eq!(own_failures(&entry), 0, "charged: {:?}", entry.attempts);
    assert_eq!(entry.lane, Lane::CodexTerra, "lane");
    assert_eq!(entry.attempt, 1, "attempt number");
    assert_eq!(double.submissions(), 4, "one run and three reruns");
    let kept = check_files(&fx.work).concat();
    for output in ["failure-of-the-first-run", "failure-of-rerun-3"] {
        assert!(kept.contains(output), "{output} is not in {kept}");
    }
}

/// A runner reports the failed test while another writer is out: the failure
/// is confirmed by the stored rerun before the unit is charged.
fn a_runner_reported_failure_is_confirmed_by_name() {
    let fx = Fx::licensing_all();
    let double = Double::default();
    let mut state = UnitTickState::default();
    let failed = (101, RUNNER_STDOUT, RUNNER_STDERR);
    let mut other = entry("w0", Lane::Haiku);
    start_claude(&mut other, -50);
    let checked = returned_with_check("u1", RUNNER_COMMAND, -60, &double);
    fx.push(vec![checked, other]);

    fx.pass_stage(&double, &mut state, 0);
    double.finish_newest(failed, (1, 5));
    fx.pass_stage(&double, &mut state, 10);
    let entry = fx.get("u1");
    assert_eq!(entry.verdict, Some(Verdict::Unconfirmed), "runner: first");
    assert!(entry.attempts.is_empty(), "runner: {:?}", entry.attempts);
    assert_eq!(double.submissions(), 1, "runner: w0 is still out");

    fx.edit("w0", |entry| pass(entry, 15));
    fx.pass_stage(&double, &mut state, 20);
    assert_eq!(double.submissions(), 2, "runner: one rerun when quiet");
    let rerun = double.submitted.borrow()[1].1.command.clone();
    let run: serde_json::Value =
        serde_json::from_str(&check_files(&fx.work)[0]).expect("check run");
    let stored = run["commands"][0]["rerun"]["command"].as_str();
    assert_eq!(stored, Some(rerun.as_str()), "runner: the stored rerun");
    assert!(rerun.contains(RUNNER_FAILED_TEST), "runner: {rerun}");

    double.finish_newest(failed, (21, 25));
    fx.pass_stage(&double, &mut state, 30);
    assert_charged_once(&fx, "runner");
}

fn assert_charged_once(fx: &Fx, case: &str) {
    let entry = fx.get("u1");
    assert_eq!(own_failures(&entry), 1, "{case}: {:?}", entry.attempts);
    assert_eq!(entry.attempts.len(), 1, "{case}: {:?}", entry.attempts);
    assert_eq!(entry.state, UnitState::Waiting, "{case}: state");
    assert_eq!(entry.lane, Lane::CodexSol, "{case}: one rung up");
    assert_eq!(entry.attempt, 2, "{case}: attempt number");
}

fn a_flaky_failure_charges_nobody() {
    let fx = Fx::licensing_all();
    let double = Double::default();
    let mut state = UnitTickState::default();
    fx.push(vec![returned_with_check("u1", "./check.sh", -60, &double)]);
    fx.pass_stage(&double, &mut state, 0);
    double.finish_newest((1, "boom\n", ""), (1, 5));
    fx.pass_stage(&double, &mut state, 10);
    let entry = fx.get("u1");
    assert!(entry.attempts.is_empty(), "flaky: {:?}", entry.attempts);
    fx.pass_stage(&double, &mut state, 20);
    assert_eq!(double.submissions(), 2, "flaky: one rerun");

    double.finish_newest((0, "", ""), (21, 25));
    fx.pass_stage(&double, &mut state, 30);
    let entry = fx.get("u1");
    assert_eq!(entry.verdict, Some(Verdict::Passed), "flaky: verdict");
    let ends: Vec<AttemptEnd> = entry.attempts.iter().map(|record| record.end).collect();
    assert_eq!(ends, [AttemptEnd::Passed], "flaky: attempt records");
}

/// A script's failure is confirmed by the whole command. A writer that wrote
/// during the rerun voids it though its own check has no verdict yet; that
/// check alone does not void the next one.
fn a_script_failure_is_confirmed_whole() {
    let fx = Fx::licensing_all();
    let double = Double::default();
    let mut state = UnitTickState::default();
    let mut other = entry("w0", Lane::Haiku);
    start_claude(&mut other, -50);
    let checked = returned_with_check("u1", "./check.sh", -60, &double);
    fx.push(vec![checked, other]);
    fx.pass_stage(&double, &mut state, 0);
    double.finish_newest((1, "boom\n", ""), (1, 5));
    fx.pass_stage(&double, &mut state, 10);
    let entry = fx.get("u1");
    assert_eq!(entry.verdict, Some(Verdict::Unconfirmed), "script: first");
    fx.edit("w0", |entry| pass(entry, 15));
    fx.pass_stage(&double, &mut state, 20);
    let jobs = double.jobs_of("./check.sh");
    assert_eq!(jobs.len(), 2, "script: the whole command again");

    let writer = returned_with_check("w1", "./check-w1.sh", 22, &double);
    fx.push(vec![writer]);
    fx.pass_stage(&double, &mut state, 25);
    let entry = fx.get("w1");
    assert_eq!(entry.verdict, Some(Verdict::Checking), "w1: its check runs");
    assert!(entry.attempts.is_empty(), "w1: no attempt record yet");
    double.finish(&jobs[1], (1, "boom\n", ""), (21, 30));
    fx.pass_stage(&double, &mut state, 35);
    let entry = fx.get("u1");
    assert!(entry.attempts.is_empty(), "void: {:?}", entry.attempts);
    fx.pass_stage(&double, &mut state, 40);
    let jobs = double.jobs_of("./check.sh");
    assert_eq!(jobs.len(), 3, "void: submitted once more");

    let own_check = double.jobs_of("./check-w1.sh");
    assert_eq!(own_check.len(), 1, "w1: one check job");
    double.finish(&own_check[0], (0, "", ""), (26, 48));
    double.finish(&jobs[2], (1, "boom\n", ""), (41, 50));
    fx.pass_stage(&double, &mut state, 55);
    assert_charged_once(&fx, "script");
}

#[test]
fn a_failure_is_charged_only_after_a_quiet_rerun() {
    a_runner_reported_failure_is_confirmed_by_name();
    a_flaky_failure_charges_nobody();
    a_script_failure_is_confirmed_whole();
}

#[test]
fn a_unit_on_a_lane_that_cannot_start_runs_on_claude() {
    let fx = Fx::new(&[Implementer::Codex], None, Vec::new());
    let double = Double::default();
    double.codex_missing.set(true);
    let shifted = Placement::Admit {
        lane: Lane::Haiku,
        shift: Some(ShiftReason::LaneUnavailable),
    };
    double.forced.borrow_mut().insert("u1".to_string(), shifted);
    fx.push(vec![entry("u1", Lane::CodexTerra)]);
    fx.place_alone(&double, &mut UnitTickState::default(), 0);

    let views = double.views.borrow();
    assert_eq!(views.len(), 1, "one placement");
    assert!(!views[0].codex.lane_available, "the missing lane is shown");
    let tokens = token::admitted(&fx.work, STAGE).expect("admitted tokens");
    assert_eq!(tokens.len(), 1, "one token: {tokens:?}");
    assert_eq!(tokens[0].unit_id, "u1", "token's unit");
    assert_eq!(tokens[0].agent_type, "loom-software-developer", "agent");
    assert_eq!(tokens[0].model.as_deref(), Some("haiku"), "model");
    let entry = fx.get("u1");
    assert_eq!(entry.state, UnitState::Admitted, "state");
    assert_eq!(entry.lane, Lane::Haiku, "lane");
    assert!(double.admitted.borrow().is_empty(), "no native admission");
    let codex = waits::load(&fx.work, PLAN).expect("waits file").codex;
    assert_eq!(codex.shifted_unavailable, 1, "shifts away from Codex");
    let others = (codex.shifted_leading, codex.shifted_no_room);
    assert_eq!(others, (0, 0), "no other reason is counted");
}

/// The review entries of the queue and the text of the brief each names.
fn reviews(fx: &Fx) -> Vec<(QueueEntry, String)> {
    let entries = fx.entries().into_iter();
    entries
        .filter(|entry| entry.kind == UnitKind::Review)
        .map(|entry| {
            let brief = fs::read_to_string(&entry.brief).expect("review brief");
            (entry, brief)
        })
        .collect()
}

/// The one scoped review of `u1`, whose native worker has just returned.
fn scoped_review_of(fx: &Fx, double: &Double, state: &mut UnitTickState) -> (QueueEntry, String) {
    let writer = QueueEntry {
        owns: strings(&["src/a", "src/b"]),
        ..started_native("u1", Lane::CodexTerra, -60, double)
    };
    double.end_native("inv-u1");
    fx.push(vec![writer, entry("u2", Lane::Haiku)]);
    *double.due.borrow_mut() = strings(&["src/a", "src/b"]);
    *double.changed.borrow_mut() = strings(&["src/a", "src/b", "src/c"]);
    fx.pass_stage(double, state, 0);
    let mut found = reviews(fx);
    assert_eq!(found.len(), 1, "one scoped review: {found:?}");
    let (review, brief) = found.remove(0);
    let scope = strings(&["src/a", "src/b"]);
    assert_eq!(review.scope, Some(scope), "the unit's due files");
    for file in ["src/a", "src/b"] {
        assert!(brief.contains(file), "{file} is not in: {brief}");
    }
    (review, brief)
}

#[test]
fn a_native_units_review_knows_what_its_subagents_did() {
    let family = "## Subagents of this unit\n\n1 ran. It was asked to write src/b.";
    let fx = Fx::licensing_all();
    let double = Double::default();
    let mut state = UnitTickState::default();
    let mut families = double.families.borrow_mut();
    families.insert("u1".to_string(), family.to_string());
    drop(families);
    let (review, brief) = scoped_review_of(&fx, &double, &mut state);
    assert!(brief.contains(family), "the family record: {brief}");

    fx.edit("u2", |entry| {
        start_claude(entry, 1);
        pass(entry, 5);
    });
    fx.edit(&review.id, |entry| pass(entry, 8));
    fx.pass_stage(&double, &mut state, 10);
    let unscoped: Vec<(QueueEntry, String)> = reviews(&fx)
        .into_iter()
        .filter(|(entry, _)| entry.scope.is_none())
        .collect();
    assert_eq!(unscoped.len(), 1, "one unscoped review: {unscoped:?}");
    let brief = &unscoped[0].1;
    assert!(brief.contains("src/c"), "the stray path: {brief}");

    let fx = Fx::licensing_all();
    let double = Double::default();
    let (_, brief) = scoped_review_of(&fx, &double, &mut UnitTickState::default());
    let named = brief.to_lowercase().contains("subagents of this unit");
    assert!(!named, "no family, no heading: {brief}");
}

#[test]
fn a_running_native_units_throttle_sets_a_working_limit() {
    for (on, will_retry) in [(Lane::CodexTerra, true), (Lane::AgyHelium, false)] {
        let provider = on.provider();
        let fx = Fx::licensing_all();
        let double = Double::default();
        double.limit_on_signal.set(true);
        let running = started_native("u1", on, -60, &double);
        let mut native = double.native.borrow_mut();
        native.get_mut("inv-u1").expect("running unit").throttle = Some((at(-5), will_retry));
        drop(native);
        fx.push(vec![running, entry("u2", on)]);
        fx.tick(&double, &mut UnitTickState::default(), 0);

        let ticks = double.ticks.borrow();
        assert_eq!(ticks.len(), 1, "{on:?}: one tick's facts");
        let signals: Vec<_> = ticks[0]
            .throttles
            .iter()
            .map(|signal| (signal.provider, signal.at))
            .collect();
        assert_eq!(signals, [(provider, at(-5))], "{on:?}: signals");
        assert_eq!(ticks[0].of(provider).count, 1, "{on:?}: count");
        assert_eq!(fx.get("u1").state, UnitState::Started, "{on:?}: runs on");
        assert_eq!(fx.get("u2").state, UnitState::Waiting, "{on:?}: waits");
        assert!(double.admitted.borrow().is_empty(), "{on:?}: admissions");
        let saved = admission::load(&fx.work).expect("readable admission file");
        let saved = saved.expect("admission.json");
        assert_eq!(saved.of(provider).limit, Some(1), "{on:?}: saved limit");
    }
}
