# admission: the skeleton surface

Read `doc/plans/briefs/native-units-and-admission/common.md` and `queue-skeleton/shared-types.md` first. This file lists what the skeleton stages (`queue-skeleton` and `native-skeleton`) merge for stage `admission`: the types the stage `dispatch` fills and passes, and the functions it calls, with stub bodies. Every stub body is `todo!("replaced by stage admission")`, with each unread parameter written with a leading underscore. Types, constants and the accessors marked "real" get their bodies in the skeleton. Statements about existing code were read at 3d7d3271f.

## `loom/src/quota/mod.rs`: one module line

Beside `pub mod poller;`:

```rust
pub mod pressure;
```

The line sits in the skeleton because `units::place` calls `quota::pressure` and both must compile while stage `admission`'s workers run side by side. Stage `admission` then edits no line of `quota/mod.rs`.

## `loom/src/quota/pressure.rs`: new file

```rust
//! Quota pressure: which provider readings count, and how full they are.
//! Pure functions over a reading and a clock in epoch seconds.

use super::ProviderQuota;

/// The default of `ceilings.shift_percent`: a fresh window at or above this
/// used percent is a leading signal unless it resets soon.
pub const QUOTA_PRESSURE_PERCENT: f64 = 75.0;
/// A window that resets within this many seconds presses nothing.
pub const PRESSURE_MIN_SECS_TO_RESET: i64 = 1800;

/// The reading when it is recent, error-free and carries a window; else None.
pub fn fresh(provider: Option<&ProviderQuota>, now: i64) -> Option<&ProviderQuota> {
    todo!("replaced by stage admission")
}

/// The leading signal: true when the fresh reading has a window at or above
/// `threshold_percent` (the user's `ceilings.shift_percent`) that does not
/// reset within `PRESSURE_MIN_SECS_TO_RESET`. False for a stale, failed or
/// missing reading.
pub fn under_pressure(provider: Option<&ProviderQuota>, now: i64, threshold_percent: f64) -> bool {
    todo!("replaced by stage admission")
}

/// The highest used percent over the fresh reading's windows; None without one.
pub fn used_percent(provider: Option<&ProviderQuota>, now: i64) -> Option<f64> {
    todo!("replaced by stage admission")
}
```

In every stub of this file a parameter the body does not read is written with a leading underscore (`_provider`, `_now`, `_threshold_percent`), so the lint run with `-D warnings` passes; stage `admission` restores the names given here.

## `loom/src/units/admission.rs`: additions beside the shared types

The shared types are those of `shared-types.md`: `ProviderAdmission { ceiling: Option<usize>, limit: Option<usize>, cut_from: Option<usize>, last_throttle_at: Option<DateTime<Utc>>, grown_at: Option<DateTime<Utc>> }` with `bound() -> Option<usize>` (the lower of `ceiling` and `limit`, None when neither stands), and `AdmissionState { claude, codex, agy }` with `of`/`of_mut`. Stage `admission` adds:

