# The shared types of the skeleton stages

Read `doc/plans/briefs/native-units-and-admission/common.md` first. This file pins the declarations that more than one stage of the plan reads. A worker of a skeleton stage (`queue-skeleton`, `native-skeleton`) writes them as given; a worker of a later stage reads them and adds no field. A declaration that cannot compile against the tree at the stage base is reported, never bent. Every path is relative to the repository root. Statements about existing code were read at 3d7d3271f.

Conventions: every type derives `Debug, Clone, PartialEq`; a type that is written to a file also derives `Serialize, Deserialize` with `#[serde(deny_unknown_fields)]` on structs and `#[serde(rename_all = "kebab-case")]` on enums; optional fields carry `#[serde(default, skip_serializing_if = "Option::is_none")]`; times are `chrono::DateTime<chrono::Utc>`; fallible functions return `anyhow::Result`. The provider type is the existing `crate::models::stage::Implementer` (`Claude`, `Codex`, `Agy`; kebab-case serde). `crate::native_worker::model::Provider` (`Codex`, `Agy`) stays the native lane's own type; `units::lane::native_provider(Implementer) -> Option<Provider>` converts. The lane type is plan 3's `crate::models::stage::units::Lane`; no file of this plan declares another.

Derives beyond those a declaration below shows (the skeleton writes them): `UnitKind`, `UnitState`, `Verdict`, `AttemptEnd`, `WaitReason` and `ShiftReason` derive `Copy` and `Eq`; `AttemptEnd`, `Worker`, `AttemptRecord`, `StartRefusal` and `QueueEntry` derive `Serialize` and `Deserialize` (they are part of the queue file); `ProviderAdmission` and `AdmissionState` derive `Default` (a fresh state holds `None` everywhere). An optional field that is empty is left out of the file. `Verdict::Undecided` is a check whose confirmation run another writer overlapped three times: the entry is charged nothing, stays pending (it holds the gate) and waits for the stage session, which takes it over with a fix request.

## `loom/src/units/lane.rs` (real bodies in the skeleton)

The lane type is plan 3's: `crate::models::stage::units::Lane`, an enum of ten variants (`Haiku`, `Sonnet`, `Opus`, `CodexLuna`, `CodexTerra`, `CodexSol`, `CodexAstra`, `AgyHelium`, `AgyNeon`, `AgyCarbon`) with `as_str`, `provider` and `is_floor`, built by plan 3's stage `compiled-skeleton`. It exists at 92a48901c in `loom/src/models/stage/units.rs`. This module declares no lane type and no parser; it adds the order and the table over that enum.

```rust
use crate::models::stage::units::Lane;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place { Floor, Middle, Top }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Starts {
    /// A Claude agent type and the model its definition names.
    Agent { agent_type: &'static str, model: &'static str },
    /// A native model id.
    Model { id: &'static str },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RungSpec {
    pub starts: Starts,
    pub effort: &'static str,
    pub place: Place,
}

/// A provider's lanes, lowest rung first.
pub fn ladder(provider: Implementer) -> &'static [Lane];
/// The lane's place on its own ladder, 0 at the bottom.
pub fn rung(lane: Lane) -> u8;
pub fn spec(lane: Lane) -> &'static RungSpec;
pub fn rung_up(lane: Lane) -> Option<Lane>;
pub fn entry_lane(from: Lane, to: Implementer, mechanical: bool) -> Lane;
pub fn effort(lane: Lane, mechanical: bool) -> &'static str;
pub fn native_provider(provider: Implementer) -> Option<crate::native_worker::model::Provider>;
```

The table, lowest rung first:

| Provider | Rung | Lane | `starts` | `effort` | `place` |
| --- | --- | --- | --- | --- | --- |
| Claude | 0 | `Lane::Haiku` | `Agent { "loom-software-developer", "haiku" }` | `high` | Floor |
| Claude | 1 | `Lane::Sonnet` | `Agent { "loom-software-engineer", "sonnet" }` | `medium` | Middle |
| Claude | 2 | `Lane::Opus` | `Agent { "loom-senior-software-engineer", "opus" }` | `medium` | Top |
| Codex | 0 | `Lane::CodexLuna` | `Model { CODEX_IMPLEMENTER_MODEL_LUNA }` | `medium` | Floor |
| Codex | 1 | `Lane::CodexTerra` | `Model { CODEX_IMPLEMENTER_MODEL_TERRA }` | `high` | Floor |
| Codex | 2 | `Lane::CodexSol` | `Model { CODEX_IMPLEMENTER_MODEL_SOL }` | `high` | Middle |
| Codex | 3 | `Lane::CodexAstra` | `Model { CODEX_IMPLEMENTER_MODEL_ASTRA }` | `high` | Top |
| agy | 0 | `Lane::AgyHelium` | `Model { AGY_MODEL_HELIUM }` | `high` | Floor |
| agy | 1 | `Lane::AgyNeon` | `Model { AGY_MODEL_NEON }` | `medium` | Middle |
| agy | 2 | `Lane::AgyCarbon` | `Model { AGY_MODEL_CARBON }` | `high` | Top |

