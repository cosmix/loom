# dispatch: the skeleton surface

Read `doc/plans/briefs/native-units-and-admission/common.md` and `queue-skeleton/shared-types.md` first, then the skeleton surfaces of stages `admission`, `claude-units`, `native-lane`, `throttle-signals` and `native-subagents` in the same directory. This file lists what the skeleton stages (`queue-skeleton` and `native-skeleton`) merge so that the ten workers of stage `dispatch` start in a compiling tree, so that the contract writer of `dispatch` compiles against pinned signatures, and so that the other stages see the calls they need. Statements about existing code were read at 62beb743c; the skeleton worker reads each file again at its stage base and anchors every edit by symbol name or a sentinel phrase (`rg -F`), never by line number.

Every stub body is `todo!("replaced by stage dispatch")` with each unread parameter written with a leading underscore, except where a section says the body is real or a no-op. Names from plans 2 and 3 of the program (`UnitSpec`, `TestRequest`, `TestSubmission`, `TestResult`, `crate::unit_claims`) are merged in the tree; the skeleton worker reads them at its stage base and reports any that differ.

## 1. `loom/src/orchestrator/core/unit_dispatch.rs` and its children

`loom/src/orchestrator/core/mod.rs`: `mod unit_dispatch;` in name order (after `pub(crate) mod unit_claims_check;`). `loom/src/orchestrator/core/run.rs`, `run_tick`: `self.tick_units();` on the line after `self.tick_native_workers();`.

```rust
//! The daemon's unit scheduler (common.md DP1 to DP12): one pass per tick
//! over every daemon-run stage, then one placement over all of them.

mod check_jobs;
mod fill;
mod place_pass;
mod ports;
mod stage_pass;
mod stages;
#[cfg(test)]
mod fake_ports;

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};

use super::{Orchestrator, OrchestratorConfig};
use crate::units::admission::Ceilings;

pub(super) use fill::fill_queue;
pub(super) use stages::{provider_limits, unbound_units};

/// The configuration the tick read last (DP11). Re-read on every tick.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct TickLimits {
    pub(super) ceilings: Ceilings,
    /// The key `ceilings.max_parallel`; used only when `loom run -p` was not given.
    pub(super) stages_at_once: usize,
    /// `ceilings.shift_percent` (AD3).
    pub(super) shift_percent: f64,
}

impl Default for TickLimits {
    /// Real in the skeleton: no ceiling, the default of `loom run -p`, and the
    /// key's default of 75.
    fn default() -> Self {
        Self {
            ceilings: Ceilings::default(),
            stages_at_once: OrchestratorConfig::default().max_parallel_sessions,
            shift_percent: 75.0,
        }
    }
}

/// What the scheduler keeps between ticks. Nothing here is a unit's state:
/// the queue file holds that (DP2). A daemon restart loses this and loses
/// nothing a tick cannot read again.
#[derive(Debug, Default)]
pub(super) struct UnitTickState {
    pub(super) limits: TickLimits,
    /// (stage id, agent id) to the offset of the next `claude_rows` read.
    pub(super) claude_offsets: HashMap<(String, String), u64>,
    /// (stage id, agent id) to the time of the newest lagging signal read
    /// from that worker's transcript (TH6: the attempt's throttle mark).
    pub(super) claude_marks: HashMap<(String, String), DateTime<Utc>>,
    /// Ready stages that were held back by the stages-at-once bound (DP8).
    pub(super) capped_stages: HashSet<String>,
    /// (stage id, unit id) to why the entry waits for room, from the last
    /// placement that answered Wait and from the retry hold (DP8, AD1). The next
    /// tick reads which providers had an entry waiting from here. After a restart
    /// a wait with no entry here is recorded with the reason the admitting view shows.
    pub(super) wait_reasons: HashMap<(String, String), crate::units::waits::WaitReason>,
    /// Native providers some stage of the current snapshot licenses; set by
    /// `start_ready_stages`, read by the scheduling report's subagent lines.
    pub(super) native_providers: Vec<crate::native_worker::model::Provider>,
    /// Keys of warnings already logged, so a repeating one logs once.
    pub(super) warned: HashSet<String>,
}

impl Orchestrator {
    /// One scheduler pass. Inert in the skeleton: replaced by stage dispatch.
    pub(super) fn tick_units(&mut self) {}
}
```

**Why `tick_units` is a no-op in the skeleton.** It is called from the main loop on every tick. A `todo!` there would fail every daemon test of the five stages beside `dispatch` between the skeleton's merge and dispatch's. Integration-verify's search for the stub marker does not see it; dispatch's reachable check from `run_tick` and its wiring check on `self.tick_units();` prove the body is called, and its tick tests prove what the body does.

`loom/src/orchestrator/core/orchestrator.rs`: `Orchestrator` gains the last field

```rust
    /// The unit scheduler's memory between ticks (`unit_dispatch`).
    pub(super) units: super::unit_dispatch::UnitTickState,
```

and `Orchestrator::new` sets `units: Default::default(),`. `OrchestratorConfig` gains

```rust
    /// Whether `max_parallel_sessions` binds as given: true when `loom run -p`
    /// was passed, and for every caller that sets the field itself (tests);
    /// false lets `ceilings.max_parallel` decide again on each tick (DP11).
    pub max_parallel_from_flag: bool,
```

