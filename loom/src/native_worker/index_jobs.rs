//! The per-invocation projection the status dashboards list.

use std::path::PathBuf;

use chrono::{DateTime, Utc};

use super::StageRecords;
use crate::native_worker::model::{NativeEvent, Outcome, Phase, Provider};

/// One invocation as the dashboards show it, whether or not a provider session started.
#[derive(Debug, PartialEq, Eq)]
pub struct NativeJob {
    pub unit_id: String,
    pub invocation_id: String,
    pub model: String,
    pub effort: String,
    pub provider: Provider,
    pub phase: Phase,
    pub outcome: Option<Outcome>,
    pub outcome_reason: Option<String>,
    pub thread_id: Option<String>,
    pub started_at: DateTime<Utc>,
    /// The `at` of the `Terminal` record; `None` while the unit runs.
    pub ended_at: Option<DateTime<Utc>>,
    pub deadline_secs: u64,
}

/// Every invocation of `records`, oldest first.
pub fn jobs_in(records: &StageRecords) -> Vec<NativeJob> {
    let mut jobs: Vec<NativeJob> = records
        .units
        .iter()
        .map(|(unit, events)| {
            let ended_at = events.iter().find_map(|record| match record.event {
                NativeEvent::Terminal { .. } => Some(record.at),
                _ => None,
            });
            NativeJob {
                unit_id: unit.manifest.unit_id.clone(),
                invocation_id: unit.manifest.invocation_id.clone(),
                model: unit.manifest.model.clone(),
                effort: unit.manifest.effort.clone(),
                provider: unit.manifest.provider,
                phase: unit.phase,
                outcome: unit.outcome,
                outcome_reason: unit.outcome_reason.clone(),
                thread_id: unit.thread_id.clone(),
                // Time spent queued does not count against the deadline.
                started_at: unit.startable_since,
                ended_at,
                deadline_secs: unit.manifest.deadline_secs,
            }
        })
        .collect();
    jobs.sort_by(|a, b| {
        a.started_at
            .cmp(&b.started_at)
            .then_with(|| a.invocation_id.cmp(&b.invocation_id))
    });
    jobs
}

/// One answered agy prompt: the `Usage` event with the unit that wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativeUsage {
    pub unit_id: String,
    pub invocation_id: String,
    pub workspace_root: PathBuf,
    pub seq: u64,
    pub at: DateTime<Utc>,
    pub turn_id: String,
    pub model: String,
    pub effort: String,
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
    pub thought: u64,
    pub child: Option<String>,
}

/// Every `Usage` event of every agy invocation of `records`, by time, invocation, sequence.
pub fn usage_in(records: &StageRecords) -> Vec<NativeUsage> {
    let mut rows: Vec<NativeUsage> = records
        .units
        .iter()
        .filter(|(unit, _)| unit.manifest.provider == Provider::Agy)
        .flat_map(|(unit, events)| {
            events.iter().filter_map(move |record| match &record.event {
                NativeEvent::Usage {
                    turn_id,
                    model,
                    effort,
                    input,
                    cache_read,
                    cache_write,
                    output,
                    thought,
                    child,
                } => Some(NativeUsage {
                    unit_id: unit.manifest.unit_id.clone(),
                    invocation_id: unit.manifest.invocation_id.clone(),
                    workspace_root: unit.manifest.workspace_root.clone(),
                    seq: record.seq,
                    at: record.at,
                    turn_id: turn_id.clone(),
                    model: model.clone(),
                    effort: effort.clone(),
                    input: *input,
                    cache_read: *cache_read,
                    cache_write: *cache_write,
                    output: *output,
                    thought: *thought,
                    child: child.clone(),
                }),
                _ => None,
            })
        })
        .collect();
    rows.sort_by(|a, b| {
        a.at.cmp(&b.at)
            .then_with(|| a.invocation_id.cmp(&b.invocation_id))
            .then_with(|| a.seq.cmp(&b.seq))
    });
    rows
}