The model constants are those of `loom/src/codex.rs` and `loom/src/agy/mod.rs` (read at 3d7d3271f).

- `ladder(p)` holds exactly the lanes whose `provider()` is `p`; a test asserts that for all ten variants, so a lane plan 3 adds later fails this module's tests until it has a row.
- `rung_up` gives the next lane of the same ladder, `None` at the top.
- `entry_lane(from, to, mechanical)` gives the lane a unit takes on entering provider `to`: the lowest lane of `to` whose place equals the place of `from`. Two exceptions, both for Codex: a Floor unit enters at `CodexLuna` only when `mechanical` is true and at `CodexTerra` otherwise; a Top unit enters at `CodexSol`, never at `CodexAstra`.
- `effort(lane, mechanical)`: the table's effort; `medium` when `mechanical` is true and the lane is `Haiku`, `CodexTerra` or `AgyHelium`. It never returns `xhigh`.
- The floor test is plan 3's `Lane::is_floor`. A test here asserts it agrees with `Place::Floor` for all ten variants.
- Tests: one per lane for `spec`, `rung` and `rung_up`; one per pair of providers and place for `entry_lane`; `CodexAstra` is never the result of `entry_lane`; `CodexLuna` is the result only with `mechanical` true.

## `loom/src/units/queue.rs` (types and file access real in the skeleton)

```rust
pub const QUEUE_VERSION: u32 = 1;
pub const MAX_QUEUE_BYTES: u64 = 1_048_576;
/// Seconds after the first refusal of a native start from which the entry no
/// longer counts as moving: the watch reports it and a fix request may take it over.
pub const REFUSED_GRACE_SECS: i64 = 60;

pub enum UnitKind { Implement, Review, Fix, Lead }
pub enum UnitState { Waiting, Admitted, Started, Ended }
pub enum Verdict { Checking, Unconfirmed, Passed, Exhausted, Undecided }

/// How one finished attempt ended.
pub enum AttemptEnd { Passed, OwnFailure, Throttled, Lost }

/// Who runs the current attempt.
#[serde(rename_all = "kebab-case")]
pub enum Worker {
    Claude { agent_id: String },
    Native { invocation_id: String },
    /// A claimed Claude spawn whose start row could not be tied to this unit (item CU3 of common.md).
    Unbound { agent_type: String, since: DateTime<Utc> },
}

pub struct AttemptRecord {
    pub attempt: u32,
    pub lane: String,
    pub started_at: Option<DateTime<Utc>>,
    pub ended_at: DateTime<Utc>,
    pub end: AttemptEnd,
    /// Path of the evidence file under the work directory, when one was kept.
    pub evidence: Option<String>,
}

/// Why the daemon cannot move an entry on.
pub struct StartRefusal {
    /// The first refusal of the current run of refusals.
    pub since: DateTime<Utc>,
    /// The newest refusal's text, as the session reads it.
    pub text: String,
}

pub struct QueueEntry {
    pub id: String,
    pub kind: UnitKind,
    /// Plan 3's enum; it serialises as the lane's one spelling, for example "haiku".
    pub lane: Lane,
    /// Claude entries: the agent type to spawn. Review entries: "loom-code-reviewer".
    pub agent_type: Option<String>,
    /// Absent for a review entry: the guard's reviewer pin decides at spawn time.
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Path the worker is told to read: the unit's brief, or the attempt brief.
    pub brief: String,
    /// The unit's own brief, as the plan names it. Never changes.
    pub plan_brief: String,
    pub after: Vec<String>,
    pub owns: Vec<String>,
    /// Plan 3's unit check: `crate::models::stage::AcceptanceCriterion` (the `checks` module is private), string or map form.
    pub check: Vec<AcceptanceCriterion>,
    /// Review entries: the files to review; None is an unscoped round.
    pub scope: Option<Vec<String>>,
    pub mechanical: bool,
    pub open_design: bool,
    pub attempt: u32,
    pub same_rung_requeues: u8,
    pub state: UnitState,
    pub held: bool,
    pub ready_since: Option<DateTime<Utc>>,
    /// Why the entry stands still for a reason outside the queue: its native start
    /// is refused or its brief cannot be read, the stage's unit-claims record cannot
    /// be read, or (state Started) its native worker ended and its processes are not
    /// proven stopped. Cleared when the reason is gone or the worker started.
    pub refused: Option<StartRefusal>,
    /// When the worker started; for a native entry in Admitted, when its start was
    /// decided, which is before its invocation is created.
    pub started_at: Option<DateTime<Utc>>,
    pub worker: Option<Worker>,
    pub verdict: Option<Verdict>,
    pub attempts: Vec<AttemptRecord>,
}

pub struct UnitQueue {
    pub v: u32,
    pub stage_id: String,
    pub unscoped_review_queued: bool,
    /// Set when every writer entry has passed and no review entry is out;
    /// cleared by whoever adds or takes over a writer entry afterwards.
    pub drained_at: Option<DateTime<Utc>>,
    pub units: Vec<QueueEntry>,
}

impl QueueEntry {
    /// Implement, fix and lead entries write the tree; review entries do not.
    pub fn is_writer(&self) -> bool;
    /// Waiting, admitted or started; or ended with verdict Checking, Unconfirmed or Undecided.
    pub fn is_pending(&self) -> bool;
    /// Admitted or started: the entry counts against its provider's working limit.
    pub fn holds_slot(&self) -> bool;
}

pub fn units_dir(work_dir: &Path) -> PathBuf;                  // <work_dir>/units
pub fn stage_dir(work_dir: &Path, stage_id: &str) -> Result<PathBuf>; // validates the stage id
pub fn load(work_dir: &Path, stage_id: &str) -> Result<Option<UnitQueue>>;
/// Locks the stage's queue, loads it (an empty queue when the file is absent), runs f, saves.
pub fn update<T>(work_dir: &Path, stage_id: &str, f: impl FnOnce(&mut UnitQueue) -> Result<T>) -> Result<T>;
/// Ids of the pending writer entries; empty when the stage has no queue file.
pub fn pending_writers(work_dir: &Path, stage_id: &str) -> Vec<String>;
/// Stage ids that have a queue file under this work directory.
pub fn stages(work_dir: &Path) -> Vec<String>;
```