with `max_parallel_from_flag: true` in `impl Default for OrchestratorConfig`. `user_config::ceilings::max_parallel_in_force` still resolves `max_parallel_sessions` for both builders at the daemon's start; without the flag the tick's later reading of the same key replaces it. The default is true so that every existing literal (`rg -n "OrchestratorConfig \{" loom/src loom/tests`: about 65 sites after plans 1 to 3, all but two ending in `..Default::default()` or `..defaults`; the skeleton worker confirms each) keeps the bound it sets, `loom/tests/e2e/daemon_config/parallel_sessions.rs` included. The two production builders set it from the flag: `loom/src/daemon/server/orchestrator.rs::orchestrator_config` gains `max_parallel_from_flag: daemon_config.max_parallel.is_some(),` and `loom/src/commands/run/foreground.rs::foreground_orchestrator_config` gains `max_parallel_from_flag: options.max_parallel.is_some(),`. `orchestrator/core/orchestrator.rs` holds 382 lines after plans 1 to 3 and gains about 11, which leaves it under the 400 limit; keep the two doc comments at the length given here.

### `unit_dispatch/ports.rs` (the trait real; `LivePorts` methods stubs)

The tick reaches every behaviour another stage or an earlier plan builds through this trait, so its tests run on a fake (`fake_ports.rs`) while those bodies are stubs in the stage's worktree.

```rust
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
    fn bind_starts(&self, work_dir: &Path, stage_id: &str, session_id: &str, queue: &UnitQueue, now: DateTime<Utc>) -> Result<BindReport>;
    /// Stage claude-units: `units::bind::apply_report`.
    fn apply_report(&self, queue: &mut UnitQueue, report: &BindReport);
    /// Stage claude-units: `units::token::give_back`.
    fn give_back(&self, work_dir: &Path, stage_id: &str, unit_id: &str) -> Result<bool>;
    /// Stage claude-units: `units::token::claimed_at`.
    fn claimed_at(&self, work_dir: &Path, stage_id: &str, unit_id: &str) -> Result<Option<DateTime<Utc>>>;
    /// The start row of `agent_id` in the session (real code: `claude_running::started_workers`).
    fn claude_worker(&self, work_dir: &Path, stage_id: &str, session_id: &str, agent_id: &str) -> Option<ClaudeWorker>;
    /// Stage throttle-signals: `units::throttle::claude_rows`.
    fn claude_rows(&self, worker: &ClaudeWorker, agent_id: &str, offset: u64) -> Result<ClaudeRead>;
    /// One native invocation and its cancel request (real code: `native_worker::index::invocation_state`, `native_worker::store::read_cancel`).
    fn native_unit(&self, work_dir: &Path, stage_id: &str, invocation_id: &str) -> Result<Option<(NativeUnitState, Option<CancelRequest>)>>;
    /// The tail of a worker's report, at most `attempt::MAX_EXCERPT_BYTES` (real code: `units::attempt`).
    fn report_tail(&self, work_dir: &Path, stage_id: &str, session_id: &str, entry: &QueueEntry) -> Option<String>;
    /// The newest invocation of the unit created at or after `since`, whatever its
    /// phase (real code: `native_worker::index::unit_state`): the worker of a start
    /// whose queue write was lost.
    fn native_since(&self, work_dir: &Path, stage_id: &str, unit_id: &str, since: DateTime<Utc>) -> Result<Option<String>>;
    /// Submits one test job under `job_id`, which the caller has stored; a job
    /// that has the id already is `Queued`. See "Seams for plan 2" below.
    fn submit_test(&self, work_dir: &Path, job_id: &str, request: TestRequest) -> Result<SubmitAnswer>;
    /// Plan 2: `host_verify::test_jobs::load_result`.
    fn load_test(&self, work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<TestResult>>;
    /// The text of a finished test job's output file, at most `limit` bytes from its end.
    fn test_log_tail(&self, work_dir: &Path, stage_id: &str, job_id: &str, result: &TestResult, limit: usize) -> Result<String>;
    /// What the job's command printed, as (stdout, stderr), each whole; None when
    /// the job kept no streams (`test_jobs::load_streams`, worker w10 of this stage).
    fn test_streams(&self, work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<(String, String)>>;
    /// Plan 2: the stage's files `verify::review::coverage` lists as due now, from
    /// the repository root, without those the stage no longer changes
    /// (`DueReason::NoLongerChanged`): a scoped round that names one is malformed.
    fn due_files(&self, work_dir: &Path, stage: &Stage) -> Result<Vec<String>>;
    /// Stage native-subagents: what the subagents of every native attempt of the
    /// entry did, oldest attempt first, for a review brief
    /// (`native_worker::index::family_record` per invocation); None when no attempt
    /// had children. An entry that now runs on Claude may have had native attempts.
    fn family_record(&self, work_dir: &Path, stage: &Stage, entry: &QueueEntry, changed: &[String]) -> Option<String>;
    /// Paths changed in the stage worktree since the stage base, from the repository
    /// root, without the stage's contract files, its harness files and the files of
    /// its freeze record (real code: `verify::contracts::changes`).
    fn changed_paths(&self, work_dir: &Path, stage: &Stage) -> Result<Vec<String>>;
    /// Stage native-lane: `native_worker::admission::admit_unit`. The port takes
    /// `NativeStart`, a value of this module, so that the skeleton names no
    /// type of the native lane's own skeleton stage; `LivePorts` (stage
    /// dispatch) turns it into `native_worker::admission::UnitStart`.
    fn admit_unit(&self, work_dir: &Path, stage: &Stage, unit: &NativeStart) -> Result<AdmissionOutcome, String>;
    /// Whether the stage's contract writer, a companion session no queue entry
    /// names, is still running (real code: `orchestrator::coherence::contract_writer_runs`
    /// over `stage.unit_record.contract_session`). It writes the stage's tree.
    fn contract_writer_out(&self, work_dir: &Path, stage: &Stage) -> bool;
    /// Codex and agy lane verdicts: (codex available, agy available).
    fn lanes_available(&self) -> (bool, bool);
    /// `quota::read_snapshot`.
    fn quota(&self, work_dir: &Path) -> QuotaSnapshot;
    /// Stage admission: `provider_view(reading_of(snapshot, provider), now, shift_percent, lane_available, count, state)`.
    fn provider_view(&self, snapshot: &QuotaSnapshot, provider: Implementer, now: i64, shift_percent: f64, lane_available: bool, count: usize, state: &ProviderAdmission) -> ProviderView;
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
    // every method: todo!("replaced by stage dispatch")
}
```

