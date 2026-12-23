use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::Result;
use chrono::{DateTime, Utc};

use crate::host_verify::test_jobs::{TestRequest, TestResult};
use crate::models::stage::units::UnitSpec;
use crate::models::stage::{Implementer, Implementers, Stage};
use crate::native_worker::admission::AdmissionOutcome;
use crate::native_worker::model::{CancelRequest, NativeUnitState};
use crate::quota::QuotaSnapshot;
use crate::units::admission::{AdmissionState, Ceilings, ProviderAdmission, TickFacts};
use crate::units::bind::BindReport;
use crate::units::place::{PlaceView, Placement, ProviderView};
use crate::units::queue::{QueueEntry, UnitQueue};
use crate::units::throttle::ClaudeRead;

/// A Claude worker's start row values (`subagent_lifecycle::claude_running::StartedWorker`).
#[derive(Debug, Clone, PartialEq)]
pub(super) struct ClaudeWorker {
    pub(super) transcript: PathBuf,
    pub(super) parent_session_id: String,
}

pub(super) trait UnitPorts {
    /// Plan 3: ids of the stage's units its claim check holds.
    fn held_units(&self, work_dir: &Path, stage_id: &str) -> Result<HashSet<String>>;
    /// Plan 3: `unit_claims::effective_units`, the stage's units as amended by
    /// `loom stage units amend`; the stage record's units when there is no record.
    /// Their `owns` are relative to the stage's working directory
    /// (`decide::fill::rooted` maps them).
    fn effective_units(&self, work_dir: &Path, stage: &Stage) -> Result<Vec<UnitSpec>>;
    /// Stage claude-units: `units::bind::bind_starts`.
    fn bind_starts(
        &self,
        work_dir: &Path,
        stage_id: &str,
        session_id: &str,
        queue: &UnitQueue,
        now: DateTime<Utc>,
    ) -> Result<BindReport>;
    /// Stage claude-units: `units::bind::apply_report`.
    fn apply_report(&self, queue: &mut UnitQueue, report: &BindReport);
    /// Stage claude-units: `units::token::give_back`.
    fn give_back(&self, work_dir: &Path, stage_id: &str, unit_id: &str) -> Result<bool>;
    /// Stage claude-units: `units::token::claimed_at`.
    fn claimed_at(
        &self,
        work_dir: &Path,
        stage_id: &str,
        unit_id: &str,
    ) -> Result<Option<DateTime<Utc>>>;
    /// The start row of `agent_id` in the session (real code: `claude_running::started_workers`).
    fn claude_worker(
        &self,
        work_dir: &Path,
        stage_id: &str,
        session_id: &str,
        agent_id: &str,
    ) -> Option<ClaudeWorker>;
    /// Stage throttle-signals: `units::throttle::claude_rows`.
    fn claude_rows(&self, worker: &ClaudeWorker, agent_id: &str, offset: u64)
        -> Result<ClaudeRead>;
    /// One native invocation and its cancel request (real code: `native_worker::index::invocation_state`, `native_worker::store::read_cancel`).
    fn native_unit(
        &self,
        work_dir: &Path,
        stage_id: &str,
        invocation_id: &str,
    ) -> Result<Option<(NativeUnitState, Option<CancelRequest>)>>;
    /// The tail of a worker's report, at most `attempt::MAX_EXCERPT_BYTES` (real code: `units::attempt`).
    fn report_tail(
        &self,
        work_dir: &Path,
        stage_id: &str,
        session_id: &str,
        entry: &QueueEntry,
    ) -> Option<String>;
    /// The newest invocation of the unit created at or after `since`, whatever its
    /// phase (real code: `native_worker::index::unit_state`): the worker of a start
    /// whose queue write was lost.
    fn native_since(
        &self,
        work_dir: &Path,
        stage_id: &str,
        unit_id: &str,
        since: DateTime<Utc>,
    ) -> Result<Option<String>>;
    /// Submits one test job under `job_id`, which the caller has stored; a job
    /// that has the id already is `Queued`. See "Seams for plan 2" below.
    fn submit_test(
        &self,
        work_dir: &Path,
        job_id: &str,
        request: TestRequest,
    ) -> Result<SubmitAnswer>;
    /// Plan 2: `host_verify::test_jobs::load_result`.
    fn load_test(
        &self,
        work_dir: &Path,
        stage_id: &str,
        job_id: &str,
    ) -> Result<Option<TestResult>>;
    /// The text of a finished test job's output file, at most `limit` bytes from its end.
    fn test_log_tail(
        &self,
        work_dir: &Path,
        stage_id: &str,
        job_id: &str,
        result: &TestResult,
        limit: usize,
    ) -> Result<String>;
    /// What the job's command printed, as (stdout, stderr), each whole; None when
    /// the job kept no streams (`test_jobs::load_streams`, worker w10 of this stage).
    fn test_streams(
        &self,
        work_dir: &Path,
        stage_id: &str,
        job_id: &str,
    ) -> Result<Option<(String, String)>>;
    /// Plan 2: the stage's files `verify::review::coverage` lists as due now, from
    /// the repository root, without those the stage no longer changes
    /// (`DueReason::NoLongerChanged`): a scoped round that names one is malformed.
    fn due_files(&self, work_dir: &Path, stage: &Stage) -> Result<Vec<String>>;
    /// Stage native-subagents: what the subagents of every native attempt of the
    /// entry did, oldest attempt first, for a review brief
    /// (`native_worker::index::family_record` per invocation); None when no attempt
    /// had children. An entry that now runs on Claude may have had native attempts.
    fn family_record(
        &self,
        work_dir: &Path,
        stage: &Stage,
        entry: &QueueEntry,
        changed: &[String],
    ) -> Option<String>;
    /// Paths changed in the stage worktree since the stage base, from the repository
    /// root, without the stage's contract files, its harness files and the files of
    /// its freeze record (real code: `verify::contracts::changes`).
    fn changed_paths(&self, work_dir: &Path, stage: &Stage) -> Result<Vec<String>>;
    /// Stage native-lane: `native_worker::admission::admit_unit`. The port takes
    /// `NativeStart`, a value of this module, so that the skeleton names no
    /// type of the native lane's own skeleton stage; `LivePorts` (stage
    /// dispatch) turns it into `native_worker::admission::UnitStart`.
    fn admit_unit(
        &self,
        work_dir: &Path,
        stage: &Stage,
        unit: &NativeStart,
    ) -> Result<AdmissionOutcome, String>;
    /// Whether the stage's contract writer, a companion session no queue entry
    /// names, is still running (real code: `orchestrator::coherence::contract_writer_runs`
    /// over `stage.unit_record.contract_session`). It writes the stage's tree.
    fn contract_writer_out(&self, work_dir: &Path, stage: &Stage) -> bool;
    /// Codex and agy lane verdicts: (codex available, agy available).
    fn lanes_available(&self) -> (bool, bool);
    /// `quota::read_snapshot`.
    fn quota(&self, work_dir: &Path) -> QuotaSnapshot;
    /// Stage admission: `provider_view(reading_of(snapshot, provider), now, shift_percent, lane_available, count, state)`.
    #[allow(clippy::too_many_arguments)]
    fn provider_view(
        &self,
        snapshot: &QuotaSnapshot,
        provider: Implementer,
        now: i64,
        shift_percent: f64,
        lane_available: bool,
        count: usize,
        state: &ProviderAdmission,
    ) -> ProviderView;
    /// Stage admission: `place(&PlaceInput::from_entry(entry, licensed), view)`.
    fn place(&self, entry: &QueueEntry, licensed: &Implementers, view: &PlaceView) -> Placement;
    /// Stage admission: `AdmissionState::with_ceilings`.
    fn fresh_admission(&self, ceilings: &Ceilings) -> AdmissionState;
    /// Stage admission: `apply_ceilings`.
    fn apply_ceilings(&self, state: &AdmissionState, ceilings: &Ceilings) -> AdmissionState;
    /// Stage admission: `apply_tick`.
    fn apply_tick(&self, state: &AdmissionState, facts: &TickFacts) -> AdmissionState;
}

