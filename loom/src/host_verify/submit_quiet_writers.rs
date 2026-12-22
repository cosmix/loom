//! Who writes the stage's tree: the session's subagents still out, the
//! stage's native units, and its contract writer.

use std::collections::HashSet;
use std::path::Path;

use crate::fs::{session_files::load_session_exact, stage_store::load_stage};
use crate::native_worker::index::{stage_disposition, stage_units};
use crate::orchestrator::coherence::contract_writer_runs;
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

/// Each source of writers has its own field: subagents, native units, and the
/// companion contract session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TreeWriters {
    /// `(agent type, agent id)` of each writing subagent still out.
    pub(crate) out: Vec<(String, String)>,
    /// Why a native unit is active or unverifiable, if one is.
    pub(crate) native: Option<String>,
    /// Session id of the stage's live contract writer.
    pub(crate) contract_writer: Option<String>,
    /// Whether any writing subagent or native unit ever started.
    pub(crate) started: bool,
    /// Identifies writer starts and the live contract writer, if any.
    pub(crate) quiet_key: String,
}

impl TreeWriters {
    pub(crate) fn writing(&self) -> bool {
        !self.out.is_empty() || self.native.is_some() || self.contract_writer.is_some()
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
    let contract_writer = live_contract_writer(work_dir, stage_id);
    TreeWriters {
        out,
        native,
        started: !starts.is_empty() || !units.is_empty(),
        quiet_key: quiet_key(&starts, &units, contract_writer.as_deref()),
        contract_writer,
    }
}

fn live_contract_writer(work_dir: &Path, stage_id: &str) -> Option<String> {
    let id = load_stage(stage_id, work_dir)
        .ok()?
        .unit_record
        .contract_session?;
    let session = load_session_exact(work_dir, &id).ok()??;
    contract_writer_runs(&session).then_some(id)
}

fn quiet_key(
    starts: &[StartedWorker],
    units: &[(String, String)],
    contract_writer: Option<&str>,
) -> String {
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
    if let Some(id) = contract_writer {
        text.push_str(&format!("contract\t{id}\n"));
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
