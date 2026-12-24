//! The tracker sources of agy workers: one per invocation whose ACP session id
//! is recorded, reading the invocation's own journal.

use super::accumulate::NativeUnit;
use super::discover::Source;
use super::model::AgentKind;
use crate::native_worker::index::{jobs_in, NativeJob, StageRecords};
use crate::native_worker::model::Provider;
use std::path::Path;

pub(crate) const AGY_PREFIX: &str = "agy-";
const JOURNAL_FILE: &str = "events.jsonl";

/// The source of `job`, only for an agy invocation whose session id is
/// recorded: a unit without one has no agent, as a Codex unit without a
/// thread has none.
pub(super) fn agy_source(stage_id: &str, job: &NativeJob, work_root: &Path) -> Option<Source> {
    if job.provider != Provider::Agy {
        return None;
    }
    let session = job.thread_id.as_deref()?;
    if !crate::agent_state::is_safe_id(session) {
        return None;
    }
    let dir = crate::native_worker::store::invocation_dir(work_root, stage_id, &job.invocation_id);
    Some(Source {
        stage_id: stage_id.to_owned(),
        key: format!("{AGY_PREFIX}{session}"),
        kind: AgentKind::Agy,
        path: dir.join(JOURNAL_FILE).to_string_lossy().into_owned(),
        agent_type: None,
        parent: None,
        unit: Some(NativeUnit {
            unit_id: job.unit_id.clone(),
            model: job.model.clone(),
            effort: job.effort.clone(),
        }),
        not_before: None,
        run: None,
        session_over: false,
    })
}

/// The agy sources of one stage's records.
pub(super) fn agy_sources(work_root: &Path, stage_id: &str, records: &StageRecords) -> Vec<Source> {
    jobs_in(records)
        .iter()
        .filter_map(|job| agy_source(stage_id, job, work_root))
        .collect()
}

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
#[path = "discover_agy_tests.rs"]
mod tests;