The skeleton keeps `LivePorts` and its `impl` here. Filled, the file would pass 400 lines, so the main agent of stage `dispatch` moves the two into the new file `unit_dispatch/live_ports.rs` (`mod live_ports;` in `unit_dispatch.rs`) before its workers start. `FakePorts` is written by worker w3 of stage `dispatch` and does not exist at that stage's base: the contract file `tick_contract_tests.rs` holds its own private implementation of `UnitPorts`.

### Seams for plan 2

Three needs are met by plan 2 under the names below, as its author gave them on 2026-12-20; each is one method of `UnitPorts` whose `LivePorts` body the worker binds at the stage base, and a name that differs there is reported, never bent:

- `submit_test`: `test_jobs::submit_as(work_dir, &request, job_id)` (worker w10 adds it beside `submit`); it returns `TestSubmission::Queued`, which is `Queued`, or `TestSubmission::Refused(TestRefusal { kind, reason })` with `RefusalKind { Capacity, NotLive, Permanent }`. `Capacity` (the stage has its 12 test jobs queued or running) and `NotLive` (no live session and no active native unit at that moment) are `Full`: the command is submitted again on a later tick. `Permanent` is `Refused` with the reason. The kind decides, never the text.
- `test_log_tail(work_dir, stage_id, job_id, result, limit)`: `test_jobs::read_log_tail(work_dir, stage_id, job_id, max_bytes) -> Result<String>`, plan 2's bounded read of the file `TestResult.log` names.
- `due_files(work_dir, stage)`: the stage's files `verify::review::coverage::due_files(rounds, current, exempt)` lists as due now, less those whose reason is `NoLongerChanged` (`coverage::file_coverage` gives each file's reason), with `rounds = verify::review::store::load_rounds(work_dir, stage_id)`, `(repo, target) = stage_service::observer::stage_worktree_and_target(work_dir, stage)`, `current = verify::review::fingerprint::compute_local(&repo, &target)` and `exempt = verify::review::coverage::Exempt::for_stage(stage, work_dir, &rounds, &current)`. The daemon computes the fingerprint itself: `fingerprint::compute` asks the daemon over its own socket and fails in a foreground run.

### `unit_dispatch/fill.rs` (stub)

```rust
/// DP1: writes the stage's queue from `unit_claims::effective_units` (the units as
/// the claim check amended them, their `owns` mapped to the repository root) when
/// the stage has units and no queue file exists. Ok(true) when it wrote one. The caller holds the stage
/// admission lock.
pub(in crate::orchestrator::core) fn fill_queue(work_dir: &std::path::Path, stage: &crate::models::stage::Stage) -> anyhow::Result<bool>;
```

### `unit_dispatch/stage_pass.rs` (stub)

```rust
use crate::models::stage::Implementer;
use crate::units::throttle::ThrottleSignal;

/// What one stage's pass tells the placement and the admission state.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct StagePassReport {
    /// Every lagging signal read on this pass.
    pub(super) signals: Vec<ThrottleSignal>,
    /// For each attempt whose worker returned on this pass (success, own
    /// failure or throttle; not lost, not a daemon stop): its provider and start.
    pub(super) ended: Vec<(Implementer, Option<chrono::DateTime<chrono::Utc>>)>,
    /// The unit-claims record could not be read: which units it holds is unknown,
    /// so nothing of this stage is placed on this tick.
    pub(super) holds_unread: bool,
}

/// One executing daemon-run stage, everything before placement (DP2), in
/// one `queue::update` under the stage admission lock.
pub(super) fn stage_pass(
    ports: &dyn super::ports::UnitPorts,
    state: &mut super::UnitTickState,
    work_dir: &std::path::Path,
    repo_root: &std::path::Path,
    stage: &crate::models::stage::Stage,
    session_id: &str,
    now: chrono::DateTime<chrono::Utc>,
) -> anyhow::Result<StagePassReport>;
```

### `unit_dispatch/check_jobs.rs` (stub)

