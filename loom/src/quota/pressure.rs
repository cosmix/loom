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
    provider.filter(|p| {
        p.error.is_none()
            && !p.windows.is_empty()
            && super::age_secs(p.observed_at, now) < super::STALE_AFTER_SECS
    })
}

/// The leading signal: true when the fresh reading has a window at or above
/// `threshold_percent` (the user's `ceilings.shift_percent`) that does not
/// reset within `PRESSURE_MIN_SECS_TO_RESET`. False for a stale, failed or
/// missing reading.
pub fn under_pressure(provider: Option<&ProviderQuota>, now: i64, threshold_percent: f64) -> bool {
    fresh(provider, now).is_some_and(|p| {
        p.windows.iter().any(|w| {
            w.used_percent >= threshold_percent
                && w.resets_at
                    .is_none_or(|reset| reset.saturating_sub(now) > PRESSURE_MIN_SECS_TO_RESET)
        })
    })
}

/// The highest used percent over the fresh reading's windows; None without one.
pub fn used_percent(provider: Option<&ProviderQuota>, now: i64) -> Option<f64> {
    fresh(provider, now)?
        .windows
        .iter()
        .map(|w| w.used_percent)
        .max_by(f64::total_cmp)
}

#[cfg(test)]
mod contract_tests;

#[cfg(test)]
#[path = "pressure_tests.rs"]
mod tests;
