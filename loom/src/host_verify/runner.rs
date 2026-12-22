//! The daemon's host-job runner: starts each queued job as a
//! `loom stage verify-host` child, polls it with `try_wait`, and ends it on
//! cancellation, deadline or output cap (common.md 3.4).
//!
//! The orchestrator tick is single-threaded, so `tick` never waits on a
//! child; retiring one blocks at most `process::owned::CLEANUP_GRACE`. Every
//! record change is a compare-and-set under the stage lock: the record is
//! reloaded and changed only when it is still this job in the expected state,
//! so a cancellation written by another process is never overwritten.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{ensure, Context, Result};
use chrono::Utc;

use super::runner_records::{compare_and_set, end_record, fail_unheld_running, Cas};
pub use super::signals::recover_after_restart;
use super::signals::{kill_groups, retire};
pub(crate) use super::spawn::is_session_variable;
use super::spawn::{reaped_outcome, spawn_child};
use super::{slot_wait, store, test_jobs, JobKind, JobRecord, JobState};
use crate::models::stage::Stage;
use crate::process::OwnedProcess;

/// The detail of a job the graceful shutdown cancelled. Unlike a superseding
/// cancel, no successor job exists, so a freeze job carrying it is recorded as refused.
pub(crate) const DAEMON_STOPPED: &str = "daemon stopped";
/// `child.log` past this size ends the job.
const CHILD_LOG_MAX_BYTES: u64 = 4 * 1024 * 1024;
/// How the detail of a job ended for passing its deadline starts; a test job's state is read from it.
pub(super) const DEADLINE_DETAIL: &str = "deadline of";

/// What the runner spawns: `<program> <args_prefix..> <stage> --job <id>`.
pub struct RunnerConfig {
    pub program: PathBuf,
    pub args_prefix: Vec<String>,
}

impl RunnerConfig {
    /// The running loom binary's `stage verify-host`.
    pub fn daemon_default() -> Result<Self> {
        let program = std::env::current_exe().context("cannot locate the loom binary")?;
        Ok(Self {
            program: installed_binary(program),
            args_prefix: vec!["stage".to_string(), "verify-host".to_string()],
        })
    }
}

/// A job whose child this runner holds.
struct RunningJob {
    stage_id: String,
    kind: JobKind,
    process: OwnedProcess,
    log: File,
    started: Instant,
    deadline: Duration,
}

/// Owns one child per running job; dropping the runner kills them all.
pub struct HostJobRunner {
    work_dir: PathBuf,
    config: RunnerConfig,
    deadline_override: Option<Duration>,
    running: HashMap<String, RunningJob>,
}

impl HostJobRunner {
    pub fn new(work_dir: PathBuf, config: RunnerConfig) -> Self {
        Self {
            work_dir,
            config,
            deadline_override: None,
            running: HashMap::new(),
        }
    }

    /// Give every job of this runner `deadline` instead of
    /// [`job_deadline_secs`]; tests use it.
    pub fn with_deadline_override(mut self, deadline: Duration) -> Self {
        self.deadline_override = Some(deadline);
        self
    }

    /// End cancelled, overdue and oversized jobs, reap exited children, fail
    /// `Running` records no runner holds, then start queued jobs. Returns
    /// exactly the records of
    /// the jobs this call ended or reaped. A failure on one job is logged and
    /// retried on the next tick; it never stops the others.
    pub fn tick(&mut self) -> Result<Vec<JobRecord>> {
        let mut ended = self.settle_held();
        // Before `start_queued`: its promotion of a waiting job needs the
        // stranded current record terminal first.
        match fail_unheld_running(&self.work_dir, &|id| self.running.contains_key(id)) {
            Ok(failed) => ended.extend(failed),
            Err(error) => warn_job("-", "could not settle unheld host jobs", &error),
        }
        // Records settled above are already final; a failure to list or start
        // queued jobs must not drop them.
        match self.start_queued() {
            Ok(started) => ended.extend(started),
            Err(error) => warn_job("-", "could not start queued host jobs", &error),
        }
        Ok(ended)
    }