```rust
/// DP4 for one stage: submits, reads and judges the check jobs of every
/// entry with verdict Checking or Unconfirmed. Called inside the closure of
/// `stage_pass`. Returns the ids of entries whose check reached a final verdict.
pub(super) fn drive_checks(
    ports: &dyn super::ports::UnitPorts,
    warned: &mut std::collections::HashSet<String>,
    work_dir: &std::path::Path,
    stage: &crate::models::stage::Stage,
    repo_root: &std::path::Path,
    queue: &mut crate::units::queue::UnitQueue,
    now: chrono::DateTime<chrono::Utc>,
) -> anyhow::Result<Vec<String>>;
```

### `unit_dispatch/place_pass.rs` (stub)

```rust
/// The admission state from the tick's signals and ends (AD1), then one placement
/// over the ready entries of every listed stage (AD4). `stages` pairs each stage whose pass
/// succeeded with its holds read with its session id; `reports` are the reports of every pass that
/// returned one.
pub(super) fn place_pass(
    ports: &dyn super::ports::UnitPorts,
    state: &mut super::UnitTickState,
    work_dir: &std::path::Path,
    repo_root: &std::path::Path,
    plan_id: &str,
    stages: &[(crate::models::stage::Stage, String)],
    reports: &[super::stage_pass::StagePassReport],
    now: chrono::DateTime<chrono::Utc>,
) -> anyhow::Result<()>;
```

### `unit_dispatch/stages.rs` (stubs)

```rust
impl crate::orchestrator::core::Orchestrator {
    /// DP11: the stages-at-once bound for this tick.
    pub(in crate::orchestrator::core) fn stages_at_once(&self) -> usize;
    /// DP8: a stage the bound held back has started; records its wait.
    pub(in crate::orchestrator::core) fn note_stage_started(&mut self, stage_id: &str);
}

/// The scheduling report's working-limit lines from `admission.json`.
pub(in crate::orchestrator::core) fn provider_limits(work_dir: &std::path::Path) -> Option<Vec<crate::orchestrator::scheduling_report::ProviderLimit>>;
/// The scheduling report's lines for entries whose worker is `Worker::Unbound`.
pub(in crate::orchestrator::core) fn unbound_units(work_dir: &std::path::Path) -> Vec<crate::orchestrator::scheduling_report::UnboundUnit>;
```

### `unit_dispatch/fake_ports.rs`

Create it holding the one line `//! A fake of UnitPorts for the scheduler's tests (worker w3).`

## 2. `loom/src/units/decide.rs` and its children

`decide.rs` (real; the children are stubs):

```rust
//! The scheduler's decisions as pure functions over a queue (common.md DP1 to DP9).

pub mod checks;
pub mod ends;
pub mod fill;
pub mod ready;
pub mod reviews;
```

`decide/fill.rs`:

```rust
use crate::models::stage::units::UnitSpec;
use crate::units::queue::QueueEntry;

/// DP9's two exception agents and the reviewer.
pub const LEAD_AGENT: &str = "loom-lead-engineer";
pub const EXCEPTION_AGENT: &str = "loom-senior-software-engineer";
pub const EXCEPTION_EFFORT: &str = "high";

/// DP1: one waiting entry per unit, in plan order.
pub fn fill_entries(units: &[UnitSpec]) -> Vec<QueueEntry>;
/// The entry of one unit, whose `owns` are already from the repository root.
pub fn entry_for(unit: &UnitSpec) -> QueueEntry;
/// `units` with every `owns` entry mapped from the stage's working directory
/// ("." when None) to the repository root (`plan::regenerated::from_root`), as
/// the claim check maps them. A glob stays a glob.
pub fn rooted(units: Vec<UnitSpec>, working_dir: Option<&str>) -> Vec<UnitSpec>;
/// Sets `lane`, `agent_type`, `model`, `effort` of a writer entry from `lane` (SK2).
pub fn set_lane(entry: &mut QueueEntry, lane: crate::models::stage::units::Lane);
```

`decide/ready.rs`:

```rust
use std::collections::HashSet;
use chrono::{DateTime, Utc};
use crate::models::stage::units::UnitSpec;
use crate::units::queue::{QueueEntry, UnitQueue};

/// Sets each implement or lead entry's `held` to whether `held` names its id.
pub fn apply_held(queue: &mut UnitQueue, held: &HashSet<String>);
/// DP1: carries each unit's effective `owns` (`fill::rooted`) into its entry, whatever the entry's
/// state. An implement entry and an open-design lead take them as they are; any
/// other writer entry of the unit keeps its paths and gains the missing ones (a
/// conflict lead also owns the other unit's files). Review entries and ids that
/// name no unit are untouched.
pub fn apply_owns(queue: &mut UnitQueue, units: &[UnitSpec]);
/// Indices of waiting, unheld entries whose every `after` names an entry with verdict Passed.
pub fn ready_waiting(queue: &UnitQueue) -> Vec<usize>;
/// AD1's retry hold: the time before which a waiting entry whose newest attempt
/// ended by a throttle is no candidate: `BACKOFF_HOLD_SECS * same_rung_requeues`
/// seconds after that attempt's `ended_at`. None for any other entry.
pub fn retry_not_before(entry: &QueueEntry) -> Option<DateTime<Utc>>;
/// Every writer entry passed, the unscoped review queued, and no review entry
/// waiting, admitted or started.
pub fn is_drained(queue: &UnitQueue) -> bool;
/// Sets `drained_at` to `now` when the queue drained and it was None; clears it when not drained.
pub fn note_drained(queue: &mut UnitQueue, now: DateTime<Utc>);
/// A writer entry with verdict Exhausted or Undecided stands.
pub fn exhausted_writer(queue: &UnitQueue) -> bool;
```

