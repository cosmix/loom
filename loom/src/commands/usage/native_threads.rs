use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use chrono::{DateTime, Utc};

use crate::native_worker::index;
use crate::native_worker::model::{NativeUnitState, Provider};
use crate::tokens::children;

use super::provider_types;
use super::time_range::TimeRange;
use super::ProviderSelection;

#[derive(Clone)]
pub(super) struct StageThread {
    pub(super) thread_id: String,
    pub(super) observed_at: DateTime<Utc>,
    pub(super) stage_id: String,
    /// A child thread's start: earlier rows of its rollout replay the parent's
    /// history. `None` for a worker's own thread.
    pub(super) not_before: Option<DateTime<Utc>>,
}

/// Children of native workers without token figures of their own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct UnreportedChildren {
    pub(super) codex: usize,
    pub(super) agy: usize,
}

/// Which unreported children a report uses; no sessions tree is walked for
/// any other.
#[derive(Clone, Copy)]
pub(super) struct CountScope<'a> {
    range: TimeRange,
    /// `None` selects every stage.
    stages: Option<&'a HashSet<String>>,
    codex: bool,
    agy: bool,
}

impl<'a> CountScope<'a> {
    pub(super) fn new(
        selection: ProviderSelection,
        range: TimeRange,
        stages: Option<&'a HashSet<String>>,
    ) -> Self {
        Self {
            range,
            stages,
            codex: selection.includes(provider_types::Provider::Codex),
            agy: selection.includes(provider_types::Provider::Agy),
        }
    }

    fn covers(&self, stage_id: &str) -> bool {
        (self.codex || self.agy) && self.stages.is_none_or(|stages| stages.contains(stage_id))
    }
}

#[derive(Clone)]
pub(super) struct StageUsage {
    pub(super) stage_id: String,
    pub(super) row: index::NativeUsage,
}

#[derive(Default)]
pub(super) struct NativeThreads {
    pub(super) threads: Vec<StageThread>,
    pub(super) agy_usage: Vec<StageUsage>,
    /// Every readable stage of the index.
    pub(super) stages: Vec<String>,
    /// By stage id; a stage without such a child has no entry.
    pub(super) unreported_children: BTreeMap<String, UnreportedChildren>,
    pub(super) unreadable_files: usize,
    /// The part of `unreadable_files` whose manifest names agy.
    pub(super) unreadable_agy_files: usize,
    root_absent: bool,
}

impl NativeThreads {
    /// [`Self::load_with_codex_root`] counting everything, against an empty
    /// Codex root so that no test walks the host's own.
    #[cfg(test)]
    pub(super) fn load(root: Option<&Path>) -> Self {
        let codex = tempfile::tempdir().expect("temporary Codex root");
        let range = TimeRange {
            since: DateTime::<Utc>::MIN_UTC,
            until: None,
        };
        let count = CountScope::new(ProviderSelection::All, range, None);
        Self::load_with_codex_root(root, Some(codex.path()), &count)
    }

    /// `codex_root` is the root holding `sessions` and `archived_sessions` that
    /// the report reads its Codex rows from; `None` is the default one.
    pub(super) fn load_with_codex_root(
        root: Option<&Path>,
        codex_root: Option<&Path>,
        count: &CountScope<'_>,
    ) -> Self {
        let Some(root) = root.filter(|path| path.is_dir()) else {
            return Self {
                root_absent: true,
                ..Self::default()
            };
        };
        let (stages, unreadable_files) = index::stages_with_errors(root);
        let mut result = Self {
            unreadable_files,
            ..Self::default()
        };
        for stage_id in &stages {
            result.add_stage(root, codex_root, stage_id, count);
        }
        result.stages = stages;
        result
    }

