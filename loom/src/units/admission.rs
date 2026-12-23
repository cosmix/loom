use crate::host_verify::store_fs;
use crate::models::stage::Implementer;
use crate::units::{queue::with_lock, throttle::ThrottleSignal};
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::Path;
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderAdmission {
    /// The user's ceiling; absent when the key is unset or 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ceiling: Option<usize>,
    /// The working limit; absent until a lagging signal sets one and after it is dropped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    /// The count the standing limit was cut from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut_from: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_throttle_at: Option<DateTime<Utc>>,
    /// The end of the last quiet hold period for which the limit was doubled;
    /// absent after a cut and when no limit stands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grown_at: Option<DateTime<Utc>>,
}
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdmissionState {
    pub claude: ProviderAdmission,
    pub codex: ProviderAdmission,
    pub agy: ProviderAdmission,
}
impl ProviderAdmission {
    /// The lower of the ceiling and the limit; None when neither stands.
    pub fn bound(&self) -> Option<usize> {
        match (self.ceiling, self.limit) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
}
impl AdmissionState {
    pub fn of(&self, p: Implementer) -> &ProviderAdmission {
        match p {
            Implementer::Claude => &self.claude,
            Implementer::Codex => &self.codex,
            Implementer::Agy => &self.agy,
        }
    }
    pub fn of_mut(&mut self, p: Implementer) -> &mut ProviderAdmission {
        match p {
            Implementer::Claude => &mut self.claude,
            Implementer::Codex => &mut self.codex,
            Implementer::Agy => &mut self.agy,
        }
    }
}
pub fn load(work_dir: &Path) -> Result<Option<AdmissionState>> {
    store_fs::read_json(work_dir, Path::new("units/admission.json"), 65536)
}
pub fn save(work_dir: &Path, state: &AdmissionState) -> Result<()> {
    with_lock(work_dir, Path::new("units/admission.lock"), |root| {
        store_fs::create_dirs(root, Path::new("units"))?;
        store_fs::replace_file(
            root,
            Path::new("units/admission.json"),
            &serde_json::to_vec(state)?,
        )
    })
}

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
    pub fn of(&self, provider: Implementer) -> Option<usize> {
        match provider {
            Implementer::Claude => self.claude,
            Implementer::Codex => self.codex,
            Implementer::Agy => self.agy,
        }
    }
}

impl TickFacts {
    /// Real in the skeleton: the provider's field.
    pub fn of(&self, provider: Implementer) -> &ProviderTick {
        match provider {
            Implementer::Claude => &self.claude,
            Implementer::Codex => &self.codex,
            Implementer::Agy => &self.agy,
        }
    }
    /// Real in the skeleton.
    pub fn of_mut(&mut self, provider: Implementer) -> &mut ProviderTick {
        match provider {
            Implementer::Claude => &mut self.claude,
            Implementer::Codex => &mut self.codex,
            Implementer::Agy => &mut self.agy,
        }
    }
}

impl AdmissionState {
    /// The state with no admission file: the given ceilings, no working
    /// limit, no signal.
    pub fn with_ceilings(_ceilings: &Ceilings) -> AdmissionState {
        todo!("replaced by stage admission")
    }
}

/// AD1: the ceiling read on this tick. Some(0) and None are no ceiling; a
/// standing limit above the ceiling is lowered to it. Nothing else changes.
pub fn apply_ceiling(_state: &ProviderAdmission, _ceiling: Option<usize>) -> ProviderAdmission {
    todo!("replaced by stage admission")
}

/// `apply_ceiling` for all three providers.
pub fn apply_ceilings(_state: &AdmissionState, _ceilings: &Ceilings) -> AdmissionState {
    todo!("replaced by stage admission")
}

/// AD1: one lagging signal of this provider at time `at`, with the
/// provider's count. Dropped when `at` is at or before `last_throttle_at`;
/// inside the hold after a cut it only moves `last_throttle_at`; otherwise
/// it cuts: a standing limit halves, else the limit becomes half of `count`
/// and `cut_from` records the count.
pub fn on_throttle(
    _state: &ProviderAdmission,
    _count: usize,
    _at: DateTime<Utc>,
) -> ProviderAdmission {
    todo!("replaced by stage admission")
}

/// AD1: one attempt of this provider returned. With a standing limit, a
/// clean attempt (started, and no lagging signal of this provider at or
/// after its start) and an entry waiting for room, the limit rises by one;
/// at `cut_from`, or the ceiling when one stands, it is dropped. Otherwise
/// unchanged. A leading signal never
/// holds a limit down: growth reads no quota window.
pub fn on_clean_end(
    _state: &ProviderAdmission,
    _started_at: Option<DateTime<Utc>>,
    _waiting_for_room: bool,
) -> ProviderAdmission {
    todo!("replaced by stage admission")
}

/// AD1, recovery by time: with a standing limit, each full hold period
/// between the later of `last_throttle_at` and `grown_at` and `now` doubles
/// the limit; at `cut_from`, or the ceiling when one stands, it is dropped.
/// Otherwise unchanged.
pub fn on_quiet_time(_state: &ProviderAdmission, _now: DateTime<Utc>) -> ProviderAdmission {
    todo!("replaced by stage admission")
}

/// AD1 for one tick: for each provider, its ceiling, then its signals in
/// time order, then each returned attempt, then the recovery by time.
pub fn apply_tick(_state: &AdmissionState, _facts: &TickFacts) -> AdmissionState {
    todo!("replaced by stage admission")
}

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
#[path = "admission_state_tests.rs"]
mod tests;