`decide/ends.rs`:

```rust
use chrono::{DateTime, Utc};
use crate::models::stage::units::Lane;
use crate::native_worker::model::{CancelRequest, NativeUnitState};
use crate::units::bind::ClaudeEnd;
use crate::units::queue::{AttemptEnd, QueueEntry};

/// How a worker ended, as DP3 sorts it.
#[derive(Debug, Clone, PartialEq)]
pub enum WorkerEnd {
    Succeeded,
    /// Throttle (`AttemptEnd::Throttled`) or lost, supervisor lost or daemon stop
    /// (`AttemptEnd::Lost`), with a line saying which.
    Requeue(AttemptEnd, String),
    OwnFailure(String),
}

/// None while the invocation has not ended or its processes are not released
/// (`Ownership::Held` and `Ownership::Unverified` alike).
pub fn native_end(state: &NativeUnitState, cancel: Option<&CancelRequest>, started_at: Option<DateTime<Utc>>) -> Option<WorkerEnd>;
/// `throttled`: a lagging signal of this worker at or after its start.
pub fn claude_end(end: &ClaudeEnd, throttled: bool) -> WorkerEnd;
/// The worker's end counts for AD1's growth (returned; not lost, not a daemon stop).
pub fn returned(end: &WorkerEnd) -> bool;

/// What the tick does after `settle`.
#[derive(Debug, Clone, PartialEq)]
pub enum Settled {
    /// Verdict Checking: run the check (DP4).
    ToCheck,
    /// Verdict Passed.
    Passed,
    /// Waiting again on the same rung, attempt raised: write its attempt brief.
    Requeued,
    /// An own failure: call `escalate`.
    OwnFailure(String),
}

/// DP3 for one ended worker. Appends no attempt record for `ToCheck` (the
/// check's verdict appends it) and for `OwnFailure` (`escalate` appends it).
/// A review entry whose worker ended without success is `Requeued` like a lost
/// one; at its third such end it is `Passed`, never `OwnFailure`.
pub fn settle(entry: &mut QueueEntry, end: WorkerEnd, evidence: Option<String>, now: DateTime<Utc>) -> Settled;

/// What an own failure leads to (DP5, DP9).
#[derive(Debug, Clone, PartialEq)]
pub enum Escalation {
    RungUp(Lane),
    /// Top rung: `EXCEPTION_AGENT` at `EXCEPTION_EFFORT`.
    Exception,
    /// The failing output names a path `other` owns: `LEAD_AGENT`.
    Conflict { other: String, other_owns: Vec<String> },
    /// A lead entry failed: verdict Exhausted.
    Exhausted,
}

/// The escalation for an entry that failed; `conflict` is the other unit and its owns.
pub fn escalation(entry: &QueueEntry, conflict: Option<(String, Vec<String>)>) -> Escalation;
/// Applies it: appends the failed attempt's record, then either queues the
/// next attempt (waiting, attempt raised, requeue count 0) or ends the entry Exhausted.
pub fn escalate(entry: &mut QueueEntry, escalation: Escalation, evidence: Option<String>, now: DateTime<Utc>);
```

`decide/checks.rs`:

```rust
use std::path::Path;
use chrono::{DateTime, Utc};
use crate::models::stage::AcceptanceCriterion;
use crate::units::attempt::{CheckRun, Rerun};
use crate::units::queue::UnitQueue;

/// Plan 2's bound on one stage's test jobs queued or running.
pub const MAX_STAGE_TEST_JOBS: usize = 12;

/// A finished test job as the judgment reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct JobOutcome {
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    /// The end of the job's log, both streams under their headings: the text an
    /// excerpt and the conflict match are taken from.
    pub output: String,
    /// (stdout, stderr), each whole: what a criterion's assertions and an adapter
    /// read. None when the job kept none.
    pub streams: Option<(String, String)>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
}

/// What an adapter reads of a failed command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterRead {
    /// Not exactly one invocation a registered adapter recognises.
    None,
    Classified(crate::testrun::RunOutcome),
}

/// When another writer entry ran: (start, end); end None while it runs.
pub type Span = (DateTime<Utc>, Option<DateTime<Utc>>);

/// Whether the criterion holds for the job (exit code, `stdout_contains`,
/// `stdout_not_contains`, `stderr_empty`, timeout), judged by
/// `verify::criteria::assertions::evaluate` over the job's own streams. A criterion
/// with an assertion on output does not hold for a job without streams.
pub fn passes(criterion: &AcceptanceCriterion, job: &JobOutcome) -> bool;
/// `cwd` is the directory the check runs in: the stage's working directory
/// inside its worktree. The same for `rerun_command`.
pub fn adapter_read(command: &str, cwd: &Path, job: &JobOutcome) -> AdapterRead;
/// DP4: the failed tests of the job by name, as one command, when the
/// criterion expects exit code 0 with no output assertion, is one runner
/// invocation an adapter recognises, and the adapter names every failure of the
/// run and can narrow the command to them; None reruns the command whole.
pub fn rerun_command(criterion: &AcceptanceCriterion, cwd: &Path, job: &JobOutcome) -> Option<Rerun>;
/// What a rerun by name says of the unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RerunRead {
    /// Exit code 0, read as passed, and at least `Rerun.expected` tests ran.
    Passed,
    Failed,
    /// A build failure, nothing or too few selected, unparsed output or a timeout:
    /// it cannot stand for the criterion, which is then rerun whole.
    Unproven,
}
pub fn rerun_read(rerun: &Rerun, cwd: &Path, job: &JobOutcome) -> RerunRead;
/// DP4: the job ran alone, with no other writer out during its span.
pub fn attributable(job: &JobOutcome, others: &[Span], now: DateTime<Utc>) -> bool;
/// Indices of commands to submit now, at most `room`.
pub fn to_submit(run: &CheckRun, room: usize) -> Vec<usize>;

/// The verdict of a check run.
#[derive(Debug, Clone, PartialEq)]
pub enum RunVerdict {
    Pending,
    Passed,
    /// A first failure, or a rerun another writer overlapped: run the
    /// failure again when quiet. A failure is never charged on its first showing.
    Unconfirmed,
    /// The unit's own failure, with the first failing command's output tail.
    OwnFailure(String),
}
pub fn run_verdict(run: &CheckRun) -> RunVerdict;

/// The first other writer entry of the queue whose `owns` the output names, from
/// the repository root or from the stage's working directory.
pub fn conflicting_unit(output: &str, unit_id: &str, queue: &UnitQueue, working_dir: Option<&str>) -> Option<(String, Vec<String>)>;
/// Whether `text` names `path` as a whole path (DP9's lexical match).
pub fn names_path(text: &str, path: &str) -> bool;
```

