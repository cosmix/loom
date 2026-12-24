//! What the native worker records name for the tracker: the Codex threads to look
//! rollouts up for, the agy journals, and when each of those agents ran.

use super::children::{self, StageThread};
use super::discover::Source;
use super::discover_agy;
use super::run_evidence::{native_runs, RunEvidence};
use crate::models::session::Session;
use crate::native_worker::index;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

/// What the native worker records of every stage name.
#[derive(Default)]
pub(super) struct NativeSources {
    /// The Codex threads, a stage's workers before their children. A thread id
    /// named twice keeps its first claim.
    pub(super) threads: Vec<StageThread>,
    pub(super) agy: Vec<Source>,
    /// The recorded runs by stage id and agent key.
    pub(super) runs: HashMap<(String, String), RunEvidence>,
}

/// The native agents of `stages`; `sessions` are every session record by id.
pub(super) fn native_sources(
    work_root: &Path,
    stages: &BTreeSet<&str>,
    sessions: &HashMap<&str, &Session>,
    now: i64,
) -> NativeSources {
    let mut found = NativeSources::default();
    let mut seen = HashSet::new();
    for stage in stages {
        let records = index::load_stage(work_root, stage);
        let agy = discover_agy::agy_sources(work_root, stage, &records);
        found.agy.extend(agy);
        for (key, run) in native_runs(work_root, stage, &records, sessions, now) {
            found.runs.insert(((*stage).to_owned(), key), run);
        }
        let units = children::readable_units(work_root, stage);
        let workers = index::threads_in(&records)
            .into_iter()
            .map(|thread| StageThread::worker(stage, thread));
        let children = children::child_threads_in(&units)
            .into_iter()
            .map(|thread| StageThread::child(stage, thread));
        found.threads.extend(
            workers
                .chain(children)
                .filter(|thread| seen.insert(thread.thread_id.clone())),
        );
    }
    found
}
