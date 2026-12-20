//! The account's quota history, merged from every project's copy of it.

use std::collections::BTreeMap;
use std::path::Path;

use super::digest::hour_start;
use super::wire::{QuotaPoint, QuotaSeries};
use super::ProjectDir;
use crate::plan_stats::DISPLAYABLE_SECS;
use crate::quota::{read_history, QuotaWindow, WindowKind, RESET_TOLERANCE_SECS};

const PROVIDERS: [&str; 3] = ["claude", "codex", "agy"];
const WINDOWS: [(WindowKind, &str); 2] = [
    (WindowKind::FiveHour, "five-hour"),
    (WindowKind::SevenDay, "seven-day"),
];

/// One provider's readings, each `(observed_at, window)` held once.
#[derive(Default)]
struct Merged {
    /// Keyed by `(observed_at, index into WINDOWS)`.
    readings: BTreeMap<(i64, usize), QuotaWindow>,
    /// The newest observation's time and plan label.
    newest: Option<(i64, Option<String>)>,
}

pub(super) fn series(projects: &[ProjectDir]) -> Vec<QuotaSeries> {
    PROVIDERS
        .iter()
        .filter_map(|provider| provider_series(projects, provider))
        .collect()
}

fn provider_series(projects: &[ProjectDir], provider: &str) -> Option<QuotaSeries> {
    let mut merged = Merged::default();
    for project in projects {
        if has_history_dir(&project.path) {
            merge(&mut merged, &project.path, provider);
        }
    }
    if merged.readings.is_empty() {
        return None;
    }
    Some(QuotaSeries {
        provider: provider.to_string(),
        plan: merged.newest.and_then(|(_, plan)| plan),
        points: points(merged.readings),
    })
}

/// Whether `quota/history` below `project` is reachable without a link: `read_history`
/// refuses one only from the history directory down.
fn has_history_dir(project: &Path) -> bool {
    let quota = project.join("quota");
    [quota.clone(), quota.join("history")]
        .iter()
        .all(|dir| std::fs::symlink_metadata(dir).is_ok_and(|meta| meta.is_dir()))
}

fn merge(merged: &mut Merged, project: &Path, provider: &str) {
    // One time the browser cannot represent would make it refuse the whole payload.
    let until = Some(*DISPLAYABLE_SECS.end());
    for observation in read_history(project, provider, 0, until).points {
        let at = observation.observed_at;
        if merged
            .newest
            .as_ref()
            .is_none_or(|(newest, _)| at > *newest)
        {
            merged.newest = Some((at, observation.plan));
        }
        for window in observation.windows {
            let Some(index) = WINDOWS.iter().position(|(kind, _)| *kind == window.kind) else {
                continue;
            };
            merged.readings.entry((at, index)).or_insert(window);
        }
    }
}

/// The highest reading of each window in each UTC hour, ascending, with the reset flags.
fn points(readings: BTreeMap<(i64, usize), QuotaWindow>) -> Vec<QuotaPoint> {
    let mut highest: BTreeMap<(i64, usize), (i64, QuotaWindow)> = BTreeMap::new();
    for ((at, index), window) in readings {
        let kept = highest.entry((hour_start(at), index));
        let kept = kept.or_insert_with(|| (at, window.clone()));
        if window.used_percent > kept.1.used_percent {
            *kept = (at, window);
        }
    }
    let mut kept: Vec<((i64, usize), QuotaWindow)> = highest
        .into_iter()
        .map(|((_, index), (at, window))| ((at, index), window))
        .collect();
    kept.sort_by_key(|(key, _)| *key);
    flag_resets(kept)
}

/// `reset` marks the first point whose `resets_at` is more than the tolerance after the
/// one its window last reported.
fn flag_resets(kept: Vec<((i64, usize), QuotaWindow)>) -> Vec<QuotaPoint> {
    let mut previous: [Option<i64>; 2] = [None; 2];
    kept.into_iter()
        .map(|((at, index), window)| {
            let reset = previous[index]
                .zip(window.resets_at)
                .is_some_and(|(before, now)| {
                    now > before && now.abs_diff(before) > RESET_TOLERANCE_SECS
                });
            previous[index] = window.resets_at.or(previous[index]);
            QuotaPoint {
                at,
                window: WINDOWS[index].1.to_string(),
                used_percent: window.used_percent,
                reset,
            }
        })
        .collect()
}

#[cfg(test)]
mod contract_tests;