    /// The tick's end and reap steps alone, for a caller about to block the tick.
    pub fn settle_held(&mut self) -> Vec<JobRecord> {
        let mut ended = Vec::new();
        let held: Vec<String> = self.running.keys().cloned().collect();
        for job_id in held {
            match self.check_held(&job_id) {
                Ok(record) => ended.extend(record),
                Err(error) => warn_job(&job_id, "could not settle a host job", &error),
            }
        }
        ended
    }

    /// Whether this runner holds a gate child of `stage_id`.
    pub fn holds_stage(&self, stage_id: &str) -> bool {
        self.running
            .values()
            .any(|job| job.kind != JobKind::Test && job.stage_id == stage_id)
    }

    /// The graceful stop: cancel every running record with `daemon stopped`,
    /// so waiters stop waiting, then kill each child and its criteria.
    pub fn shutdown(&mut self) {
        let work_dir = &self.work_dir;
        for (job_id, mut job) in self.running.drain() {
            let stage_id = job.stage_id.as_str();
            let stopped = compare_and_set(work_dir, stage_id, &job_id, JobState::Running, |r| {
                end_record(r, JobState::Cancelled, Some(DAEMON_STOPPED.to_string()));
            });
            if let Err(error) = stopped {
                warn_job(&job_id, "could not mark a host job stopped", &error);
            }
            retire(work_dir, stage_id, &job_id, &mut job.process);
        }
    }

    /// Steps 1 and 2 of the tick for one held job. The job stays held until
    /// its record is settled, so an error is retried on the next tick.
    fn check_held(&mut self, job_id: &str) -> Result<Option<JobRecord>> {
        let job = self.running.get_mut(job_id).context("job not held")?;
        let stage_id = job.stage_id.clone();
        // The deadline and output cap come first: a corrupt record must not
        // keep a runaway child alive.
        if let Some(detail) = overrun(&self.work_dir, job_id, job) {
            retire(&self.work_dir, &stage_id, job_id, &mut job.process);
            return self.settle(&stage_id, job_id, JobState::Failed, Some(detail));
        }
        let current = store::live_record(&self.work_dir, &stage_id, job_id)?;
        if !current
            .as_ref()
            .is_some_and(|r| r.id == job_id && r.state == JobState::Running)
        {
            retire(&self.work_dir, &stage_id, job_id, &mut job.process);
            self.running.remove(job_id);
            return match current.filter(|r| r.id == job_id) {
                Some(record) => Ok(Some(record)),
                None => store::load_job_record(&self.work_dir, &stage_id, job_id),
            };
        }
        let Some(status) = job.process.try_wait()? else {
            return Ok(None);
        };
        let reaped = reaped_outcome(&self.work_dir, &stage_id, job_id, status, &job.log);
        if reaped.without_result {
            // A child that died mid-run never stopped its criteria, which
            // lead groups of their own.
            kill_groups(&self.work_dir, &stage_id, job_id);
        }
        self.settle(&stage_id, job_id, reaped.state, reaped.detail)
    }

    /// End a held job's record and release the job.
    fn settle(
        &mut self,
        stage_id: &str,
        job_id: &str,
        state: JobState,
        detail: Option<String>,
    ) -> Result<Option<JobRecord>> {
        let cas = compare_and_set(&self.work_dir, stage_id, job_id, JobState::Running, |r| {
            end_record(r, state, detail);
        })?;
        self.running.remove(job_id);
        Ok(match cas {
            Cas::Applied(record) => Some(record),
            Cas::Refused(record) => record,
        })
    }

    /// Step 3: promote waiting jobs, then start every queued job.
    fn start_queued(&mut self) -> Result<Vec<JobRecord>> {
        let mut ended = Vec::new();
        for record in queued_records(&self.work_dir)? {
            match self.start(&record) {
                Ok(failed) => ended.extend(failed),
                Err(error) => warn_job(&record.id, "could not start a host job", &error),
            }
        }
        Ok(ended)
    }