`decide/reviews.rs`:

```rust
use crate::units::queue::{QueueEntry, UnitQueue};

/// The id of the unscoped review; `review-final-<n>` when a unit has that name.
pub const UNSCOPED_REVIEW_ID: &str = "review-final";
/// A report's `scope` may name at most this many files (`MAX_SCOPE_FILES` of
/// `verify/review/report.rs`, private there); more are left to the unscoped review.
pub const MAX_REVIEW_SCOPE: usize = 100;

/// DP6: the scoped review entry of a passed writer entry; None when nothing is
/// due, when more than `MAX_REVIEW_SCOPE` files are, and once the unscoped
/// review was queued: from then on re-reviews are the stage session's.
pub fn scoped_review(queue: &UnitQueue, entry: &QueueEntry, due: &[String]) -> Option<QueueEntry>;
/// DP6: the one unscoped review entry, when it is due.
pub fn unscoped_review(queue: &UnitQueue) -> Option<QueueEntry>;
/// Whether `path` lies at or beneath one of `owns` (component-wise), or matches
/// one as a glob. Both are from the repository root.
pub fn owned(owns: &[String], path: &str) -> bool;
/// DP6: the changed paths no unit of the queue owns, sorted, without duplicates.
pub fn stray_paths(queue: &UnitQueue, changed: &[String]) -> Vec<String>;
```

## 3. `loom/src/units/attempt.rs` (types and two readers real; the rest stubs)

```rust
use std::path::{Path, PathBuf};
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use crate::units::queue::{AttemptEnd, QueueEntry};

/// DP7: the bound of one excerpt.
pub const MAX_EXCERPT_BYTES: usize = 16 * 1024;
/// Most bytes of a check run, evidence or stray file.
pub const MAX_RECORD_BYTES: u64 = 1_048_576;

/// How one attempt ended, kept for the next attempt's brief.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub attempt: u32,
    pub lane: String,
    pub end: AttemptEnd,
    /// One line: how it ended.
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report_tail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_tail: Option<String>,
}

/// One command of a unit's check.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckCommand {
    /// Stored before the job is submitted, so that a restart submits the same job.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<CommandResult>,
    /// The rerun when it is narrower than the criterion's own command (the failed
    /// tests by name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rerun: Option<Rerun>,
}

/// A rerun of failed tests by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rerun {
    pub command: String,
    /// How many tests the runner counts when every named one ran
    /// (`TestRunnerAdapter::counted_tests`).
    pub expected: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum CommandResult {
    Passed,
    /// The command was refused by plan 2's runner: no failure (DP4).
    Refused { reason: String },
    /// `attributable`: the job ran alone (no other writer entry was started during it).
    Failed { attributable: bool, output_tail: String },
}

/// The check of one attempt: `<work_dir>/units/<stage>/checks/<unit>-<attempt>.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckRun {
    pub unit_id: String,
    pub attempt: u32,
    /// One per criterion of the entry's `check`, in order.
    pub commands: Vec<CheckCommand>,
    /// The rerun of a failed check (DP4): every first failure gets one. Its
    /// result is final only when no other writer entry ran during its span;
    /// otherwise it is void and run again at the next quiet tick, at most
    /// `MAX_VOID_CONFIRMATIONS` times. True from the rerun's submission until its
    /// result is judged: a void rerun is counted once and sets it back to false.
    pub confirming: bool,
    /// Confirmation runs another writer overlapped.
    #[serde(default)]
    pub void_confirmations: u8,
    /// The output tail of the first failing run, kept when its commands are
    /// cleared for a confirmation, so an undecided entry shows both outputs; the
    /// job's reason when the check could not run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_failure: Option<String>,
    /// When the attempt's worker ended. The entry wrote the tree from its
    /// `started_at` to here, and not while its own check ran.
    pub worker_ended_at: DateTime<Utc>,
    /// Jobs of this run that ended without running their command.
    #[serde(default)]
    pub lost_runs: u8,
}

