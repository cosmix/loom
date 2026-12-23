//! AD4: where one waiting entry starts, or that it waits.

use crate::models::stage::units::Lane;
use crate::models::stage::{Implementer, Implementers};
use crate::quota::{ProviderQuota, QuotaSnapshot};
use crate::units::admission::ProviderAdmission;
use crate::units::lane::entry_lane;
use crate::units::queue::{QueueEntry, UnitKind};
use crate::units::waits::{ShiftReason, WaitReason};
use std::cmp::Ordering;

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
    pub fn from_entry(entry: &QueueEntry, licensed: &'a Implementers) -> PlaceInput<'a> {
        PlaceInput {
            kind: entry.kind,
            lane: entry.lane,
            mechanical: entry.mechanical,
            first_attempt: entry.attempts.is_empty(),
            licensed,
        }
    }
}

impl ProviderView {
    /// What holds this provider at its count: `Ceiling` when a ceiling stands
    /// and `count >= ceiling`; else `WorkingLimit` when a limit stands and
    /// `count >= limit`; else None, which is room.
    pub fn blocked_by(&self) -> Option<WaitReason> {
        if self.ceiling.is_some_and(|c| self.count >= c) {
            Some(WaitReason::Ceiling)
        } else if self.limit.is_some_and(|l| self.count >= l) {
            Some(WaitReason::WorkingLimit)
        } else {
            None
        }
    }
    /// Room: `blocked_by()` is None.
    pub fn has_room(&self) -> bool {
        self.blocked_by().is_none()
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
pub fn reading_of(snapshot: &QuotaSnapshot, provider: Implementer) -> Option<&ProviderQuota> {
    match provider {
        Implementer::Claude => snapshot.claude.as_ref(),
        Implementer::Codex => snapshot.codex.as_ref(),
        Implementer::Agy => snapshot.agy.as_ref(),
    }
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
    ProviderView {
        lane_available,
        count,
        ceiling: state.ceiling,
        limit: state.limit,
        under_pressure: crate::quota::pressure::under_pressure(reading, now, shift_percent),
        used_percent: crate::quota::pressure::used_percent(reading, now),
    }
}

/// AD4.
pub fn place(entry: &PlaceInput<'_>, view: &PlaceView) -> Placement {
    let own = entry.lane.provider();
    let mine = view.of(own);
    if entry.kind != UnitKind::Implement && own != Implementer::Claude {
        return Placement::Wait(None);
    }
    if takes(mine, false) {
        return Placement::Admit {
            lane: entry.lane,
            shift: None,
        };
    }
    if entry.kind == UnitKind::Implement && entry.first_attempt {
        if let Some(provider) = best_other(entry, view) {
            return Placement::Admit {
                lane: entry_lane(entry.lane, provider, entry.mechanical),
                shift: Some(shift_reason(mine)),
            };
        }
    }
    if takes(mine, true) {
        return Placement::Admit {
            lane: entry.lane,
            shift: None,
        };
    }
    if !mine.lane_available {
        return fallback_to_claude(entry, view);
    }
    Placement::Wait(mine.blocked_by())
}

fn takes(view: &ProviderView, pressed_ok: bool) -> bool {
    view.lane_available && view.has_room() && (pressed_ok || !view.under_pressure)
}

fn better(a: (Implementer, &ProviderView), b: (Implementer, &ProviderView)) -> Ordering {
    let used = match (a.1.used_percent, b.1.used_percent) {
        (Some(a), Some(b)) => a.total_cmp(&b),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    };
    fn rank(p: Implementer) -> u8 {
        match p {
            Implementer::Claude => 0,
            Implementer::Codex => 1,
            Implementer::Agy => 2,
        }
    }
    used.then_with(|| a.1.count.cmp(&b.1.count))
        .then_with(|| rank(a.0).cmp(&rank(b.0)))
}

fn best_other(entry: &PlaceInput<'_>, view: &PlaceView) -> Option<Implementer> {
    [Implementer::Claude, Implementer::Codex, Implementer::Agy]
        .into_iter()
        .filter(|&p| p != entry.lane.provider())
        .filter(|&p| match p {
            Implementer::Claude => entry.licensed.includes_claude(),
            Implementer::Codex => entry.licensed.includes_codex(),
            Implementer::Agy => entry.licensed.includes_agy(),
        })
        .filter(|&p| takes(view.of(p), false))
        .min_by(|&a, &b| better((a, view.of(a)), (b, view.of(b))))
}

fn shift_reason(mine: &ProviderView) -> ShiftReason {
    if !mine.lane_available {
        ShiftReason::LaneUnavailable
    } else if !mine.has_room() {
        ShiftReason::NoRoom
    } else {
        ShiftReason::LeadingSignal
    }
}

fn fallback_to_claude(entry: &PlaceInput<'_>, view: &PlaceView) -> Placement {
    let claude = view.of(Implementer::Claude);
    if claude.has_room() {
        Placement::Admit {
            lane: entry_lane(entry.lane, Implementer::Claude, entry.mechanical),
            shift: Some(ShiftReason::LaneUnavailable),
        }
    } else {
        Placement::Wait(claude.blocked_by())
    }
}

#[cfg(test)]
mod contract_tests;

#[cfg(test)]
#[path = "place_tests.rs"]
mod tests;
