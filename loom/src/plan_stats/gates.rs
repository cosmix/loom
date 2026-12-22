//! A stage's gate statistics, derived from its run history.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::record::{GateCriterion, GateStats};
use crate::host_verify::history::{acceptance_index, is_gate_run, GateCriterionRun, GateRun};
use crate::host_verify::results::RunClass;
use crate::host_verify::{JobState, RunOrigin};

/// Most criteria `slowest` names.
pub(super) const MAX_SLOWEST: usize = 3;

/// Milliseconds and timed runs of one criterion label.
#[derive(Default)]
struct Timing {
    millis: u64,
    runs: u32,
}

/// Zeroed counters for a stage whose run history is about to be summed.
fn empty_stats() -> GateStats {
    GateStats {
        runs: 0,
        failed: 0,
        wall_secs: 0,
        runs_first: 0,
        runs_continued: 0,
        runs_confirming: 0,
        runs_forced: 0,
        runs_answered: 0,
        wait_secs: 0,
        criteria_run: 0,
        criteria_cached: 0,
        criteria_held: 0,
        criteria_answered: 0,
        held_pass_secs: 0,
        reruns_by_name: 0,
        tests_by_name: 0,
        reruns_whole: 0,
        reruns_unproven: Some(0),
        slowest: Vec::new(),
        retired_kept: None,
    }
}

/// A stage's gate statistics from its run history; `None` when it holds no counted run.
pub(crate) fn gate_stats(runs: &[GateRun]) -> Option<GateStats> {
    let mut stats = empty_stats();
    let mut timings: BTreeMap<&str, Timing> = BTreeMap::new();
    let mut held_pass_ms: u64 = 0;
    for run in runs.iter().filter(|run| is_gate_run(run.kind, run.state)) {
        count_run(&mut stats, run);
        let acceptance = run
            .criteria
            .iter()
            .filter(|criterion| acceptance_index(&criterion.label).is_some());
        if run.class == RunClass::Answered {
            for _ in acceptance {
                stats.criteria_answered = stats.criteria_answered.saturating_add(1);
            }
            continue;
        }
        for criterion in acceptance {
            count_criterion(
                &mut stats,
                &mut timings,
                &mut held_pass_ms,
                run.class,
                criterion,
            );
        }
    }
    stats.held_pass_secs = i64::try_from(held_pass_ms / 1000).unwrap_or(i64::MAX);
    stats.slowest = slowest(timings);
    (stats.runs > 0).then_some(stats)
}

/// Add one counted run's wall time, wait time, failure and class.
fn count_run(stats: &mut GateStats, run: &GateRun) {
    stats.runs = stats.runs.saturating_add(1);
    if run.state != JobState::Passed {
        stats.failed = stats.failed.saturating_add(1);
    }
    stats.wall_secs = stats.wall_secs.saturating_add(wall_secs(run));
    stats.wait_secs = stats.wait_secs.saturating_add(run.waited_secs.max(0));
    let class_count = match run.class {
        RunClass::First => &mut stats.runs_first,
        RunClass::Continued => &mut stats.runs_continued,
        RunClass::Confirming => &mut stats.runs_confirming,
        RunClass::Forced => &mut stats.runs_forced,
        RunClass::Answered => &mut stats.runs_answered,
    };
    *class_count = class_count.saturating_add(1);
}

/// Whole seconds the run took; zero for a job that never started.
fn wall_secs(run: &GateRun) -> i64 {
    match (run.started_at, run.finished_at) {
        (Some(started), Some(finished)) => (finished - started).num_seconds().max(0),
        _ => 0,
    }
}

/// Count one outcome of a non-answered run by its origin; only a command that ran
/// adds to its timing, held-pass time and rerun counts.
fn count_criterion<'a>(
    stats: &mut GateStats,
    timings: &mut BTreeMap<&'a str, Timing>,
    held_pass_ms: &mut u64,
    class: RunClass,
    criterion: &'a GateCriterionRun,
) {
    match criterion.origin {
        Some(RunOrigin::Cached) => {
            stats.criteria_cached = stats.criteria_cached.saturating_add(1);
        }
        Some(RunOrigin::Kept) => {
            stats.criteria_held = stats.criteria_held.saturating_add(1);
        }
        Some(RunOrigin::Ran) | None => {
            stats.criteria_run = stats.criteria_run.saturating_add(1);
            if let Some(millis) = criterion.duration_ms {
                let timing = timings.entry(&criterion.label).or_default();
                timing.millis = timing.millis.saturating_add(millis);
                timing.runs = timing.runs.saturating_add(1);
                if criterion.held_pass {
                    *held_pass_ms = held_pass_ms.saturating_add(millis);
                }
            }
            match criterion.by_name {
                Some(count) => {
                    stats.reruns_by_name = stats.reruns_by_name.saturating_add(1);
                    stats.tests_by_name = stats.tests_by_name.saturating_add(count);
                    if criterion.unproven {
                        stats.reruns_unproven = stats.reruns_unproven.map(|n| n.saturating_add(1));
                    }
                }
                None if class == RunClass::Continued => {
                    stats.reruns_whole = stats.reruns_whole.saturating_add(1);
                }
                None => {}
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
