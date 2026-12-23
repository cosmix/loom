//! A fake of UnitPorts for the scheduler's tests (worker w3).

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::Path;

use anyhow::Result;
use chrono::{DateTime, Utc};

use crate::host_verify::test_jobs::{TestRequest, TestResult, TestState};
use crate::models::stage::units::UnitSpec;
use crate::models::stage::{Implementer, Implementers, Stage};
use crate::native_worker::admission::AdmissionOutcome;
use crate::native_worker::index::fold;
use crate::native_worker::model::{
    CancelRequest, EventRecord, NativeEvent, NativeManifest, NativeUnitState, Provider,
    NATIVE_DEADLINE_SECS,
};
use crate::quota::QuotaSnapshot;
use crate::units::admission::{AdmissionState, Ceilings, ProviderAdmission, TickFacts};
use crate::units::attempt::tail;
use crate::units::bind::BindReport;
use crate::units::place::{PlaceView, Placement, ProviderView};
use crate::units::queue::{QueueEntry, UnitQueue, UnitState, Worker};
use crate::units::throttle::{ClaudeRead, ThrottleSignal};
use crate::units::waits::WaitReason;

use super::ports::{ClaudeWorker, NativeStart, SubmitAnswer, UnitPorts};

pub(super) struct FakePorts {
    pub(super) held: RefCell<HashSet<String>>,
    pub(super) units: RefCell<Option<Vec<UnitSpec>>>,
    pub(super) bind: RefCell<BindReport>,
    pub(super) given_back: RefCell<Vec<String>>,
    pub(super) claimed: RefCell<HashMap<String, DateTime<Utc>>>,
    pub(super) workers: RefCell<HashMap<String, ClaudeWorker>>,
    pub(super) rows: RefCell<HashMap<String, Vec<ThrottleSignal>>>,
    pub(super) native: RefCell<HashMap<String, (NativeUnitState, Option<CancelRequest>)>>,
    pub(super) reports: RefCell<HashMap<String, String>>,
    pub(super) submitted: RefCell<Vec<(String, TestRequest)>>,
    pub(super) streams: RefCell<HashMap<String, (String, String)>>,
    pub(super) started: RefCell<HashMap<String, (String, DateTime<Utc>)>>,
    pub(super) answers: RefCell<VecDeque<SubmitAnswer>>,
    pub(super) results: RefCell<HashMap<String, TestResult>>,
    pub(super) logs: RefCell<HashMap<String, String>>,
    pub(super) due: RefCell<Vec<String>>,
    pub(super) changed: RefCell<Vec<String>>,
    pub(super) families: RefCell<HashMap<String, String>>,
    pub(super) admitted: RefCell<Vec<NativeStart>>,
    pub(super) refusal: RefCell<Option<String>>,
    pub(super) writer_out: Cell<bool>,
    pub(super) lanes: Cell<(bool, bool)>,
    pub(super) forced: RefCell<HashMap<String, Placement>>,
    pub(super) ticks: RefCell<Vec<TickFacts>>,
    pub(super) calls: RefCell<Vec<&'static str>>,
}

