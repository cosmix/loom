//! Which of a session's workers write the stage's tree: its subagents still
//! out, and the stage's native-worker records.

use std::collections::HashSet;
use std::path::Path;

use crate::native_worker::index::{stage_disposition, stage_units};
use crate::provider_data::ledger::json_lines;
use crate::subagent_lifecycle::claude_running::{
    started_workers, stopped_since, worker_handed_back, StartedWorker,
};
use crate::subagent_lifecycle::LifecycleRecord;
use crate::verify::review::gate::REVIEWER_AGENT_TYPE;

/// Agent types that read the tree and never write it.
pub(crate) const READ_ONLY_AGENT_TYPES: [&str; 5] = [
    REVIEWER_AGENT_TYPE,
    "loom-logic-prober",
    "Explore",
    "Plan",
    "loom-advisor",
];

/// The session's subagents that write the stage's tree, and its native units.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TreeWriters {
    /// `(agent type, agent id)` of each writing subagent still out.
    pub(crate) out: Vec<(String, String)>,
    /// Why a native unit is active or unverifiable, if one is.
    pub(crate) native: Option<String>,
    /// Whether any writer or native unit ever started.
    pub(crate) started: bool,
    /// Identifies the set of writer starts; any new start changes it.
    pub(crate) quiet_key: String,
}

impl TreeWriters {
    pub(crate) fn writing(&self) -> bool {
        !self.out.is_empty() || self.native.is_some()
    }
}

fn is_writer(agent_type: &str) -> bool {
    !READ_ONLY_AGENT_TYPES.contains(&agent_type)
}

pub(crate) fn tree_writers(work_dir: &Path, stage_id: &str, session_id: &str) -> TreeWriters {
    let mut starts = started_workers(work_dir, stage_id, session_id);
    starts.retain(|worker| is_writer(&worker.agent_type));
    let ids = (stage_id, session_id);
    let out = still_out(work_dir, ids, &starts, worker_handed_back);
    let loaded = stage_units(work_dir, stage_id);
    // Without a record there is nothing for the disposition to read.
    let native = (!loaded.is_empty())
        .then(|| stage_disposition(work_dir, stage_id).blocker(stage_id))
        .flatten();
    let mut units: Vec<(String, String)> = loaded
        .into_iter()
        .filter_map(Result::ok)
        .map(|unit| (unit.manifest.unit_id, unit.manifest.invocation_id))
        .collect();
    units.sort();
    TreeWriters {
        out,
        native,
        started: !starts.is_empty() || !units.is_empty(),
        quiet_key: quiet_key(&starts, &units),
    }
}

fn quiet_key(starts: &[StartedWorker], units: &[(String, String)]) -> String {
    let mut text = String::new();
    for worker in starts {
        let started = worker.started.to_rfc3339();
        let parent = &worker.parent_session_id;
        text.push_str(&format!(
            "claude\t{parent}\t{}\t{started}\n",
            worker.agent_id
        ));
    }
    for (unit, invocation) in units {
        text.push_str(&format!("native\t{unit}\t{invocation}\n"));
    }
    crate::utils::sha256_hex(text.as_bytes())
}

/// `(agent type, agent id)` of each worker this session started that has no
/// recorded stop since its latest start and that `done` does not count as
/// returned, in start order.
pub(crate) fn workers_out(
    work_dir: &Path,
    stage_id: &str,
    session_id: &str,
    done: impl Fn(&StartedWorker) -> bool,
) -> Vec<(String, String)> {
    let started = started_workers(work_dir, stage_id, session_id);
    still_out(work_dir, (stage_id, session_id), &started, done)
}

/// [`workers_out`] over starts already read.
fn still_out(
    work_dir: &Path,
    (stage_id, session_id): (&str, &str),
    started: &[StartedWorker],
    done: impl Fn(&StartedWorker) -> bool,
) -> Vec<(String, String)> {
    let dir = work_dir.join("subagents").join(stage_id);
    let records = lifecycle_records(&dir.join("lifecycle.jsonl"));
    let mut seen = HashSet::new();
    started
        .iter()
        .filter(|worker| !stopped_since(&records, stage_id, session_id, worker) && !done(worker))
        .filter(|worker| seen.insert(worker.agent_id.as_str()))
        .map(|worker| (worker.agent_type.clone(), worker.agent_id.clone()))
        .collect()
}

/// The stage's lifecycle journal rows that parse, in file order.
fn lifecycle_records(journal: &Path) -> Vec<LifecycleRecord> {
    json_lines(journal)
        .into_iter()
        .filter_map(|row| serde_json::from_value(row).ok())
        .collect()
}
