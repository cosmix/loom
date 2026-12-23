use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use chrono::{DateTime, Utc};

use crate::native_worker::index;
use crate::native_worker::model::{NativeUnitState, Provider};
use crate::tokens::children;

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
    /// [`Self::load_with_codex_root`] with the default Codex root.
    #[cfg(test)]
    pub(super) fn load(root: Option<&Path>) -> Self {
        Self::load_with_codex_root(root, None)
    }

    /// `codex_root` is the root holding `sessions` and `archived_sessions` that
    /// the report reads its Codex rows from; `None` is the default one.
    pub(super) fn load_with_codex_root(root: Option<&Path>, codex_root: Option<&Path>) -> Self {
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
            result.add_stage(root, codex_root, stage_id);
        }
        result.stages = stages;
        result
    }

    fn add_stage(&mut self, root: &Path, codex_root: Option<&Path>, stage_id: &str) {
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
        let unreported = unreported_children(root, codex_root, stage_id, &units);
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

/// The children of `units` without figures. Told apart by the unit's provider,
/// so a Codex child whose id names no thread still counts as Codex's.
fn unreported_children(
    root: &Path,
    codex_root: Option<&Path>,
    stage_id: &str,
    units: &[NativeUnitState],
) -> UnreportedChildren {
    let agy: HashSet<(&str, &str)> = units
        .iter()
        .filter(|unit| unit.manifest.provider == Provider::Agy)
        .flat_map(|unit| {
            unit.children
                .iter()
                .map(|child| (unit.manifest.unit_id.as_str(), child.id.as_str()))
        })
        .collect();
    let mut counts = UnreportedChildren::default();
    for child in silent_children(root, codex_root, stage_id) {
        if agy.contains(&(child.unit_id.as_str(), child.child_id.as_str())) {
            counts.agy += 1;
        } else {
            counts.codex += 1;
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
