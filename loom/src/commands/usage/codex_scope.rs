//! Project and stage ownership of usage rows in the shared Codex rollout store.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use chrono::{DateTime, Duration, Utc};

use super::native_threads::{NativeThreads, StageThread};
use super::provider_types::{NormalizedEvent, Provider, ProviderDiagnostics, SourceKind};
use super::time_range::TimeRange;
use crate::tokens::children::replayed;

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
        /// Child threads and their start, before which no row counts.
        not_before: BTreeMap<String, DateTime<Utc>>,
        /// Children of the selected stages without token figures.
        unreported_children: usize,
        /// The selected stages. A stage worktree's directory has its stage's id.
        stages: BTreeSet<String>,
    },
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct ScopeOutcome {
    pub(crate) foreign_rows: usize,
    pub(crate) missing_threads: usize,
    pub(crate) unavailable: bool,
    pub(crate) ambiguous_threads: usize,
    pub(crate) unreported_children: usize,
    /// Rows of a child from before its start; never among `foreign_rows`.
    pub(crate) replayed_rows: usize,
    /// The part of `foreign_rows` written in a selected stage's worktree.
    pub(crate) unattributed_rows: usize,
    /// The measured tokens of `unattributed_rows`.
    pub(crate) unattributed_tokens: u64,
}

impl ScopeOutcome {
    pub(super) fn copy_to(&self, diagnostics: &mut ProviderDiagnostics) {
        diagnostics.foreign_codex_rows = self.foreign_rows;
        diagnostics.missing_forward_threads = self.missing_threads;
        diagnostics.codex_scope_unavailable = usize::from(self.unavailable);
        diagnostics.ambiguous_forward_threads = self.ambiguous_threads;
        diagnostics.unreported_child_tokens = self.unreported_children;
        diagnostics.replayed_child_rows = self.replayed_rows;
        diagnostics.unattributed_codex_rows = self.unattributed_rows;
        diagnostics.unattributed_codex_tokens =
            usize::try_from(self.unattributed_tokens).unwrap_or(usize::MAX);
    }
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
        let mut scope = Self::from_selected_threads(&index.threads, range, stages);
        if let Self::Threads {
            unreported_children,
            stages: selected,
            ..
        } = &mut scope
        {
            *unreported_children = index.unreported_in(stages).codex;
            *selected = match stages {
                Some(stages) => stages.iter().cloned().collect(),
                None => index.stages.iter().cloned().collect(),
            };
        }
        scope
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
        let mut not_before = BTreeMap::new();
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
            // A thread named twice keeps its first claim, as in the live flow.
            if all.insert(thread_id.clone()) {
                if let Some(start) = thread.not_before {
                    not_before.insert(thread_id.clone(), start);
                }
            }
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
            not_before,
            unreported_children: 0,
            stages: BTreeSet::new(),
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
            not_before,
            unreported_children,
            stages,
        } => {
            let foreign = |row: &NormalizedEvent| is_foreign(row, threads);
            (outcome.unattributed_rows, outcome.unattributed_tokens) =
                unattributed(rows.iter().filter(|row| foreign(row)), stages);
            outcome.foreign_rows = remove_where(rows, foreign);
            outcome.replayed_rows = remove_where(rows, |row| {
                let thread = row.codex_thread_id.as_deref();
                let start = thread.and_then(|thread| not_before.get(thread));
                replayed(row.event_timestamp, start.copied())
            });
            outcome.ambiguous_threads = *ambiguous;
            outcome.unreported_children = *unreported_children;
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

fn is_foreign(row: &NormalizedEvent, threads: &BTreeSet<String>) -> bool {
    row.codex_thread_conflict
        || row
            .codex_thread_id
            .as_deref()
            .is_none_or(|thread| !threads.contains(thread))
}

/// The count and measured tokens of the rollout rows among `foreign` whose
/// project is one of `stages`. A hint for the reader: it attributes nothing.
fn unattributed<'a>(
    foreign: impl Iterator<Item = &'a NormalizedEvent>,
    stages: &BTreeSet<String>,
) -> (usize, u64) {
    foreign
        .filter(|row| is_rollout_row(row) && stages.contains(&row.project))
        .fold((0, 0), |(count, sum), row| {
            // A fallback row beside direct rows can repeat their figures.
            let tokens = if row.provenance.is_measured() {
                // The resident input holds the cache counts.
                let input = row.tokens.resident_input_tokens.unwrap_or(0);
                input.saturating_add(row.tokens.output_tokens.unwrap_or(0))
            } else {
                0
            };
            (count + 1, tokens.saturating_add(sum))
        })
}

/// Drops the rollout rows `dropped` selects; returns how many went.
fn remove_where(
    rows: &mut Vec<NormalizedEvent>,
    dropped: impl Fn(&NormalizedEvent) -> bool,
) -> usize {
    let before = rows.len();
    rows.retain(|row| !is_rollout_row(row) || !dropped(row));
    before - rows.len()
}

#[cfg(test)]
#[path = "codex_scope_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "codex_scope_children_tests.rs"]
mod children_tests;