```rust
use crate::units::throttle::ThrottleSignal;

/// After a cut, further lagging signals of the provider inside this many
/// seconds of the last one move `last_throttle_at` and cut nothing: one
/// overload episode is one cut. Unmeasured (no throttle was ever observed);
/// revisit on the first real one.
pub const BACKOFF_HOLD_SECS: i64 = 60;

/// The user's ceilings as read on this tick (`ceilings.claude_workers`,
/// `ceilings.codex_workers`, `ceilings.agy_workers`). None or Some(0) is no ceiling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ceilings {
    pub claude: Option<usize>,
    pub codex: Option<usize>,
    pub agy: Option<usize>,
}

/// One provider's facts from one daemon tick.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ProviderTick {
    /// AD2: the provider's entries admitted or started before this tick's
    /// placement, plus its entries whose worker returned on this tick, plus the
    /// live children of its native units: the count a signal was seen at.
    pub count: usize,
    /// The start time of each attempt of this provider whose worker returned
    /// on this tick (ended with success, own failure or by throttle; not lost,
    /// not cancelled by a daemon stop). None when the attempt was never bound.
    pub ended_starts: Vec<Option<DateTime<Utc>>>,
    /// The previous tick left an entry of this provider waiting for room
    /// (placement answered Wait). False on the first tick after a restart.
    pub waiting_for_room: bool,
}

/// Everything one tick tells admission.
#[derive(Debug, Clone, PartialEq)]
pub struct TickFacts {
    /// The tick's clock value, for the recovery by time.
    pub now: DateTime<Utc>,
    pub ceilings: Ceilings,
    /// Every lagging signal read on this tick, of any provider, in any order.
    pub throttles: Vec<ThrottleSignal>,
    pub claude: ProviderTick,
    pub codex: ProviderTick,
    pub agy: ProviderTick,
}

impl Ceilings {
    /// Real in the skeleton: the provider's field.
    pub fn of(&self, provider: Implementer) -> Option<usize>;
}

impl TickFacts {
    /// Real in the skeleton: the provider's field.
    pub fn of(&self, provider: Implementer) -> &ProviderTick;
    /// Real in the skeleton.
    pub fn of_mut(&mut self, provider: Implementer) -> &mut ProviderTick;
}

impl AdmissionState {
    /// The state with no admission file: the given ceilings, no working
    /// limit, no signal.
    pub fn with_ceilings(ceilings: &Ceilings) -> AdmissionState {
        todo!("replaced by stage admission")
    }
}

/// AD1: the ceiling read on this tick. Some(0) and None are no ceiling; a
/// standing limit above the ceiling is lowered to it. Nothing else changes.
pub fn apply_ceiling(state: &ProviderAdmission, ceiling: Option<usize>) -> ProviderAdmission {
    todo!("replaced by stage admission")
}

/// `apply_ceiling` for all three providers.
pub fn apply_ceilings(state: &AdmissionState, ceilings: &Ceilings) -> AdmissionState {
    todo!("replaced by stage admission")
}

/// AD1: one lagging signal of this provider at time `at`, with the
/// provider's count. Dropped when `at` is at or before `last_throttle_at`;
/// inside the hold after a cut it only moves `last_throttle_at`; otherwise
/// it cuts: a standing limit halves, else the limit becomes half of `count`
/// and `cut_from` records the count.
pub fn on_throttle(state: &ProviderAdmission, count: usize, at: DateTime<Utc>) -> ProviderAdmission {
    todo!("replaced by stage admission")
}

/// AD1: one attempt of this provider returned. With a standing limit, a
/// clean attempt (started, and no lagging signal of this provider at or
/// after its start) and an entry waiting for room, the limit rises by one;
/// at `cut_from`, or the ceiling when one stands, it is dropped. Otherwise
/// unchanged. A leading signal never
/// holds a limit down: growth reads no quota window.
pub fn on_clean_end(
    state: &ProviderAdmission,
    started_at: Option<DateTime<Utc>>,
    waiting_for_room: bool,
) -> ProviderAdmission {
    todo!("replaced by stage admission")
}

/// AD1, recovery by time: with a standing limit, each full hold period
/// between the later of `last_throttle_at` and `grown_at` and `now` doubles
/// the limit; at `cut_from`, or the ceiling when one stands, it is dropped.
/// Otherwise unchanged.
pub fn on_quiet_time(state: &ProviderAdmission, now: DateTime<Utc>) -> ProviderAdmission {
    todo!("replaced by stage admission")
}

/// AD1 for one tick: for each provider, its ceiling, then its signals in
/// time order, then each returned attempt, then the recovery by time.
pub fn apply_tick(state: &AdmissionState, facts: &TickFacts) -> AdmissionState {
    todo!("replaced by stage admission")
}
```

The skeleton's `admission.rs` already imports `DateTime`, `Utc` and `Implementer` for the shared types. The skeleton writes no test file named `units/admission_limit_tests.rs` and no directory `units/admission/`; stage `admission` creates both.

## `loom/src/units/place.rs`: types real, functions stubs

