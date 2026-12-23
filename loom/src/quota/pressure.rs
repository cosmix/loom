//! Quota pressure: which provider readings count, and how full they are.
//! Pure functions over a reading and a clock in epoch seconds.

use super::ProviderQuota;

/// The default of `ceilings.shift_percent`: a fresh window at or above this
/// used percent is a leading signal unless it resets soon.
pub const QUOTA_PRESSURE_PERCENT: f64 = 75.0;
/// A window that resets within this many seconds presses nothing.
pub const PRESSURE_MIN_SECS_TO_RESET: i64 = 1800;

/// The reading when it is recent, error-free and carries a window; else None.
pub fn fresh(_provider: Option<&ProviderQuota>, _now: i64) -> Option<&ProviderQuota> {
    todo!("replaced by stage admission")
}

/// The leading signal: true when the fresh reading has a window at or above
/// `threshold_percent` (the user's `ceilings.shift_percent`) that does not
/// reset within `PRESSURE_MIN_SECS_TO_RESET`. False for a stale, failed or
/// missing reading.
pub fn under_pressure(
    _provider: Option<&ProviderQuota>,
    _now: i64,
    _threshold_percent: f64,
) -> bool {
    todo!("replaced by stage admission")
}

/// The highest used percent over the fresh reading's windows; None without one.
pub fn used_percent(_provider: Option<&ProviderQuota>, _now: i64) -> Option<f64> {
    todo!("replaced by stage admission")
}

#[cfg(test)]
mod contract_tests;