    fn add_stage(
        &mut self,
        root: &Path,
        codex_root: Option<&Path>,
        stage_id: &str,
        count: &CountScope<'_>,
    ) {
        let records = index::load_stage(root, stage_id);
        self.unreadable_files += records.unreadable_files;
        self.unreadable_agy_files += records.unreadable_agy_files;
        self.agy_usage
            .extend(index::usage_in(&records).into_iter().map(|row| StageUsage {
                stage_id: stage_id.to_owned(),
                row,
            }));
        let stage_thread = |thread: index::NativeThread, not_before| StageThread {
            thread_id: thread.thread_id,
            observed_at: thread.started_at,
            stage_id: stage_id.to_owned(),
            not_before,
        };
        let workers = index::threads_in(&records).into_iter();
        self.threads
            .extend(workers.map(|thread| stage_thread(thread, None)));
        let units = children::readable_units(root, stage_id);
        if units.iter().all(|unit| unit.children.is_empty()) {
            return;
        }
        let children = children::child_threads_in(&units).into_iter();
        self.threads.extend(children.map(|thread| {
            let start = thread.started_at;
            stage_thread(thread, Some(start))
        }));
        if !count.covers(stage_id) {
            return;
        }
        let unreported = unreported_children(root, codex_root, stage_id, &units, &records, count);
        if unreported != UnreportedChildren::default() {
            self.unreported_children
                .insert(stage_id.to_owned(), unreported);
        }
    }

    /// The unreported children of the selected stages; `None` selects every stage.
    pub(super) fn unreported_in(&self, stages: Option<&HashSet<String>>) -> UnreportedChildren {
        self.unreported_children
            .iter()
            .filter(|(stage, _)| stages.is_none_or(|selected| selected.contains(*stage)))
            .fold(UnreportedChildren::default(), |sum, (_, stage)| {
                UnreportedChildren {
                    codex: sum.codex + stage.codex,
                    agy: sum.agy + stage.agy,
                }
            })
    }

    pub(super) fn root_absent(&self) -> bool {
        self.root_absent
    }

    pub(super) fn scope_available(&self) -> bool {
        !self.root_absent && self.unreadable_files == 0
    }
}

/// The children of `units` without figures that `count` covers: those whose run may
/// overlap its range. A run starts at the child's first journal event and ends with
/// its invocation's terminal event, as the fold keeps no end time of a child; an
/// invocation without one still runs. Told apart by the unit's provider, so a Codex
/// child whose id names no thread still counts as Codex's.
fn unreported_children(
    root: &Path,
    codex_root: Option<&Path>,
    stage_id: &str,
    units: &[NativeUnitState],
    records: &index::StageRecords,
    count: &CountScope<'_>,
) -> UnreportedChildren {
    let jobs = index::jobs_in(records);
    let ended: HashMap<&str, DateTime<Utc>> = jobs
        .iter()
        .filter_map(|job| Some((job.invocation_id.as_str(), job.ended_at?)))
        .collect();
    let mut started: HashMap<(&str, &str), Provider> = HashMap::new();
    for unit in units {
        let end = ended.get(unit.manifest.invocation_id.as_str()).copied();
        for child in &unit.children {
            if count.range.overlaps(child.first_seen, end) {
                let key = (unit.manifest.unit_id.as_str(), child.id.as_str());
                started.insert(key, unit.manifest.provider);
            }
        }
    }
    let mut counts = UnreportedChildren::default();
    if started.is_empty() {
        return counts;
    }
    // Agy figures come from the journal, so without a Codex count the reader
    // gets a root that is no directory and walks nothing.
    let silent = if count.codex {
        silent_children(root, codex_root, stage_id)
    } else {
        let mut found = children::child_tokens(root, Some(Path::new("")), stage_id);
        found.retain(|child| !child.reported);
        found
    };
    for child in silent {
        match started.get(&(child.unit_id.as_str(), child.child_id.as_str())) {
            Some(Provider::Codex) if count.codex => counts.codex += 1,
            Some(Provider::Agy) if count.agy => counts.agy += 1,
            _ => {}
        }
    }
    counts
}

/// The children of `stage_id` without figures in any sessions tree the report
/// reads.
fn silent_children(
    root: &Path,
    codex_root: Option<&Path>,
    stage_id: &str,
) -> Vec<children::ChildTokens> {
    let Some(codex_root) = codex_root else {
        let mut found = children::child_tokens(root, None, stage_id);
        found.retain(|child| !child.reported);
        return found;
    };
    let read = |tree: &str| children::child_tokens(root, Some(&codex_root.join(tree)), stage_id);
    let mut found = read("sessions");
    found.retain(|child| !child.reported);
    if !found.is_empty() {
        let archived = read("archived_sessions");
        found.retain(|child| {
            !archived.iter().any(|other| {
                other.reported && other.unit_id == child.unit_id && other.child_id == child.child_id
            })
        });
    }
    found
}

#[cfg(test)]
#[path = "native_threads_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "native_threads_children_tests.rs"]
mod children_tests;