impl UnitPorts for FakePorts {
    fn held_units(&self, _work_dir: &Path, _stage_id: &str) -> Result<HashSet<String>> {
        Ok(self.held.borrow().clone())
    }
    fn effective_units(&self, _work_dir: &Path, stage: &Stage) -> Result<Vec<UnitSpec>> {
        let units = self.units.borrow();
        Ok(units.as_ref().unwrap_or(&stage.unit_record.units).clone())
    }
    fn bind_starts(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        _session_id: &str,
        _queue: &UnitQueue,
        _now: DateTime<Utc>,
    ) -> Result<BindReport> {
        Ok(self.bind.take())
    }
    fn apply_report(&self, queue: &mut UnitQueue, report: &BindReport) {
        for binding in &report.bindings {
            if let Some(entry) = queue.units.iter_mut().find(|entry| {
                entry.id == binding.unit_id
                    && (entry.state == UnitState::Admitted
                        || (entry.state == UnitState::Started
                            && matches!(entry.worker, Some(Worker::Unbound { .. }))))
            }) {
                entry.state = UnitState::Started;
                entry.worker = Some(Worker::Claude {
                    agent_id: binding.agent_id.clone(),
                });
                entry.started_at = Some(binding.started_at);
            }
        }
        for start in &report.unbound {
            if let Some(entry) = queue
                .units
                .iter_mut()
                .find(|entry| entry.id == start.unit_id && entry.state == UnitState::Admitted)
            {
                entry.state = UnitState::Started;
                entry.worker = Some(Worker::Unbound {
                    agent_type: start.agent_type.clone(),
                    since: start.since,
                });
                entry.started_at = Some(start.since);
            }
        }
    }
    fn give_back(&self, _work_dir: &Path, _stage_id: &str, unit_id: &str) -> Result<bool> {
        self.given_back.borrow_mut().push(unit_id.into());
        Ok(true)
    }
    fn claimed_at(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        unit_id: &str,
    ) -> Result<Option<DateTime<Utc>>> {
        Ok(self.claimed.borrow().get(unit_id).copied())
    }
    fn claude_worker(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        _session_id: &str,
        agent_id: &str,
    ) -> Option<ClaudeWorker> {
        self.workers.borrow().get(agent_id).cloned()
    }
    fn claude_rows(
        &self,
        _worker: &ClaudeWorker,
        agent_id: &str,
        offset: u64,
    ) -> Result<ClaudeRead> {
        Ok(ClaudeRead {
            signals: self.rows.borrow_mut().remove(agent_id).unwrap_or_default(),
            offset: offset + 1,
        })
    }
    fn native_unit(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        invocation_id: &str,
    ) -> Result<Option<(NativeUnitState, Option<CancelRequest>)>> {
        Ok(self.native.borrow().get(invocation_id).cloned())
    }
    fn report_tail(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        _session_id: &str,
        entry: &QueueEntry,
    ) -> Option<String> {
        self.reports.borrow().get(&entry.id).cloned()
    }
    fn native_since(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        unit_id: &str,
        since: DateTime<Utc>,
    ) -> Result<Option<String>> {
        Ok(self
            .started
            .borrow()
            .get(unit_id)
            .filter(|(_, at)| *at >= since)
            .map(|(id, _)| id.clone()))
    }
    fn submit_test(
        &self,
        _work_dir: &Path,
        job_id: &str,
        request: TestRequest,
    ) -> Result<SubmitAnswer> {
        self.calls.borrow_mut().push("submit_test");
        self.submitted.borrow_mut().push((job_id.into(), request));
        Ok(self
            .answers
            .borrow_mut()
            .pop_front()
            .unwrap_or(SubmitAnswer::Queued))
    }
    fn load_test(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        job_id: &str,
    ) -> Result<Option<TestResult>> {
        Ok(self.results.borrow().get(job_id).cloned())
    }
    fn test_log_tail(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        job_id: &str,
        _result: &TestResult,
        limit: usize,
    ) -> Result<String> {
        let logs = self.logs.borrow();
        Ok(tail(logs.get(job_id).map_or("", String::as_str), limit))
    }
    fn test_streams(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        job_id: &str,
    ) -> Result<Option<(String, String)>> {
        Ok(self.streams.borrow().get(job_id).cloned())
    }
    fn due_files(&self, _work_dir: &Path, _stage: &Stage) -> Result<Vec<String>> {
        Ok(self.due.borrow().clone())
    }
    fn family_record(
        &self,
        _work_dir: &Path,
        _stage: &Stage,
        entry: &QueueEntry,
        _changed: &[String],
    ) -> Option<String> {
        self.families.borrow().get(&entry.id).cloned()
    }
    fn changed_paths(&self, _work_dir: &Path, _stage: &Stage) -> Result<Vec<String>> {
        Ok(self.changed.borrow().clone())
    }
    fn admit_unit(
        &self,
        _work_dir: &Path,
        _stage: &Stage,
        unit: &NativeStart,
    ) -> Result<AdmissionOutcome, String> {
        self.calls.borrow_mut().push("admit_unit");
        let mut admitted = self.admitted.borrow_mut();
        admitted.push(unit.clone());
        if let Some(reason) = self.refusal.borrow().as_ref() {
            return Err(reason.clone());
        }
        Ok(AdmissionOutcome::Admitted {
            invocation_id: format!("inv-{}-{}", unit.unit_id, admitted.len()),
        })
    }
    fn contract_writer_out(&self, _work_dir: &Path, _stage: &Stage) -> bool {
        self.writer_out.get()
    }
    fn lanes_available(&self) -> (bool, bool) {
        self.lanes.get()
    }
    fn quota(&self, _work_dir: &Path) -> QuotaSnapshot {
        QuotaSnapshot::default()
    }
    fn provider_view(
        &self,
        _snapshot: &QuotaSnapshot,
        _provider: Implementer,
        _now: i64,
        _shift_percent: f64,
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

    /// A fake of stage admission's placement rule that covers the tick's tests.
    fn place(&self, entry: &QueueEntry, _licensed: &Implementers, view: &PlaceView) -> Placement {
        self.calls.borrow_mut().push("place");
        if let Some(&placement) = self.forced.borrow().get(&entry.id) {
            return placement;
        }
        let provider = view.of(entry.lane.provider());
        if !provider.lane_available {
            return Placement::Wait(None);
        }
        if provider
            .ceiling
            .is_some_and(|ceiling| provider.count >= ceiling)
        {
            return Placement::Wait(Some(WaitReason::Ceiling));
        }
        if provider.limit.is_some_and(|limit| provider.count >= limit) {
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
        let mut state = state.clone();
        for provider in [Implementer::Claude, Implementer::Codex, Implementer::Agy] {
            state.of_mut(provider).ceiling = ceilings.of(provider).filter(|&value| value != 0);
        }
        state
    }
    fn apply_tick(&self, state: &AdmissionState, facts: &TickFacts) -> AdmissionState {
        self.calls.borrow_mut().push("apply_tick");
        self.ticks.borrow_mut().push(facts.clone());
        state.clone()
    }
}

impl Default for FakePorts {
    fn default() -> Self {
        Self {
            held: Default::default(),
            units: Default::default(),
            bind: Default::default(),
            given_back: Default::default(),
            claimed: Default::default(),
            workers: Default::default(),
            rows: Default::default(),
            native: Default::default(),
            reports: Default::default(),
            submitted: Default::default(),
            streams: Default::default(),
            started: Default::default(),
            answers: Default::default(),
            results: Default::default(),
            logs: Default::default(),
            due: Default::default(),
            changed: Default::default(),
            families: Default::default(),
            admitted: Default::default(),
            refusal: Default::default(),
            writer_out: Cell::new(false),
            lanes: Cell::new((true, true)),
            forced: Default::default(),
            ticks: Default::default(),
            calls: Default::default(),
        }
    }
}

pub(super) fn ended_result(
    state: TestState,
    exit_code: Option<i32>,
    started: DateTime<Utc>,
    finished: DateTime<Utc>,
) -> TestResult {
    TestResult {
        state,
        exit_code,
        started_at: Some(started),
        finished_at: Some(finished),
        duration_ms: u64::try_from((finished - started).num_milliseconds()).ok(),
        waited_ms: 0,
        output: String::new(),
        log: None,
        reason: None,
    }
}

pub(super) fn native_state(unit_id: &str, invocation_id: &str) -> NativeUnitState {
    let at = DateTime::UNIX_EPOCH;
    let manifest = NativeManifest {
        v: 1,
        stage_id: "stage".into(),
        unit_id: unit_id.into(),
        invocation_id: invocation_id.into(),
        owner_session_id: "session".into(),
        workspace_root: "/workspace".into(),
        brief_path: "/workspace/brief.md".into(),
        brief_sha256: crate::utils::sha256_hex(b"brief"),
        model: "gpt-6.1-terra".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: at,
        provider: Provider::Codex,
        subagents: false,
        subagents_off: None,
    };
    fold(
        manifest,
        &[
            EventRecord {
                seq: 1,
                at,
                event: NativeEvent::Admitted,
            },
            EventRecord {
                seq: 2,
                at,
                event: NativeEvent::TurnStarted {
                    turn_id: "turn".into(),
                },
            },
        ],
    )
}
