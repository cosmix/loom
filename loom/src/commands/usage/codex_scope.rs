//! Project and stage ownership of usage rows in the shared Codex rollout store.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use chrono::Duration;

use super::native_threads::{NativeThreads, StageThread};
use super::provider_types::{NormalizedEvent, Provider, SourceKind};
use super::time_range::TimeRange;

/// Allow one native worker deadline plus a minute before counting missing usage.
const MAX_WORKER_SECS: i64 = crate::native_worker::ids::NATIVE_DEADLINE_SECS as i64 + 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CodexScope {
    /// `--all` without stage or plan selection: every Codex row is reported.
    Unscoped,
    /// The native thread index is unavailable or incomplete.
    Unavailable,
    Threads {
        /// All threads selected by stage, regardless of timestamp.
        threads: BTreeSet<String>,
        /// Selected threads expected to have usage inside the report window.
        in_window: BTreeSet<String>,
        ambiguous: usize,
    },
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ScopeOutcome {
    pub(crate) foreign_rows: usize,
    pub(crate) missing_threads: usize,
    pub(crate) unavailable: bool,
    pub(crate) ambiguous_threads: usize,
}

impl CodexScope {
    pub(super) fn for_selection(
        all: bool,
        index: &NativeThreads,
        range: &TimeRange,
        stages: Option<&HashSet<String>>,
    ) -> Self {
        if all {
            return if stages.is_some() {
                Self::Unavailable
            } else {
                Self::Unscoped
            };
        }
        if !index.scope_available() {
            return Self::Unavailable;
        }
        Self::from_selected_threads(&index.threads, range, stages)
    }

    #[cfg(test)]
    fn from_threads(threads: &[StageThread], range: &TimeRange) -> Self {
        Self::from_selected_threads(threads, range, None)
    }

    fn from_selected_threads(
        threads: &[StageThread],
        range: &TimeRange,
        stages: Option<&HashSet<String>>,
    ) -> Self {
        let checked_from = range.since + Duration::seconds(MAX_WORKER_SECS);
        let mut all = BTreeSet::new();
        let mut in_window = BTreeSet::new();
        let owners = thread_owners(threads);
        let mut ambiguous = BTreeSet::new();
        for thread in threads {
            if stages.is_some_and(|selected| !selected.contains(&thread.stage_id)) {
                continue;
            }
            let thread_id = &thread.thread_id;
            if stages.is_some()
                && owners
                    .get(thread_id.as_str())
                    .is_some_and(|owner| owner.len() > 1)
            {
                ambiguous.insert(thread_id);
                continue;
            }
            all.insert(thread_id.clone());
            if thread.observed_at >= checked_from
                && range.until.is_none_or(|until| thread.observed_at <= until)
            {
                in_window.insert(thread_id.clone());
            }
        }
        Self::Threads {
            threads: all,
            in_window,
            ambiguous: ambiguous.len(),
        }
    }
}

fn thread_owners(threads: &[StageThread]) -> BTreeMap<&str, BTreeSet<&str>> {
    let mut owners = BTreeMap::new();
    for thread in threads {
        owners
            .entry(thread.thread_id.as_str())
            .or_insert_with(BTreeSet::new)
            .insert(thread.stage_id.as_str());
    }
    owners
}

fn is_rollout_row(row: &NormalizedEvent) -> bool {
    row.provider == Provider::Codex
        && matches!(
            row.source_kind,
            SourceKind::CodexDirect | SourceKind::CodexFallback
        )
}

/// Removes the Codex rollout rows the scope does not claim. Execution-receipt
/// rows and Claude rows are never touched.
pub(crate) fn apply(scope: &CodexScope, rows: &mut Vec<NormalizedEvent>) -> ScopeOutcome {
    let mut outcome = ScopeOutcome::default();
    match scope {
        CodexScope::Unscoped => {}
        CodexScope::Unavailable => {
            outcome.unavailable = true;
            outcome.foreign_rows = remove_where(rows, |_| true);
        }
        CodexScope::Threads {
            threads,
            in_window,
            ambiguous,
        } => {
            outcome.foreign_rows = remove_where(rows, |row| {
                row.codex_thread_conflict
                    || row
                        .codex_thread_id
                        .as_deref()
                        .is_none_or(|thread| !threads.contains(thread))
            });
            outcome.ambiguous_threads = *ambiguous;
            let seen: HashSet<&str> = rows
                .iter()
                .filter(|row| is_rollout_row(row))
                .filter_map(|row| row.codex_thread_id.as_deref())
                .collect();
            outcome.missing_threads = in_window
                .iter()
                .filter(|thread| !seen.contains(thread.as_str()))
                .count();
        }
    }
    outcome
}

/// Drops the rollout rows `foreign` selects; returns how many went.
fn remove_where(
    rows: &mut Vec<NormalizedEvent>,
    foreign: impl Fn(&NormalizedEvent) -> bool,
) -> usize {
    let before = rows.len();
    rows.retain(|row| !is_rollout_row(row) || !foreign(row));
    before - rows.len()
}

#[cfg(test)]
#[path = "codex_scope_tests.rs"]
mod tests;
