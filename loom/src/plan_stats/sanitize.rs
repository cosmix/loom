//! Neutralizing a record read from disk before the status feed carries it.
//!
//! The current copy and the archive are plain files a stage agent could plant or edit, and
//! the record is drawn by the terminal overview and the web dialog. Every string is flattened
//! to one printable line (no control or bidi characters), and every count is clamped to what a
//! JavaScript number holds exactly, so a planted `1e300` cannot reach a width calculation.

use std::ops::RangeInclusive;

use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde::Serialize;

use super::build::serde_name;
use super::gates::MAX_SLOWEST;
use super::record::{
    GateStats, ModelStats, PlanStatsRecord, ProviderWaitStats, StageStats, WaitStats, WaitSum,
    WorkingStats,
};
use crate::context::untrusted::inline_safe;
use crate::host_verify::history::acceptance_index;
use crate::models::stage::{StageStatus, StageType};
use crate::tokens::plan_totals::{AGY_LANE, CLAUDE_LANE, CODEX_LANE};
use crate::tokens::working::MAX_HISTORY_LEN;
use crate::tokens::TokenUsage;
use crate::tokens::BUCKET_SECS;

/// The largest integer a JavaScript number holds exactly (2^53 - 1), the limit the status
/// feed already applies to its other counts (`status/data/sanitize_token_flow.rs`).
pub const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

/// The epoch seconds of the years 1000 to 9999: the times a browser reads back from the
/// RFC 3339 strings and counts the feeds carry. The years 0 to 99 are left out because
/// `Date` and the `Date.UTC` family map them to 1900 to 1999, and the dashboard's date
/// parameters start at the year 1000.
pub const DISPLAYABLE_SECS: RangeInclusive<i64> = -30_610_224_000..=253_402_300_799;

/// Maximum number of language entries kept in a sanitized record.
const MAX_LANGUAGES: usize = 32;

/// Whether a reader may show `record`: known names and times a browser can represent.
pub(super) fn is_displayable(record: &PlanStatsRecord) -> bool {
    has_known_names(record) && has_displayable_times(record)
}

/// Whether every time of `record`, the end of its working series included, is in
/// [`DISPLAYABLE_SECS`].
fn has_displayable_times(record: &PlanStatsRecord) -> bool {
    let stages = record.stages.iter().flat_map(|stage| {
        let spans = stage.phases.iter();
        [stage.started_at, stage.completed_at]
            .into_iter()
            .chain(spans.flat_map(|span| [Some(span.started_at), span.ended_at]))
            .flatten()
    });
    let shown = |time: DateTime<Utc>| DISPLAYABLE_SECS.contains(&time.timestamp());
    [record.started_at, record.ended_at]
        .into_iter()
        .chain(stages)
        .all(shown)
        && record.working.as_ref().is_none_or(has_displayable_series)
}

fn has_displayable_series(working: &WorkingStats) -> bool {
    let columns = [
        &working.main,
        &working.subagent,
        &working.codex,
        &working.agy,
    ];
    let buckets = columns.iter().map(|column| column.len()).max().unwrap_or(0);
    let length = working
        .bucket_secs
        .max(0)
        .saturating_mul(i64::try_from(buckets).unwrap_or(i64::MAX));
    DISPLAYABLE_SECS.contains(&working.start)
        && DISPLAYABLE_SECS.contains(&working.start.saturating_add(length))
}

/// Whether every enumerated string of `record` is one the build writes: a stage type and
/// status that round-trip through their serde names, and a lane that is `claude`, `codex` or
/// `agy`. The web schema is strict about exactly these, so a record failing here (a planted
/// file) is refused rather than shown.
fn has_known_names(record: &PlanStatsRecord) -> bool {
    record.stages.iter().all(|stage| {
        is_serde_name::<StageType>(&stage.stage_type) && is_serde_name::<StageStatus>(&stage.status)
    }) && record.models.iter().all(|model| {
        model.lane == CLAUDE_LANE || model.lane == CODEX_LANE || model.lane == AGY_LANE
    })
}

/// `name` is the canonical serialized name of a `T` (an alias or a stray string is not).
fn is_serde_name<T: Serialize + DeserializeOwned>(name: &str) -> bool {
    serde_json::from_value::<T>(serde_json::Value::String(name.to_owned()))
        .is_ok_and(|value| serde_name(&value) == name)
}