```rust
//! AD4: where one waiting entry starts, or that it waits.

use crate::models::stage::units::Lane;
use crate::models::stage::{Implementer, Implementers};
use crate::quota::{ProviderQuota, QuotaSnapshot};
use crate::units::admission::ProviderAdmission;
use crate::units::queue::{QueueEntry, UnitKind};
use crate::units::waits::{ShiftReason, WaitReason};

/// What placement reads of one entry.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceInput<'a> {
    pub kind: UnitKind,
    /// The entry's own lane; its provider is `lane.provider()`.
    pub lane: Lane,
    pub mechanical: bool,
    /// No attempt of the entry has ended (`entry.attempts` is empty). Only
    /// such an entry may be placed on another licensed provider (AD4, step 2).
    pub first_attempt: bool,
    /// The stage's `implementers`.
    pub licensed: &'a Implementers,
}

/// One provider as placement sees it on this tick.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderView {
    /// The provider can start a worker: true for Claude; for Codex and agy,
    /// `codex_backend::codex_lane()` / `agy::lane::agy_lane()` is `Native`.
    pub lane_available: bool,
    /// AD2: entries of this provider in state admitted or started, over
    /// every stage this daemon runs, including those admitted earlier this tick.
    pub count: usize,
    /// The user's ceiling (`ProviderAdmission::ceiling`); None is no ceiling.
    pub ceiling: Option<usize>,
    /// The working limit (`ProviderAdmission::limit`); None while none stands.
    pub limit: Option<usize>,
    /// The leading signal: `quota::pressure::under_pressure` at the user's
    /// `ceilings.shift_percent`; false for a stale, failed or missing reading.
    pub under_pressure: bool,
    /// `quota::pressure::used_percent`; None without a fresh reading.
    pub used_percent: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlaceView {
    pub claude: ProviderView,
    pub codex: ProviderView,
    pub agy: ProviderView,
}

/// The answer for one entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Placement {
    /// Admit on `lane`. `shift` is None when the entry starts on its own
    /// provider, else why it left its own provider.
    Admit { lane: Lane, shift: Option<ShiftReason> },
    /// No provider can take it now; the caller sets `ready_since` and records
    /// the reason: the bound that holds the provider it waits on. None only
    /// for a malformed entry (a review, fix or lead entry on a lane that is
    /// not Claude's). A unit whose own lane is unavailable and that no
    /// licensed provider takes is admitted on Claude with `LaneUnavailable`.
    Wait(Option<WaitReason>),
}

impl<'a> PlaceInput<'a> {
    /// The input for a queue entry of a stage that licenses `licensed`.
    pub fn from_entry(entry: &QueueEntry, licensed: &'a Implementers) -> PlaceInput<'a> {
        todo!("replaced by stage admission")
    }
}

impl ProviderView {
    /// What holds this provider at its count: `Ceiling` when a ceiling stands
    /// and `count >= ceiling`; else `WorkingLimit` when a limit stands and
    /// `count >= limit`; else None, which is room.
    pub fn blocked_by(&self) -> Option<WaitReason> {
        todo!("replaced by stage admission")
    }
    /// Room: `blocked_by()` is None.
    pub fn has_room(&self) -> bool {
        todo!("replaced by stage admission")
    }
}

impl PlaceView {
    /// Real in the skeleton: the provider's field.
    pub fn of(&self, provider: Implementer) -> &ProviderView;
    /// Real in the skeleton.
    pub fn of_mut(&mut self, provider: Implementer) -> &mut ProviderView;
}

/// The snapshot's reading of one provider.
pub fn reading_of(snapshot: &QuotaSnapshot, provider: Implementer) -> Option<&ProviderQuota> {
    todo!("replaced by stage admission")
}

/// A provider's view from its reading at `now` (epoch seconds), the user's
/// `ceilings.shift_percent`, and the tick's lane verdict, count and state.
pub fn provider_view(
    reading: Option<&ProviderQuota>,
    now: i64,
    shift_percent: f64,
    lane_available: bool,
    count: usize,
    state: &ProviderAdmission,
) -> ProviderView {
    todo!("replaced by stage admission")
}

/// AD4.
pub fn place(entry: &PlaceInput<'_>, view: &PlaceView) -> Placement {
    todo!("replaced by stage admission")
}
```

The skeleton writes no file `units/place_tests.rs` and no directory `units/place/`.

## What stage `dispatch` must do with this surface

These are calls in `dispatch`'s files; stage `admission` builds none of them. They are listed so the two stages agree.

1. **Admission before placement.** On each tick read the three ceiling keys into `Ceilings`; `load` the admission state, or `AdmissionState::with_ceilings(&ceilings)` when there is none or when the file cannot be read (warn once). Then fill `TickFacts` and run `apply_tick` before the view is built and before any placement, so a cut and a lowered ceiling apply on the tick they are read.
2. **The facts.** `ProviderTick.count` is the provider's queue entries in state `admitted` or `started`, plus its entries in this tick's returned ends, plus its live native children. `waiting_for_room` is true for the providers that left an entry waiting for room on the previous tick (none after a restart). `throttles` holds every lagging signal of the tick, Claude rows and native marks alike; `apply_tick` drops every signal at or before `last_throttle_at`, so the tick passes every signal it reads and filters none.
3. **Which ends count.** `ProviderTick.ended_starts` holds the start time of every attempt whose worker returned on this tick: ended with success (to its check or to `passed`), with an own failure, or by throttle. A lost attempt (CU4) and an attempt cancelled by a daemon stop are left out: neither shows that the provider answered.
4. **One count per admission.** Build one `PlaceView` per tick from the state `apply_tick` returned, with `provider_view` for each provider (`reading_of(&quota::read_snapshot(work_dir), p)`, `ceilings.shift_percent` as `f64`, the provider's count of admitted and started entries and live children, `state.of(p)`), and after each `Placement::Admit { lane, .. }` add one to `view.of_mut(lane.provider()).count` before placing the next entry. Without this a bound admits a whole tick's entries past it. Record each `Admit` with `shift: Some(reason)` through `waits::note_shift(work_dir, plan_id, own_provider, reason)`, and each `Wait(Some(reason))` as the reason of that worker's wait (`note_worker_wait`), with `plan_id` the `[plan] plan_id` of the config.
5. **After placement.** `save` the state.
6. **Retry hold.** An entry whose newest attempt ended `Throttled` is no candidate until `BACKOFF_HOLD_SECS * same_rung_requeues` seconds after that attempt's `ended_at` (60 s, then 120 s); it has `ready_since` set and its wait reason is `WaitReason::WorkingLimit`.