/// After this many void confirmation runs the entry is `Verdict::Undecided`.
pub const MAX_VOID_CONFIRMATIONS: u8 = 3;
/// After this many jobs that could not run the entry is `Verdict::Undecided`.
pub const MAX_LOST_RUNS: u8 = 3;

/// A review entry's brief, as DP6 lists it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReviewBrief {
    pub review_id: String,
    /// The reviewed unit; None for the unscoped review.
    pub unit_id: Option<String>,
    pub scope: Option<Vec<String>>,
    /// NS5: what the subagents of the unit's native attempts did, as
    /// `native_worker::index::family_record` writes it (it says when the
    /// provider reported its children incompletely); for the unscoped review, of
    /// every unit of the stage. None when no attempt had children.
    pub family: Option<String>,
    pub stray: Vec<String>,
    /// The stage's description and its acceptance commands: what the change is for.
    pub description: Option<String>,
    pub acceptance: Vec<String>,
    /// One line per open finding a reviewer may resolve: its id, severity, file,
    /// line and claim. A scoped review gets those on files of its scope, the
    /// unscoped one gets all.
    pub open_findings: Vec<String>,
}

pub fn check_run_path(stage_id: &str, unit_id: &str, attempt: u32) -> PathBuf;        // relative to the work dir
pub fn load_check_run(work_dir: &Path, stage_id: &str, unit_id: &str, attempt: u32) -> Result<Option<CheckRun>>;
pub fn save_check_run(work_dir: &Path, stage_id: &str, run: &CheckRun) -> Result<()>;
pub fn save_evidence(work_dir: &Path, stage_id: &str, unit_id: &str, evidence: &Evidence) -> Result<String>; // the relative path
pub fn load_evidence(work_dir: &Path, relative: &str) -> Result<Option<Evidence>>;
pub fn tail(text: &str, max: usize) -> String;
pub fn write_attempt_brief(work_dir: &Path, worktree: &Path, stage_id: &str, entry: &QueueEntry) -> Result<PathBuf>;
pub fn write_fix_brief(work_dir: &Path, stage_id: &str, unit_id: &str, bytes: &[u8]) -> Result<PathBuf>;
pub fn write_review_brief(work_dir: &Path, stage_id: &str, brief: &ReviewBrief) -> Result<PathBuf>;
/// The bytes a native start reads and the absolute path it is shown under.
pub fn start_brief(work_dir: &Path, worktree: &Path, entry: &QueueEntry) -> Result<(Vec<u8>, PathBuf)>;
pub fn native_report_tail(work_dir: &Path, stage_id: &str, invocation_id: &str) -> Option<String>;
pub fn claude_report_tail(transcript: &Path) -> Option<String>;
pub fn save_stray(work_dir: &Path, stage_id: &str, paths: &[String]) -> Result<()>;

/// REAL in the skeleton: `<work_dir>/units/<stage-id>/stray.json`.
pub fn stray_path(work_dir: &Path, stage_id: &str) -> Result<PathBuf>;
/// REAL in the skeleton: the stray paths the daemon listed (DP6), empty when
/// the file is absent. Read with `crate::fs::safe_read::read_bounded`
/// (no-follow at every component beneath the work directory; bound `MAX_RECORD_BYTES`; `host_verify::store_fs` is private to `host_verify`); the file is a JSON array of strings. Stage
/// claude-units' watch prints them.
pub fn load_stray(work_dir: &Path, stage_id: &str) -> Result<Vec<String>>;
```

`AttemptEnd` of `shared-types.md` derives `Serialize, Deserialize` (it is part of `AttemptRecord`), so `Evidence` compiles.

## 4. `loom/src/units/queue.rs`: dropping a stage's queue (real)

```rust
/// Removes the stage's queue file, its token directories (`admitted/`, `claimed/`),
/// `attempts/`, `checks/`, `evidence/` and `stray.json`, beneath the work
/// directory without following a symlink, under the queue's own lock. Absent
/// files are no error. Called by `loom stage reset`, by `loom stage retry` and
/// when a stage gets a new worktree, each under the stage admission lock: a new
/// stage attempt starts from a new queue.
pub fn discard(work_dir: &Path, stage_id: &str) -> Result<()>;
```

At 62beb743c nothing drops a stage's verification records at reset or retry; both cancel the stage's host job. After plans 1 to 3 both also drop the attempt's records with `crate::unit_claims::forget(work_dir, stage_id)` while the stage admission lock is held. `orchestrator/core/spawn_setup.rs::forget_for_new_worktree` drops them too when a start finds no worktree of the stage and creates one: the work the queue calls passed went with the old worktree. The three calls go directly after those:

- `loom/src/commands/stage/state/loop_recovery/mod.rs::reset_and_cancel`: after `crate::unit_claims::forget(..)?;`, while `_admission` is held: `crate::units::queue::discard(work_dir, stage_id)?;`
- `loom/src/commands/stage/skip_retry.rs::forget_attempt_records`: its last call `crate::unit_claims::forget(..)` gains a `?`, and `crate::units::queue::discard(work_dir, stage_id)` follows as the function's value. Its caller `retry_in` already holds the admission lock: take no second one, it would block.
- `loom/src/orchestrator/core/spawn_setup.rs::forget_for_new_worktree`: `crate::units::queue::discard(work_dir, stage_id)` with a context line, before its final `Ok(())`; an error is the function's error, so the start is not made over an old queue. `start_stage` holds the admission lock there: take no second one.

A stage relaunched for a context handoff, a crash or a deferred launch keeps its queue: those are the same stage attempt (CU6: the replacing session finds the same tokens). `skip_retry.rs` holds 385 lines and `loop_recovery/mod.rs` 376 after plans 1 to 3; the calls add one or two lines each, so no file is split. Add no doc comment there.

## 5. `loom/src/orchestrator/scheduling_report.rs`: two lists

SK8 pins `provider_limits`; this is the shape dispatch fills, and a second list for item CU3:

```rust
/// A working limit that stands on a provider (AD1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderLimit {
    pub provider: crate::models::stage::Implementer,
    pub limit: usize,
    pub cut_from: usize,
    pub signal_at: DateTime<Utc>,
}

