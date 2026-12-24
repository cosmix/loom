//! When each provider session of an invocation ran: the worker's own and its
//! children's.

use chrono::{DateTime, Utc};

use super::StageRecords;
use crate::native_worker::model::{EventRecord, NativeEvent, Ownership, Provider};

/// One provider session's latest run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeRun {
    /// A Codex thread id or an agy session id.
    pub id: String,
    pub started_at: DateTime<Utc>,
    /// When it ended, went idle, or its invocation became terminal.
    pub ended_at: Option<DateTime<Utc>>,
}

/// The runs of one invocation, with what bounds a run that has no end record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvocationRuns {
    pub provider: Provider,
    pub owner_session_id: String,
    pub last_progress_at: DateTime<Utc>,
    pub ownership: Ownership,
    pub runs: Vec<NativeRun>,
}

/// The runs of every invocation of `records`.
pub fn runs_in(records: &StageRecords) -> Vec<InvocationRuns> {
    records
        .units
        .iter()
        .map(|(unit, events)| InvocationRuns {
            provider: unit.manifest.provider,
            owner_session_id: unit.manifest.owner_session_id.clone(),
            last_progress_at: unit.last_progress_at,
            ownership: unit.ownership,
            runs: runs_of(events),
        })
        .collect()
}

/// A child that runs again after it ended starts a new run. Nothing after the
/// terminal record counts, as in `fold`.
fn runs_of(events: &[EventRecord]) -> Vec<NativeRun> {
    let mut runs: Vec<NativeRun> = Vec::new();
    for record in events {
        match &record.event {
            NativeEvent::ThreadStarted { thread_id: id }
            | NativeEvent::Child { id, live: true, .. } => begin(&mut runs, id, record.at),
            NativeEvent::Child {
                id, live: false, ..
            } => runs
                .iter_mut()
                .filter(|run| run.id == *id)
                .for_each(|run| end(run, record.at)),
            NativeEvent::Terminal { .. } => {
                runs.iter_mut().for_each(|run| end(run, record.at));
                break;
            }
            _ => {}
        }
    }
    runs
}

fn begin(runs: &mut Vec<NativeRun>, id: &str, at: DateTime<Utc>) {
    match runs.iter_mut().find(|run| run.id == id) {
        Some(run) if run.ended_at.is_some() => {
            run.started_at = at;
            run.ended_at = None;
        }
        Some(_) => {}
        None => runs.push(NativeRun {
            id: id.to_owned(),
            started_at: at,
            ended_at: None,
        }),
    }
}

fn end(run: &mut NativeRun, at: DateTime<Utc>) {
    run.ended_at.get_or_insert(at);
}

#[cfg(test)]
#[path = "index_runs_tests.rs"]
mod tests;
