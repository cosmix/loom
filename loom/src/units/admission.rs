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
    pub fn with_ceilings(ceilings: &Ceilings) -> AdmissionState {
        apply_ceilings(&AdmissionState::default(), ceilings)
    }
}

/// AD1: the ceiling read on this tick. Some(0) and None are no ceiling; a
/// standing limit above the ceiling is lowered to it. Nothing else changes.
pub fn apply_ceiling(state: &ProviderAdmission, ceiling: Option<usize>) -> ProviderAdmission {
    let mut result = state.clone();
    result.ceiling = norm(ceiling);
    if let (Some(limit), Some(ceiling)) = (result.limit, result.ceiling) {
        result.limit = Some(limit.min(ceiling));
    }
    result
}

fn norm(ceiling: Option<usize>) -> Option<usize> {
    ceiling.filter(|c| *c > 0)
}

/// Apply the ceilings for all providers.
pub fn apply_ceilings(state: &AdmissionState, ceilings: &Ceilings) -> AdmissionState {
    let mut result = state.clone();
    for provider in [Implementer::Claude, Implementer::Codex, Implementer::Agy] {
        *result.of_mut(provider) = apply_ceiling(state.of(provider), ceilings.of(provider));
    }
    result
}

/// AD1: one lagging signal of this provider at time `at`, with the
/// provider's count. Dropped when `at` is at or before `last_throttle_at`;
/// inside the hold after a cut it only moves `last_throttle_at`; otherwise
/// it cuts: a standing limit halves, else the limit becomes half of `count`
/// and `cut_from` records the count.
pub fn on_throttle(
    state: &ProviderAdmission,
    count: usize,
    at: DateTime<Utc>,
) -> ProviderAdmission {
    let mut result = state.clone();
    if let Some(last) = state.last_throttle_at {
        if at <= last {
            return result;
        }
        if state.limit.is_some() && (at - last).num_seconds() < BACKOFF_HOLD_SECS {
            result.last_throttle_at = Some(at);
            return result;
        }
    }
    let limit = if let Some(limit) = state.limit {
        (limit / 2).max(1)
    } else {
        result.cut_from = Some(count.max(1));
        (count / 2).max(1)
    };
    result.limit = Some(state.ceiling.map_or(limit, |ceiling| limit.min(ceiling)));
    result.last_throttle_at = Some(at);
    result.grown_at = None;
    result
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
    let mut result = state.clone();
    let Some(limit) = state.limit else {
        return result;
    };
    let Some(started) = started_at else {
        return result;
    };
    if !waiting_for_room || state.last_throttle_at.is_some_and(|last| last >= started) {
        return result;
    }
    let next = limit.saturating_add(1);
    if state.cut_from.is_some_and(|cut| next >= cut)
        || state.ceiling.is_some_and(|ceiling| next >= ceiling)
    {
        result.limit = None;
        result.cut_from = None;
        result.grown_at = None;
    } else {
        result.limit = Some(next);
    }
    result
}

/// AD1, recovery by time: with a standing limit, each full hold period
/// between the later of `last_throttle_at` and `grown_at` and `now` doubles
/// the limit; at `cut_from`, or the ceiling when one stands, it is dropped.
/// Otherwise unchanged.
pub fn on_quiet_time(state: &ProviderAdmission, now: DateTime<Utc>) -> ProviderAdmission {
    let mut result = state.clone();
    let Some(mut limit) = state.limit else {
        return result;
    };
    let Some(last) = state.last_throttle_at else {
        return result;
    };
    let from = state.grown_at.map_or(last, |grown| grown.max(last));
    let periods = ((now - from).num_seconds() / BACKOFF_HOLD_SECS).clamp(0, 64);
    for _ in 0..periods {
        limit = limit.saturating_mul(2);
        if state.cut_from.is_some_and(|cut| limit >= cut)
            || state.ceiling.is_some_and(|ceiling| limit >= ceiling)
        {
            result.limit = None;
            result.cut_from = None;
            result.grown_at = None;
            return result;
        }
    }
    if periods > 0 {
        result.limit = Some(limit);
        result.grown_at = Some(from + chrono::Duration::seconds(periods * BACKOFF_HOLD_SECS));
    }
    result
}

/// AD1 for one tick: for each provider, its ceiling, then its signals in
/// time order, then each returned attempt, then the recovery by time.
pub fn apply_tick(state: &AdmissionState, facts: &TickFacts) -> AdmissionState {
    let mut result = state.clone();
    for provider in [Implementer::Claude, Implementer::Codex, Implementer::Agy] {
        *result.of_mut(provider) = tick_provider(state.of(provider), provider, facts);
    }
    result
}

fn tick_provider(
    state: &ProviderAdmission,
    provider: Implementer,
    facts: &TickFacts,
) -> ProviderAdmission {
    let mut result = apply_ceiling(state, facts.ceilings.of(provider));
    let mut signals: Vec<_> = facts
        .throttles
        .iter()
        .filter(|s| s.provider == provider)
        .collect();
    signals.sort_by_key(|s| s.at);
    let tick = facts.of(provider);
    for signal in signals {
        result = on_throttle(&result, tick.count, signal.at);
    }
    for started in &tick.ended_starts {
        result = on_clean_end(&result, *started, tick.waiting_for_room);
    }
    on_quiet_time(&result, facts.now)
}

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
#[path = "admission_state_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "admission_limit_tests.rs"]
mod limit_tests;
