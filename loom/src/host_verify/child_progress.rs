//! The outcomes of a host child's job, recorded as each criterion finishes,
//! and the logs its criteria write while they run.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use anyhow::{bail, Result};

use super::child::SUMMARY_MAX_BYTES;
use super::child_results::rerun_of_criterion;
use super::results::Rerun;
use super::{store, CriterionOutcome, RunOrigin};
use crate::models::dispute::truncate_to_byte_limit;
use crate::models::stage::AcceptanceCriterion;
use crate::verify::criteria::{format_criterion_result, CriterionResult, LiveOutput};

/// The label, and log name, of acceptance criterion `index` in a job.
pub(super) fn acceptance_label(index: usize) -> String {
    format!("acceptance-{index}")
}

/// The outcomes of one job, persisted as each arrives. The acceptance
/// observer cannot return an error, so the first store failure is kept and
/// turned into the job's error once the criteria finish.
pub(super) struct Progress {
    work_dir: PathBuf,
    stage_id: String,
    job_id: String,
    rerun_context: OnceLock<(Vec<AcceptanceCriterion>, PathBuf)>,
    state: Mutex<ProgressState>,
}

#[derive(Default)]
struct ProgressState {
    outcomes: Vec<CriterionOutcome>,
    failure: Option<String>,
    reruns: BTreeMap<usize, Rerun>,
}

impl Progress {
    pub(super) fn new(work_dir: &Path, stage_id: &str, job_id: &str) -> Self {
        Self {
            work_dir: work_dir.to_path_buf(),
            stage_id: stage_id.to_string(),
            job_id: job_id.to_string(),
            rerun_context: OnceLock::new(),
            state: Mutex::new(ProgressState::default()),
        }
    }

    fn lock(&self) -> MutexGuard<'_, ProgressState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn watch_reruns(&self, criteria: Vec<AcceptanceCriterion>, cwd: PathBuf) {
        let _ = self.rerun_context.set((criteria, cwd));
    }

    pub(super) fn rerun(&self, index: usize) -> Rerun {
        self.lock()
            .reruns
            .get(&index)
            .cloned()
            .unwrap_or(Rerun::Whole)
    }

    /// Record acceptance criterion `index`. A result answered from the cache
    /// captured no output and gets no log.
    pub(super) fn acceptance(&self, index: usize, result: &CriterionResult, setup: &[String]) {
        let rerun = self.rerun_context.get().and_then(|(criteria, cwd)| {
            let criterion = criteria.get(index)?;
            Some(rerun_of_criterion(criterion, cwd, result))
        });
        self.acceptance_with_rerun(index, result, setup, rerun.unwrap_or(Rerun::Whole));
    }

    pub(super) fn acceptance_with_rerun(
        &self,
        index: usize,
        result: &CriterionResult,
        setup: &[String],
        rerun: Rerun,
    ) {
        self.record_acceptance(index, result, setup, rerun, None);
    }

    pub(super) fn acceptance_noted(
        &self,
        index: usize,
        result: &CriterionResult,
        setup: &[String],
        rerun: Rerun,
        note: &str,
    ) {
        self.record_acceptance(index, result, setup, rerun, Some(note));
    }

    fn record_acceptance(
        &self,
        index: usize,
        result: &CriterionResult,
        setup: &[String],
        rerun: Rerun,
        note: Option<&str>,
    ) {
        if !result.success {
            self.lock().reruns.insert(index, rerun);
        }
        let mut summary = format_criterion_result(index, result, setup);
        if let Some(note) = note {
            summary = insert_second_line(&summary, note);
        }
        let outcome = CriterionOutcome {
            label: acceptance_label(index),
            passed: result.success,
            summary: truncate_to_byte_limit(&summary, SUMMARY_MAX_BYTES),
            log: None,
            duration_ms: Some(u64::try_from(result.duration.as_millis()).unwrap_or(u64::MAX)),
            origin: Some(if result.cached {
                RunOrigin::Cached
            } else {
                RunOrigin::Ran
            }),
        };
        let output =
            (!result.cached).then(|| [result.stdout.as_bytes(), result.stderr.as_bytes()].concat());
        self.record(outcome, output);
    }

    /// Copies each running criterion's output to `<job dir>/<label>.log`, the
    /// log its outcome later names, `label` giving the criterion's label. A
    /// log that cannot be opened is skipped: the outcome still records the
    /// output once the criterion ends.
    pub(super) fn live_output(&self, label: fn(usize) -> String) -> LiveOutput {
        let (work_dir, stage_id, job_id) = (
            self.work_dir.clone(),
            self.stage_id.clone(),
            self.job_id.clone(),
        );
        LiveOutput(Arc::new(move |index| {
            let log = store::open_live_log(&work_dir, &stage_id, &job_id, &label(index));
            match log {
                Ok(log) => Some(Box::new(log) as Box<dyn Write + Send>),
                Err(error) => {
                    tracing::warn!(error = %format!("{error:#}"), "no live criterion log");
                    None
                }
            }
        }))
    }

    pub(super) fn record(&self, mut outcome: CriterionOutcome, output: Option<Vec<u8>>) {
        let stored = self.store(&mut outcome, output);
        let mut state = self.lock();
        if let Err(err) = stored {
            state.failure.get_or_insert_with(|| format!("{err:#}"));
        }
        state.outcomes.push(outcome);
    }

    fn store(&self, outcome: &mut CriterionOutcome, output: Option<Vec<u8>>) -> Result<()> {
        let (work_dir, stage_id, job_id) = (&self.work_dir, &self.stage_id, &self.job_id);
        if let Some(bytes) = output {
            let log =
                store::save_criterion_log(work_dir, stage_id, job_id, &outcome.label, &bytes)?;
            outcome.log = Some(log);
        }
        store::append_progress(work_dir, stage_id, job_id, outcome)
    }

    pub(super) fn take_failure(&self) -> Result<()> {
        match self.lock().failure.take() {
            Some(failure) => bail!("cannot record the job's progress: {failure}"),
            None => Ok(()),
        }
    }

    /// Whether any outcome recorded so far failed.
    pub(super) fn any_failed(&self) -> bool {
        self.lock().outcomes.iter().any(|outcome| !outcome.passed)
    }

    /// The outcomes recorded so far, which stay recorded.
    pub(super) fn outcomes(&self) -> Vec<CriterionOutcome> {
        self.lock().outcomes.clone()
    }

    pub(super) fn take_outcomes(&self) -> Vec<CriterionOutcome> {
        std::mem::take(&mut self.lock().outcomes)
    }
}

fn insert_second_line(summary: &str, note: &str) -> String {
    match summary.split_once('\n') {
        Some((first, rest)) => format!("{first}\n{note}\n{rest}"),
        None => format!("{summary}\n{note}"),
    }
}
