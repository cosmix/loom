//! A stage's gate statistics, derived from its run history.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::record::{GateCriterion, GateStats};
use crate::host_verify::history::{acceptance_index, is_gate_run, GateCriterionRun, GateRun};
use crate::host_verify::{JobState, RunOrigin};

/// Most criteria `slowest` names.
pub(super) const MAX_SLOWEST: usize = 3;

/// Milliseconds and timed runs of one criterion label.
#[derive(Default)]
struct Timing {
    millis: u64,
    runs: u32,
}

/// A stage's gate statistics from its run history; `None` when it holds no counted run.
pub(crate) fn gate_stats(runs: &[GateRun]) -> Option<GateStats> {
    let mut stats = GateStats {
        runs: 0,
        failed: 0,
        wall_secs: 0,
        criteria_run: 0,
        criteria_cached: 0,
        criteria_kept: 0,
        slowest: Vec::new(),
    };
    let mut timings: BTreeMap<&str, Timing> = BTreeMap::new();
    for run in runs.iter().filter(|run| is_gate_run(run.kind, run.state)) {
        stats.runs = stats.runs.saturating_add(1);
        if run.state != JobState::Passed {
            stats.failed = stats.failed.saturating_add(1);
        }
        stats.wall_secs = stats.wall_secs.saturating_add(wall_secs(run));
        let acceptance = run
            .criteria
            .iter()
            .filter(|criterion| acceptance_index(&criterion.label).is_some());
        for criterion in acceptance {
            count(&mut stats, &mut timings, criterion);
        }
    }
    stats.slowest = slowest(timings);
    (stats.runs > 0).then_some(stats)
}

/// Whole seconds the run took; zero for a job that never started.
fn wall_secs(run: &GateRun) -> i64 {
    match (run.started_at, run.finished_at) {
        (Some(started), Some(finished)) => (finished - started).num_seconds().max(0),
        _ => 0,
    }
}

/// Count one outcome by its origin; only a command that ran adds to its timing.
fn count<'a>(
    stats: &mut GateStats,
    timings: &mut BTreeMap<&'a str, Timing>,
    criterion: &'a GateCriterionRun,
) {
    match criterion.origin {
        Some(RunOrigin::Cached) => {
            stats.criteria_cached = stats.criteria_cached.saturating_add(1);
        }
        Some(RunOrigin::Kept) => stats.criteria_kept = stats.criteria_kept.saturating_add(1),
        Some(RunOrigin::Ran) | None => {
            stats.criteria_run = stats.criteria_run.saturating_add(1);
            if let Some(millis) = criterion.duration_ms {
                let timing = timings.entry(&criterion.label).or_default();
                timing.millis = timing.millis.saturating_add(millis);
                timing.runs = timing.runs.saturating_add(1);
            }
        }
    }
}

/// The labels with the most total time, ties by label; under a second is left out.
fn slowest(timings: BTreeMap<&str, Timing>) -> Vec<GateCriterion> {
    let mut timed: Vec<(&str, Timing)> = timings
        .into_iter()
        .filter(|(_, timing)| timing.millis >= 1000)
        .collect();
    // Stable over the map's label order, so equal totals stay sorted by label.
    timed.sort_by_key(|(_, timing)| Reverse(timing.millis));
    timed
        .into_iter()
        .take(MAX_SLOWEST)
        .map(|(label, timing)| GateCriterion {
            label: label.to_string(),
            secs: i64::try_from(timing.millis / 1000).unwrap_or(i64::MAX),
            runs: timing.runs,
        })
        .collect()
}