    /// Start one queued job: `Running` and `started_at` before the spawn,
    /// `pid` after it. Returns the record when the job failed to start.
    fn start(&mut self, record: &JobRecord) -> Result<Option<JobRecord>> {
        let (stage_id, job_id) = (record.stage_id.as_str(), record.id.as_str());
        let (deadline, policy_hash) = match budget_for_job(record, &self.work_dir) {
            Ok((budget, policy)) => (self.deadline_override.unwrap_or(budget), policy),
            Err(error) => {
                let detail = format!("cannot calculate the host job budget: {error:#}");
                return self.fail_to_start(stage_id, job_id, JobState::Queued, detail);
            }
        };
        let started = compare_and_set(&self.work_dir, stage_id, job_id, JobState::Queued, |r| {
            r.state = JobState::Running;
            r.started_at = Some(Utc::now());
        })?;
        if !matches!(started, Cas::Applied(_)) {
            return Ok(None);
        }
        let (process, log) =
            match spawn_child(&self.work_dir, &self.config, stage_id, job_id, &policy_hash) {
                Ok(spawned) => spawned,
                Err(error) => {
                    let detail = format!("cannot start verify-host: {error:#}");
                    return self.fail_to_start(stage_id, job_id, JobState::Running, detail);
                }
            };
        let mut job = RunningJob {
            stage_id: stage_id.to_string(),
            kind: record.kind,
            process,
            log,
            started: Instant::now(),
            deadline,
        };
        let pid = job.process.child().id();
        // Held before the pid is written: a failed write must not orphan it.
        self.running.insert(job_id.to_string(), job);
        let recorded = compare_and_set(&self.work_dir, stage_id, job_id, JobState::Running, |r| {
            r.pid = Some(pid);
        });
        if let Err(error) = recorded {
            warn_job(job_id, "could not record a host job's pid", &error);
        }
        Ok(None)
    }

    fn fail_to_start(
        &self,
        stage_id: &str,
        job_id: &str,
        expected: JobState,
        detail: String,
    ) -> Result<Option<JobRecord>> {
        let cas = compare_and_set(&self.work_dir, stage_id, job_id, expected, |r| {
            end_record(r, JobState::Failed, Some(detail));
        })?;
        Ok(match cas {
            Cas::Applied(record) => Some(record),
            Cas::Refused(_) => None,
        })
    }
}

impl Drop for HostJobRunner {
    /// `OwnedProcess` kills a child's own group on drop; its criteria lead
    /// groups of their own, which only the job's `groups` file names.
    fn drop(&mut self) {
        for (job_id, job) in &mut self.running {
            retire(&self.work_dir, &job.stage_id, job_id, &mut job.process);
        }
    }
}

/// Fail every queued job with `detail`: no runner can start it, and its
/// waiter must not report it pending forever. Returns the records it failed.
pub fn fail_queued(work_dir: &Path, detail: &str) -> Result<Vec<JobRecord>> {
    let mut failed = Vec::new();
    for record in queued_records(work_dir)? {
        let (stage_id, job_id) = (record.stage_id.as_str(), record.id.as_str());
        match compare_and_set(work_dir, stage_id, job_id, JobState::Queued, |r| {
            end_record(r, JobState::Failed, Some(detail.to_string()));
        }) {
            Ok(Cas::Applied(record)) => failed.push(record),
            Ok(Cas::Refused(_)) => {}
            Err(error) => warn_job(job_id, "could not fail a queued host job", &error),
        }
    }
    Ok(failed)
}