/// A queue entry whose Claude start could not be tied to it (CU3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnboundUnit {
    pub stage_id: String,
    pub unit_id: String,
    pub agent_type: String,
    pub since: DateTime<Utc>,
}
```

`SchedulingReport` gains `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub native_subagents: Vec<String>,` (the lines of `native_worker::subagent_gate::state_lines`, one per native provider a stage licenses, rendered as they are), `#[serde(default, skip_serializing_if = "Option::is_none")] pub provider_limits: Option<Vec<ProviderLimit>>,` and `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub unbound_units: Vec<UnboundUnit>,`; every literal (`rg -n "SchedulingReport \{" loom/src`: `stage_executor.rs`, the two lane-note modules and `scheduling_report_tests.rs`) gains `native_subagents: Vec::new(), provider_limits: None, unbound_units: Vec::new(),`. Each renders as one alert line wherever the report's other alerts render (the skeleton worker finds them from `codex_lane_unavailable`'s readers): `<provider>: working limit <limit> since <signal_at>, cut from <cut_from> after a throttle` and `<stage>/<unit>: its <agent_type> start could not be tied to the unit since <since>; it ends when every unbound <agent_type> worker of the session has returned`.

**`state_lines` must be inert in the skeleton.** `stage_executor.rs::publish_scheduling_report` calls it on every scheduling pass (worker w6 of dispatch), so a `todo!` there fails every daemon test until stage native-subagents merges. The skeleton writes its body as `Vec::new()` with the marker text in a comment, as it does for `launch_decision`.

## 6. Test module lines and the live ports file (the stage's main agent, not the skeleton)

The contract files of stage `dispatch` and their module lines are the skeleton's (merge list, "Contract files the skeleton declares"): `units/decide/ladder_contract_tests.rs`, `units/request_contract_tests.rs`, `orchestrator/core/unit_dispatch/tick_contract_tests.rs`, `host_verify/submit_quiet_units_contract_tests.rs` and `commands/verify/units_contract_tests.rs`. The stage's contract writer fills them. No main agent and no worker creates, empties or edits one.

Before the workers start, the main agent of `dispatch`:

1. moves `pub(super) struct LivePorts` and `impl UnitPorts for LivePorts` from `unit_dispatch/ports.rs` into the new file `unit_dispatch/live_ports.rs` (its imports included; the stub bodies as they are) and adds `mod live_ports;` to the module lines of `unit_dispatch.rs`;
2. adds these lines and creates each named test file empty:

```rust
// loom/src/units/decide/fill.rs, ready.rs, ends.rs, checks.rs, reviews.rs, and
// loom/src/units/attempt.rs, loom/src/units/request.rs, at the end of each
#[cfg(test)]
#[path = "<name>_tests.rs"]
mod tests;

// loom/src/orchestrator/core/unit_dispatch/{stage_pass,review_pass,check_jobs,place_pass,fill,stages,live_ports}.rs,
// at the end of each
#[cfg(test)]
#[path = "<name>_tests.rs"]
mod tests;
```

3. creates `unit_dispatch/review_pass.rs` holding the doc line `//! Reviews of one stage's pass (common.md DP6).` and its test module line, and adds `mod review_pass;` to the module lines of `unit_dispatch.rs`. It also adds to `unit_dispatch/stage_pass.rs` the stub `pub(super) fn next_brief(_work_dir: &Path, _worktree: &Path, _stage_id: &str, _entry: &mut QueueEntry, _warned: &mut HashSet<String>) { todo!("replaced by stage dispatch") }` with its imports, so that workers w4 and w8 compile side by side.

Empty files: `loom/src/units/decide/{fill,ready,ends,checks,reviews}_tests.rs`, `loom/src/units/attempt_tests.rs`, `loom/src/units/request_tests.rs`, `loom/src/orchestrator/core/unit_dispatch/{stage_pass,review_pass,check_jobs,place_pass,fill,stages,live_ports}_tests.rs`. A `#[path]` inside `decide/fill.rs` resolves beside that file, in `decide/`.

## 7. Nothing else

`units::request` is pinned in the native-lane surface. The fill call in `stage_executor.rs` and the edit of `submit_quiet_writers.rs` are dispatch's own.
