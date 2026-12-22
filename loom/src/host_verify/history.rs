//! The gate run history of a stage: one line per ended verification host job in
//! `<state root>/verification/<stage>/history.jsonl`. Job directories are
//! pruned, so the plan's statistics are built from this file. A line holds
//! acceptance labels and timings only: no command text, path or output.
//!
//! The jsonl spool (`crate::fs::jsonl_spool`) caps the file at 1 MiB
//! (`jsonl_spool::MAX_BYTES`). Runs past the cap are only logged by the daemon,
//! so the stage's gate statistics undercount. Revisit with rotation if a stage
//! ever reaches the cap.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::child_progress::acceptance_label;
use super::results::{self, CriterionFact, RunClass, RunFacts};
use super::{slot_wait, store, CriterionOutcome, JobKind, JobRecord, JobState, RunOrigin};
use crate::fs::jsonl_spool;

/// One ended verification host job, as kept for the plan's statistics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateRun {
    pub job_id: String,
    pub kind: JobKind,
    pub state: JobState,
    pub(crate) class: RunClass,
    pub waited_secs: i64,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub criteria: Vec<GateCriterionRun>,
}

/// One acceptance outcome of a gate run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateCriterionRun {
    pub label: String,
    pub passed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<RunOrigin>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub held_pass: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by_name: Option<u32>,
    /// True for a rerun by name that rested on an unproven parser.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unproven: bool,
}

/// File name under `verification/<stage>/`.
pub const HISTORY_FILE: &str = "history.jsonl";
/// Acceptance outcomes kept per run; a run with more keeps its slowest ones (by `duration_ms`,
/// ties by index) and logs how many it dropped with `tracing::warn!`.
pub const MAX_RUN_CRITERIA: usize = 256;

/// Most bytes of one line: [`MAX_RUN_CRITERIA`] outcomes of about 110 bytes fit.
const RECORD_LIMIT: usize = 64 * 1024;
/// Job file written by `host_verify::submit::recorded` (gate-autorun) when a
/// request is answered from a recorded result; the seam test pins both.
const RECORDED_FROM_FILE: &str = "recorded-from";

/// Whether a job of `kind` in `state` is a gate run: an ended check or completion.
pub(crate) fn is_gate_run(kind: JobKind, state: JobState) -> bool {
    matches!(
        kind,
        JobKind::Check | JobKind::Complete | JobKind::VerdictComplete
    ) && state.is_terminal()
}

/// The index of an acceptance label: the exact inverse of `acceptance_label`.
pub(crate) fn acceptance_index(label: &str) -> Option<usize> {
    let index = label.strip_prefix("acceptance-")?.parse().ok()?;
    (acceptance_label(index) == label).then_some(index)
}

/// Append the ended job to its stage's history. Only terminal Check, Complete and VerdictComplete
/// jobs that are neither contracts-only nor base runs are written. Errors are returned, never
/// panicked; the caller logs them.
pub fn record_ended(work_dir: &Path, record: &JobRecord) -> Result<()> {
    if !is_gate_run(record.kind, record.state) || record.contracts || record.at_base {
        return Ok(());
    }
    let (root, relative) = location(work_dir, &record.stage_id)?;
    let facts = load_facts(work_dir, record);
    let answered = is_answered(work_dir, record);
    let class = if answered {
        RunClass::Answered
    } else {
        // A job that wrote no facts executed nothing a record could have held.
        facts.as_ref().map_or(RunClass::First, |facts| facts.class)
    };
    let run = GateRun {
        job_id: record.id.clone(),
        kind: record.kind,
        state: record.state,
        class,
        waited_secs: waited_secs(work_dir, record),
        started_at: record.started_at,
        finished_at: record.finished_at,
        criteria: acceptance_runs(record, load_outcomes(work_dir, record), facts.as_ref()),
    };
    jsonl_spool::append(&root, &relative, &run, RECORD_LIMIT)
        .with_context(|| format!("cannot record the gate run of stage '{}'", record.stage_id))
}

/// Every stored run of a stage, oldest first; empty when there is no history.
pub fn read(work_dir: &Path, stage_id: &str) -> Result<Vec<GateRun>> {
    let (root, relative) = location(work_dir, stage_id)?;
    let mut runs: Vec<GateRun> = jsonl_spool::read(&root, &relative)
        .with_context(|| format!("cannot read the gate history of stage '{stage_id}'"))?;
    let mut seen = HashSet::new();
    runs.retain(|run| seen.insert(run.job_id.clone()));
    Ok(runs)
}

/// The canonical state root and the history path of `stage_id` beneath it.
fn location(work_dir: &Path, stage_id: &str) -> Result<(PathBuf, String)> {
    crate::validation::validate_id(stage_id)?;
    let root = std::fs::canonicalize(work_dir)
        .with_context(|| format!("cannot resolve {}", work_dir.display()))?;
    let relative = format!("{}/{stage_id}/{HISTORY_FILE}", store::VERIFICATION_DIR);
    Ok((root, relative))
}

