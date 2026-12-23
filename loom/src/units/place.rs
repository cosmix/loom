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
    Admit {
        lane: Lane,
        shift: Option<ShiftReason>,
    },
    /// No provider can take it now; the caller sets `ready_since` and records
    /// the reason: the bound that holds the provider it waits on. None only
    /// for a malformed entry (a review, fix or lead entry on a lane that is
    /// not Claude's). A unit whose own lane is unavailable and that no
    /// licensed provider takes is admitted on Claude with `LaneUnavailable`.
    Wait(Option<WaitReason>),
}

impl<'a> PlaceInput<'a> {
    /// The input for a queue entry of a stage that licenses `licensed`.
    pub fn from_entry(_entry: &QueueEntry, _licensed: &'a Implementers) -> PlaceInput<'a> {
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
    pub fn of(&self, provider: Implementer) -> &ProviderView {
        match provider {
            Implementer::Claude => &self.claude,
            Implementer::Codex => &self.codex,
            Implementer::Agy => &self.agy,
        }
    }
    /// Real in the skeleton.
    pub fn of_mut(&mut self, provider: Implementer) -> &mut ProviderView {
        match provider {
            Implementer::Claude => &mut self.claude,
            Implementer::Codex => &mut self.codex,
            Implementer::Agy => &mut self.agy,
        }
    }
}

/// The snapshot's reading of one provider.
pub fn reading_of(_snapshot: &QuotaSnapshot, _provider: Implementer) -> Option<&ProviderQuota> {
    todo!("replaced by stage admission")
}

/// A provider's view from its reading at `now` (epoch seconds), the user's
/// `ceilings.shift_percent`, and the tick's lane verdict, count and state.
pub fn provider_view(
    _reading: Option<&ProviderQuota>,
    _now: i64,
    _shift_percent: f64,
    _lane_available: bool,
    _count: usize,
    _state: &ProviderAdmission,
) -> ProviderView {
    todo!("replaced by stage admission")
}

/// AD4.
pub fn place(_entry: &PlaceInput<'_>, _view: &PlaceView) -> Placement {
    todo!("replaced by stage admission")
}

#[cfg(test)]
mod contract_tests;