Rules the file access keeps:

- The queue file is `<work_dir>/units/<stage-id>/queue.json`. Only the daemon process calls `update`. Every other process calls `load`, `pending_writers` or `stages`.
- Opens go beneath the work directory without following a symlink, through the helpers the verification store uses (`loom/src/host_verify/store_fs.rs` at 3d7d3271f; a worker names the helper it reused in its report). A file above `MAX_QUEUE_BYTES`, a symlink or an unreadable document is an error from `load` and `update`, and `pending_writers` then returns one id, `"<unreadable queue>"`, so an unreadable queue holds the gate and never opens it.
- `update` writes through a temporary file and a rename in the same directory.
- A stage id and a unit id are validated before they enter a path: a unit id matches `^[a-z0-9][a-z0-9-]*$` and is at most 64 bytes.

## `loom/src/units/token.rs` (types real; `claim` and `give_back` are stage `claude-units`)

```rust
/// One admitted Claude entry, as the spawn guard reads it.
pub struct ClaimToken {
    pub unit_id: String,
    pub attempt: u32,
    pub kind: UnitKind,
    pub agent_type: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub prompt_head: String,
    pub scope: Option<Vec<String>>,
    pub admitted_at: DateTime<Utc>,
}

pub fn prompt_head(stage_id: &str, unit_id: &str, attempt: u32, brief: &str) -> String;
pub fn admitted_dir(work_dir: &Path, stage_id: &str) -> Result<PathBuf>; // .../admitted
pub fn claimed_dir(work_dir: &Path, stage_id: &str) -> Result<PathBuf>;  // .../claimed
pub fn write(work_dir: &Path, stage_id: &str, token: &ClaimToken) -> Result<()>;
pub fn admitted(work_dir: &Path, stage_id: &str) -> Result<Vec<ClaimToken>>;
pub fn claimed(work_dir: &Path, stage_id: &str) -> Result<Vec<ClaimToken>>;
```

`write` first removes `claimed/<unit-id>.json` when it exists: a token of an earlier attempt never reads as a live claim of the next one.

`prompt_head` returns exactly:

```text
Unit <unit-id>, attempt <n>, stage <stage-id>. Your brief: <brief>. Read it in full before anything else.
```

## `loom/src/units/admission.rs` (types and file access real; transitions are stage `admission`)