/// The job's outcomes: its result, else the progress a cancelled job left. A
/// load failure is logged and gives none, so the run itself still counts.
fn load_outcomes(work_dir: &Path, record: &JobRecord) -> Vec<CriterionOutcome> {
    let loaded = match store::load_result(work_dir, &record.stage_id, &record.id) {
        Ok(Some(result)) => Ok(result.criteria),
        Ok(None) => store::read_progress(work_dir, &record.stage_id, &record.id),
        Err(error) => Err(error),
    };
    loaded.unwrap_or_else(|error| {
        tracing::warn!(stage = %record.stage_id, job = %record.id,
            error = %format!("{error:#}"), "gate run recorded without its criteria");
        Vec::new()
    })
}

/// Whole seconds the job waited in the queue and for check slots, never below zero.
fn waited_secs(work_dir: &Path, record: &JobRecord) -> i64 {
    let queue_ms = record.started_at.map_or(0, |started| {
        (started - record.queued_at).num_milliseconds().max(0)
    });
    let slot_ms = load_slot_wait_ms(work_dir, record);
    queue_ms.saturating_add(slot_ms) / 1_000
}

/// Milliseconds the job's commands waited for check slots; absent or unreadable is zero.
fn load_slot_wait_ms(work_dir: &Path, record: &JobRecord) -> i64 {
    let loaded = slot_wait::load_slot_wait(work_dir, record.kind, &record.stage_id, &record.id);
    let wait = match loaded {
        Ok(Some(wait)) => wait,
        Ok(None) => return 0,
        Err(error) => {
            tracing::warn!(
                stage = %record.stage_id,
                job = %record.id,
                error = %format!("{error:#}"),
                "gate run recorded without its slot wait"
            );
            return 0;
        }
    };
    let at = record.finished_at.unwrap_or_else(Utc::now);
    i64::try_from(wait.total(at).as_millis()).unwrap_or(i64::MAX)
}

/// The run facts written by the child; a read error is logged and treated as absent.
fn load_facts(work_dir: &Path, record: &JobRecord) -> Option<RunFacts> {
    results::load_run_facts(work_dir, &record.stage_id, &record.id).unwrap_or_else(|error| {
        tracing::warn!(stage = %record.stage_id, job = %record.id,
            error = %format!("{error:#}"), "gate run recorded without its run facts");
        None
    })
}

/// Whether the job carries the marker written for a recorded answer.
fn is_answered(work_dir: &Path, record: &JobRecord) -> bool {
    match store::load_job_file(work_dir, &record.stage_id, &record.id, RECORDED_FROM_FILE) {
        Ok(Some(_)) => true,
        Ok(None) => false,
        Err(error) => {
            tracing::warn!(stage = %record.stage_id, job = %record.id,
                error = %format!("{error:#}"), "cannot check whether the gate run was answered");
            false
        }
    }
}

/// The acceptance outcomes of `outcomes`, at most [`MAX_RUN_CRITERIA`] of them.
fn acceptance_runs(
    record: &JobRecord,
    outcomes: Vec<CriterionOutcome>,
    facts: Option<&RunFacts>,
) -> Vec<GateCriterionRun> {
    let by_label: HashMap<&str, &CriterionFact> = facts
        .into_iter()
        .flat_map(|facts| facts.criteria.iter())
        .map(|fact| (fact.label.as_str(), fact))
        .collect();
    let mut runs: Vec<(usize, GateCriterionRun)> = outcomes
        .into_iter()
        .filter_map(|outcome| {
            let index = acceptance_index(&outcome.label)?;
            let label = acceptance_label(index);
            let fact = by_label.get(label.as_str()).copied();
            let run = GateCriterionRun {
                label,
                passed: outcome.passed,
                duration_ms: outcome.duration_ms,
                origin: outcome.origin,
                held_pass: fact.is_some_and(|fact| fact.held_pass),
                by_name: fact.and_then(|fact| fact.by_name),
                unproven: fact.is_some_and(|fact| fact.by_name.is_some() && fact.unproven),
            };
            Some((index, run))
        })
        .collect();
    let dropped = runs.len().saturating_sub(MAX_RUN_CRITERIA);
    if dropped > 0 {
        runs.sort_by_key(|(index, run)| (Reverse(run.duration_ms), *index));
        runs.truncate(MAX_RUN_CRITERIA);
        runs.sort_by_key(|(index, _)| *index);
        tracing::warn!(stage = %record.stage_id, job = %record.id, dropped,
            "gate run keeps only its slowest criteria");
    }
    runs.into_iter().map(|(_, run)| run).collect()
}