/// Promote waiting jobs, then collect queued gate and test records, oldest first.
fn queued_records(work_dir: &Path) -> Result<Vec<JobRecord>> {
    let mut queued = Vec::new();
    for stage_id in store::stage_ids(work_dir)? {
        if let Err(error) = super::pending::promote(work_dir, &stage_id) {
            warn_job(&stage_id, "could not promote a waiting host job", &error);
        }
        match store::load_current(work_dir, &stage_id) {
            Ok(Some(record)) if record.state == JobState::Queued => queued.push(record),
            Ok(_) => {}
            Err(error) => warn_job(&stage_id, "could not read a stage's host job", &error),
        }
    }
    match test_jobs::queued(work_dir) {
        Ok(records) => queued.extend(records),
        Err(error) => warn_job("-", "could not list queued test jobs", &error),
    }
    queued.sort_by_key(|record| record.queued_at);
    Ok(queued)
}

/// `current_exe` of a binary replaced on disk under the running process (a
/// reinstall) reads `<path> (deleted)` on Linux; the binary now at `<path>`
/// is the one to spawn.
pub(crate) fn installed_binary(exe: PathBuf) -> PathBuf {
    exe.to_str()
        .and_then(|path| path.strip_suffix(" (deleted)"))
        .map(PathBuf::from)
        .filter(|path| path.exists())
        .unwrap_or(exe)
}

/// A budget from the persisted stage. The runner uses `budget_for_job` for
/// completion, since that child executes postconditions from the active plan.
pub fn job_deadline_secs(stage: &Stage) -> u64 {
    crate::verify::budget::stage_command_secs(stage)
        .saturating_add(crate::orchestrator::monitor::stall_line::COMPLETION_MARGIN_SECS)
}

/// Read the budget and its policy identity as one stable input. The child
/// checks that identity before it reads any executable verification inputs.
pub(super) fn budget_for_job(record: &JobRecord, work_dir: &Path) -> Result<(Duration, String)> {
    let stage = crate::fs::stage_store::load_stage(&record.stage_id, work_dir)?;
    let before = crate::handoff::completion::policy::effective_policy_hash(&stage, work_dir)?;
    let secs = match record.kind {
        JobKind::Complete | JobKind::VerdictComplete | JobKind::Check => {
            let definition = crate::plan::load_stage_definition_from_plan(&stage.id, work_dir)?;
            crate::verify::budget::stage_command_secs_with_plan(
                &stage,
                definition.as_ref(),
                matches!(record.kind, JobKind::Complete | JobKind::VerdictComplete),
            )
            .saturating_add(crate::orchestrator::monitor::stall_line::COMPLETION_MARGIN_SECS)
        }
        JobKind::Freeze => job_deadline_secs(&stage),
        JobKind::Test => test_jobs::deadline_secs(work_dir, record)?,
    };
    let after = crate::handoff::completion::policy::effective_policy_hash(&stage, work_dir)?;
    ensure!(
        before == after,
        "verification policy changed while calculating its budget"
    );
    Ok((Duration::from_secs(secs), after))
}

/// Why a running job must end now, if it must.
fn overrun(work_dir: &Path, job_id: &str, job: &RunningJob) -> Option<String> {
    let elapsed = job.started.elapsed();
    if elapsed > job.deadline {
        let waited = match slot_wait::load_slot_wait(work_dir, job.kind, &job.stage_id, job_id) {
            Ok(Some(wait)) => wait.total(Utc::now()),
            Ok(None) => Duration::ZERO,
            Err(error) => {
                warn_job(job_id, "could not read a host job's slot wait", &error);
                Duration::ZERO
            }
        };
        if elapsed > job.deadline.saturating_add(waited) {
            return Some(format!(
                "{DEADLINE_DETAIL} {} s passed",
                job.deadline.as_secs()
            ));
        }
    }
    let logged = job.log.metadata().map_or(0, |metadata| metadata.len());
    (logged > CHILD_LOG_MAX_BYTES).then(|| "child output exceeded 4 MiB".to_string())
}

fn warn_job(id: &str, message: &str, error: &anyhow::Error) {
    tracing::warn!(id = %id, error = %format!("{error:#}"), "{message}");
}