/// One native unit the tick starts: the fields of the native lane's
/// `UnitStart`, with the provider as the plan's `Implementer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NativeStart {
    pub unit_id: String,
    pub provider: Implementer,
    pub model: String,
    pub effort: String,
    /// The exact bytes the worker reads.
    pub brief: Vec<u8>,
    /// The absolute path the worker's prompt names as the brief's source.
    pub shown_brief_path: std::path::PathBuf,
    pub owner_session_id: String,
}

/// What a submission of one check command came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum SubmitAnswer {
    Queued,
    /// The stage is at plan 2's limit of test jobs: submit again on a later tick.
    Full,
    /// Any other refusal: the command is refused, which is no failure (DP4).
    Refused(String),
}

/// The ports of the running daemon.
pub(super) struct LivePorts;

impl UnitPorts for LivePorts {
    fn held_units(&self, _work_dir: &Path, _stage_id: &str) -> Result<HashSet<String>> {
        todo!("replaced by stage dispatch")
    }
    fn effective_units(&self, _work_dir: &Path, _stage: &Stage) -> Result<Vec<UnitSpec>> {
        todo!("replaced by stage dispatch")
    }
    fn bind_starts(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        _session_id: &str,
        _queue: &UnitQueue,
        _now: DateTime<Utc>,
    ) -> Result<BindReport> {
        todo!("replaced by stage dispatch")
    }
    fn apply_report(&self, _queue: &mut UnitQueue, _report: &BindReport) {
        todo!("replaced by stage dispatch")
    }
    fn give_back(&self, _work_dir: &Path, _stage_id: &str, _unit_id: &str) -> Result<bool> {
        todo!("replaced by stage dispatch")
    }
    fn claimed_at(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        _unit_id: &str,
    ) -> Result<Option<DateTime<Utc>>> {
        todo!("replaced by stage dispatch")
    }
    fn claude_worker(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        _session_id: &str,
        _agent_id: &str,
    ) -> Option<ClaudeWorker> {
        todo!("replaced by stage dispatch")
    }
    fn claude_rows(
        &self,
        _worker: &ClaudeWorker,
        _agent_id: &str,
        _offset: u64,
    ) -> Result<ClaudeRead> {
        todo!("replaced by stage dispatch")
    }
    fn native_unit(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        _invocation_id: &str,
    ) -> Result<Option<(NativeUnitState, Option<CancelRequest>)>> {
        todo!("replaced by stage dispatch")
    }
    fn report_tail(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        _session_id: &str,
        _entry: &QueueEntry,
    ) -> Option<String> {
        todo!("replaced by stage dispatch")
    }
    fn native_since(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        _unit_id: &str,
        _since: DateTime<Utc>,
    ) -> Result<Option<String>> {
        todo!("replaced by stage dispatch")
    }
    fn submit_test(
        &self,
        _work_dir: &Path,
        _job_id: &str,
        _request: TestRequest,
    ) -> Result<SubmitAnswer> {
        todo!("replaced by stage dispatch")
    }
    fn load_test(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        _job_id: &str,
    ) -> Result<Option<TestResult>> {
        todo!("replaced by stage dispatch")
    }
    fn test_log_tail(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        _job_id: &str,
        _result: &TestResult,
        _limit: usize,
    ) -> Result<String> {
        todo!("replaced by stage dispatch")
    }
    fn test_streams(
        &self,
        _work_dir: &Path,
        _stage_id: &str,
        _job_id: &str,
    ) -> Result<Option<(String, String)>> {
        todo!("replaced by stage dispatch")
    }
    fn due_files(&self, _work_dir: &Path, _stage: &Stage) -> Result<Vec<String>> {
        todo!("replaced by stage dispatch")
    }
    fn family_record(
        &self,
        _work_dir: &Path,
        _stage: &Stage,
        _entry: &QueueEntry,
        _changed: &[String],
    ) -> Option<String> {
        todo!("replaced by stage dispatch")
    }
    fn changed_paths(&self, _work_dir: &Path, _stage: &Stage) -> Result<Vec<String>> {
        todo!("replaced by stage dispatch")
    }
    fn admit_unit(
        &self,
        _work_dir: &Path,
        _stage: &Stage,
        _unit: &NativeStart,
    ) -> Result<AdmissionOutcome, String> {
        todo!("replaced by stage dispatch")
    }
    fn contract_writer_out(&self, _work_dir: &Path, _stage: &Stage) -> bool {
        todo!("replaced by stage dispatch")
    }
    fn lanes_available(&self) -> (bool, bool) {
        todo!("replaced by stage dispatch")
    }
    fn quota(&self, _work_dir: &Path) -> QuotaSnapshot {
        todo!("replaced by stage dispatch")
    }
    fn provider_view(
        &self,
        _snapshot: &QuotaSnapshot,
        _provider: Implementer,
        _now: i64,
        _shift_percent: f64,
        _lane_available: bool,
        _count: usize,
        _state: &ProviderAdmission,
    ) -> ProviderView {
        todo!("replaced by stage dispatch")
    }
    fn place(&self, _entry: &QueueEntry, _licensed: &Implementers, _view: &PlaceView) -> Placement {
        todo!("replaced by stage dispatch")
    }
    fn fresh_admission(&self, _ceilings: &Ceilings) -> AdmissionState {
        todo!("replaced by stage dispatch")
    }
    fn apply_ceilings(&self, _state: &AdmissionState, _ceilings: &Ceilings) -> AdmissionState {
        todo!("replaced by stage dispatch")
    }
    fn apply_tick(&self, _state: &AdmissionState, _facts: &TickFacts) -> AdmissionState {
        todo!("replaced by stage dispatch")
    }
}