```rust
pub struct ProviderAdmission {
    /// The user's ceiling; absent when the key is unset or 0.
    pub ceiling: Option<usize>,
    /// The working limit; absent until a lagging signal sets one and after it is dropped.
    pub limit: Option<usize>,
    /// The count the standing limit was cut from.
    pub cut_from: Option<usize>,
    pub last_throttle_at: Option<DateTime<Utc>>,
    /// The end of the last quiet hold period for which the limit was doubled;
    /// absent after a cut and when no limit stands.
    pub grown_at: Option<DateTime<Utc>>,
}

pub struct AdmissionState {
    pub claude: ProviderAdmission,
    pub codex: ProviderAdmission,
    pub agy: ProviderAdmission,
}

impl ProviderAdmission {
    /// The lower of the ceiling and the limit; None when neither stands.
    pub fn bound(&self) -> Option<usize>;
}
impl AdmissionState {
    pub fn of(&self, provider: Implementer) -> &ProviderAdmission;
    pub fn of_mut(&mut self, provider: Implementer) -> &mut ProviderAdmission;
}

pub fn load(work_dir: &Path) -> Result<Option<AdmissionState>>;  // <work_dir>/units/admission.json
pub fn save(work_dir: &Path, state: &AdmissionState) -> Result<()>;
```

No provider has a bound by default: a fresh `AdmissionState` holds `None` in every field. The further types of this file (the tick's facts) are in the skeleton surface of stage `admission`.

## `loom/src/units/throttle.rs` (type real; the marker table is stage `throttle-signals`)

```rust
pub enum ThrottleSource { CodexError, CodexTurnFailed, AgyPromptError, ClaudeApiError }

pub struct ThrottleSignal {
    pub provider: Implementer,
    pub at: DateTime<Utc>,
    pub source: ThrottleSource,
}
```

## `loom/src/units/waits.rs` (real in the skeleton)

```rust
pub struct WaitTotal { pub secs: u64, pub count: u64 }

/// Why a ready worker waited.
pub enum WaitReason { WorkingLimit, Ceiling }

/// Why a unit started on another provider than its lane's.
pub enum ShiftReason { LeadingSignal, NoRoom, LaneUnavailable }

pub struct ProviderWaits {
    pub behind_limit: WaitTotal,
    pub behind_ceiling: WaitTotal,
    /// Units that left this provider, by reason.
    pub shifted_leading: u64,
    pub shifted_no_room: u64,
    pub shifted_unavailable: u64,
}

pub struct Waits {
    /// The plan these totals belong to; totals of another plan are discarded on load.
    pub plan_id: String,
    pub stages: WaitTotal,
    pub claude: ProviderWaits,
    pub codex: ProviderWaits,
    pub agy: ProviderWaits,
}

/// `plan_id` is everywhere the `[plan]` table's `plan_id` of the work directory's
/// config.toml, the id the daemon holds as `config.plan_id`; never the run id
/// `plan_stats::identity` builds from it.
pub fn load(work_dir: &Path, plan_id: &str) -> Result<Waits>;      // <work_dir>/units/waits.json; zeros when absent or of another plan
pub fn note_stage_wait(work_dir: &Path, plan_id: &str, secs: u64) -> Result<()>;
pub fn note_worker_wait(work_dir: &Path, plan_id: &str, provider: Implementer, reason: WaitReason, secs: u64) -> Result<()>;
pub fn note_shift(work_dir: &Path, plan_id: &str, from: Implementer, reason: ShiftReason) -> Result<()>;
```

Only the daemon writes `waits.json`. A file that names another plan is replaced on the first write, so totals never carry from one run into the next.

## The native journal event

In `loom/src/native_worker/model.rs`, enum `NativeEvent`, one variant:

```rust
/// The provider reported a throttle. will_retry: the provider retries by itself.
Throttled { will_retry: bool },
```

In `NativeUnitState`, one field, set by `index_fold::fold` from the newest `Throttled` event:

```rust
/// Time and will_retry of the newest throttle event of this invocation.
pub throttle: Option<(DateTime<Utc>, bool)>,
```

A test or contract outside stage `native-lane` never writes a `NativeUnitState { .. }` literal: that stage deletes the field `after` in a worktree beside the others, and a literal must name it at the stage base. It builds a state with `crate::native_worker::index::fold(manifest, &events)` and assigns the fields it needs.

`model.rs` holds 384 lines at 92a48901c against a limit of 400. The skeleton worker measures it at the stage base and, when the two additions would pass the limit, first moves the `impl NativeEvent` block into a sibling file by the `#[path = "..."] mod` pattern the directory already uses (`index.rs`, `admission.rs`, `store.rs`).