/// Flatten every string of `record` and clamp every count into `0..=2^53-1`, in place.
pub(super) fn sanitize(record: &mut PlanStatsRecord) {
    flatten(&mut record.plan_id);
    flatten(&mut record.plan_name);
    record.project.iter_mut().for_each(flatten);
    record.wall_secs = clamp_secs(record.wall_secs);
    record.execution_secs = clamp_secs(record.execution_secs);
    clamp_usage(&mut record.totals);
    record.stages.iter_mut().for_each(sanitize_stage);
    record.models.iter_mut().for_each(sanitize_model);
    if let Some(languages) = record.languages.as_mut() {
        languages.truncate(MAX_LANGUAGES);
        languages.iter_mut().for_each(flatten);
    }
    record.working.iter_mut().for_each(sanitize_working);
    record.waits.iter_mut().for_each(sanitize_waits);
    if let Some(count) = record.native_children_unreported.as_mut() {
        *count = (*count).min(MAX_SAFE_INTEGER);
    }
}

fn sanitize_waits(waits: &mut WaitStats) {
    sanitize_wait_sum(&mut waits.stages);
    sanitize_provider_waits(&mut waits.claude);
    sanitize_provider_waits(&mut waits.codex);
    sanitize_provider_waits(&mut waits.agy);
}

fn sanitize_provider_waits(provider: &mut ProviderWaitStats) {
    sanitize_wait_sum(&mut provider.behind_limit);
    sanitize_wait_sum(&mut provider.behind_ceiling);
    provider.shifted_leading = provider.shifted_leading.min(MAX_SAFE_INTEGER);
    provider.shifted_no_room = provider.shifted_no_room.min(MAX_SAFE_INTEGER);
    provider.shifted_unavailable = provider.shifted_unavailable.min(MAX_SAFE_INTEGER);
}

fn sanitize_wait_sum(sum: &mut WaitSum) {
    sum.secs = sum.secs.min(MAX_SAFE_INTEGER);
    sum.count = sum.count.min(MAX_SAFE_INTEGER);
}

/// Bound the series to what a build writes (`MAX_HISTORY_LEN` buckets of at least one
/// bucket's length) and pad the three arrays with zeros to the longest, so the web client
/// reads equal lengths and a planted record cannot swell the status frame.
fn sanitize_working(working: &mut WorkingStats) {
    working.start = clamp_secs(working.start);
    working.bucket_secs = clamp_secs(working.bucket_secs).max(BUCKET_SECS);
    let columns = [
        &mut working.main,
        &mut working.subagent,
        &mut working.codex,
        &mut working.agy,
    ];
    let len = columns.iter().map(|column| column.len()).max().unwrap_or(0);
    for column in columns {
        column.truncate(MAX_HISTORY_LEN);
        column.resize(len.min(MAX_HISTORY_LEN), 0);
    }
}

fn sanitize_stage(stage: &mut StageStats) {
    flatten(&mut stage.id);
    flatten(&mut stage.name);
    flatten(&mut stage.stage_type);
    flatten(&mut stage.status);
    stage.model.iter_mut().for_each(flatten);
    stage.effort.iter_mut().for_each(flatten);
    stage.execution_secs = clamp_secs(stage.execution_secs);
    clamp_usage(&mut stage.tokens);
    stage.gates.iter_mut().for_each(sanitize_gates);
}

/// A build writes only `acceptance-<n>` labels, so any other label is planted and dropped
/// (which also leaves no control or bidi character to flatten), before the list is cut to
/// what a build writes.
fn sanitize_gates(gates: &mut GateStats) {
    gates.wall_secs = clamp_secs(gates.wall_secs);
    gates.wait_secs = clamp_secs(gates.wait_secs);
    gates.held_pass_secs = clamp_secs(gates.held_pass_secs);
    gates
        .slowest
        .retain(|criterion| acceptance_index(&criterion.label).is_some());
    gates.slowest.truncate(MAX_SLOWEST);
    for criterion in &mut gates.slowest {
        criterion.secs = clamp_secs(criterion.secs);
    }
}

fn sanitize_model(model: &mut ModelStats) {
    flatten(&mut model.model);
    model.effort.iter_mut().for_each(flatten);
    flatten(&mut model.lane);
    clamp_usage(&mut model.tokens);
}

fn flatten(value: &mut String) {
    *value = inline_safe(value);
}

fn clamp_secs(secs: i64) -> i64 {
    secs.clamp(0, MAX_SAFE_INTEGER as i64)
}

fn clamp_usage(usage: &mut TokenUsage) {
    for field in [
        &mut usage.input,
        &mut usage.cache_write,
        &mut usage.cache_read,
        &mut usage.output,
    ] {
        *field = (*field).min(MAX_SAFE_INTEGER);
    }
}
