//! agy quota reading: `agy usage --json` run inside loom's boundary, parsed
//! by bucket id into the same [`ProviderQuota`] shape Claude and Codex use.

use super::model::{self, ProviderQuota, QuotaWindow, WindowKind};
use crate::agy::print::{usage_json, AgyRunEnd, PrintStop};
use crate::context::untrusted::inline_safe;
use anyhow::{anyhow, bail, Context, Result};
use serde_json::Value;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

/// Bounds a hung `agy usage` call (it takes about 3 s). The boundary's owner
/// thread enforces it whether or not the poller waits.
const AGY_DEADLINE: Duration = Duration::from_secs(30);

/// Parse `agy usage --json` output. Buckets are matched by `id` only: the
/// `window` field of `3p-5h` also says `"5h"`, so it cannot classify.
pub fn parse_usage(json: &str, now: i64) -> Result<ProviderQuota> {
    let value: Value = serde_json::from_str(json).context("agy usage output is not JSON")?;
    if let Some(status) = value.get("status").filter(|s| !s.is_null()) {
        if status.as_str() != Some("SUCCESS") {
            let shown = status
                .as_str()
                .map_or_else(|| status.to_string(), str::to_string);
            bail!("agy usage failed: {}", inline_safe(&shown));
        }
    }
    let groups = value
        .pointer("/command/data/groups")
        .and_then(Value::as_array)
        .ok_or_else(|| anyhow!("agy usage output has no quota groups"))?;

    let mut five_hour = None;
    let mut seven_day = None;
    for bucket in groups
        .iter()
        .filter_map(|group| group.get("buckets").and_then(Value::as_array))
        .flatten()
    {
        let kind = match bucket.get("id").and_then(Value::as_str) {
            Some("gemini-5h") => WindowKind::FiveHour,
            Some("gemini-weekly") => WindowKind::SevenDay,
            _ => continue,
        };
        let slot = match kind {
            WindowKind::FiveHour => &mut five_hour,
            WindowKind::SevenDay => &mut seven_day,
        };
        if slot.is_none() {
            *slot = extract_window(kind, bucket);
        }
    }
    Ok(ProviderQuota {
        observed_at: now,
        windows: five_hour.into_iter().chain(seven_day).collect(),
        plan: None,
        error: None,
    })
}

fn extract_window(kind: WindowKind, bucket: &Value) -> Option<QuotaWindow> {
    let remaining = bucket.get("remaining_fraction").and_then(Value::as_f64)?;
    let used_percent = model::clamp_percent(Some((1.0 - remaining) * 100.0))?;
    let resets_at = bucket
        .get("reset_time")
        .and_then(Value::as_str)
        .and_then(|text| chrono::DateTime::parse_from_rfc3339(text).ok())
        .map(|time| time.timestamp());
    Some(QuotaWindow {
        kind,
        used_percent,
        resets_at,
    })
}

/// Turn the end of an `agy usage` run into a reading. A stop is no reading
/// and no failure; a timeout is a genuine failure the poller records.
pub fn settle_usage(end: AgyRunEnd<String>, now: i64) -> Result<Option<ProviderQuota>> {
    match end {
        AgyRunEnd::Exited(Ok(text)) => parse_usage(&text, now).map(Some),
        AgyRunEnd::Exited(Err(error)) => Err(error),
        AgyRunEnd::TimedOut { .. } => Err(anyhow!(
            "agy usage did not finish within {} s",
            AGY_DEADLINE.as_secs()
        )),
        AgyRunEnd::Stopped => Ok(None),
    }
}

/// Read agy's quota once. `shutdown` is the poller's flag: setting it stops
/// the run (a fresh [`PrintStop`] per call, since one handle serves one run).
pub fn poll_once(now: i64, shutdown: &Arc<AtomicBool>) -> Result<Option<ProviderQuota>> {
    let stop = PrintStop::from_flag(Arc::clone(shutdown));
    settle_usage(usage_json(AGY_DEADLINE, &stop)?, now)
}

#[cfg(test)]
#[path = "agy_tests.rs"]
mod tests;
