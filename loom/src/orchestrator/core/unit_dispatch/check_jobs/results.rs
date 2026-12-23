//! Reads the finished jobs of a check run and judges each command.

use anyhow::Result;

use super::{unsubmitted, CheckPass};
use crate::host_verify::runner::DAEMON_STOPPED;
use crate::host_verify::test_jobs::{TestResult, TestState};
use crate::models::stage::AcceptanceCriterion;
use crate::testrun::RunOutcome;
use crate::units::attempt::{
    self, CheckRun, CommandResult, MAX_EXCERPT_BYTES, MAX_LOST_RUNS, MAX_RECORD_BYTES,
};
use crate::units::decide::checks::{
    adapter_read, attributable, passes, rerun_command, rerun_read, AdapterRead, JobOutcome,
    RerunRead, Span,
};
use crate::units::queue::QueueEntry;

/// Why loom itself stopped a job: its command is submitted again and nothing
/// is counted. A job cancelled with any other reason could not run at all.
const STOPPED_REASONS: [&str; 5] = [
    // `NO_SESSION` of host_verify/test_jobs/drain.rs.
    "the stage has no live session",
    // `TAKEN_DOWN` of orchestrator/core/event_handler/takedown_jobs.rs.
    "stage agents taken down",
    // `RESTART_DETAIL` of host_verify/signals.rs.
    "daemon restarted during the run",
    // `STAGE_ENDED` of orchestrator/core/completion_handler.rs.
    "the stage completed",
    DAEMON_STOPPED,
];

impl CheckPass<'_> {
    /// Judges the command's job when it has ended.
    pub(super) fn read_job(
        &mut self,
        entry: &QueueEntry,
        run: &mut CheckRun,
        index: usize,
        others: &[Span],
    ) -> Result<()> {
        let command = &mut run.commands[index];
        let (Some(job_id), None) = (command.job_id.clone(), &command.result) else {
            return Ok(());
        };
        let loaded = self
            .ports
            .load_test(self.work_dir, &self.stage.id, &job_id)?;
        match loaded {
            // Never submitted, or pruned.
            None => command.job_id = None,
            Some(result) => match result.state {
                TestState::Queued | TestState::Running => return Ok(()),
                TestState::Exited | TestState::TimedOut => {
                    let job = self.outcome(entry, &job_id, result);
                    self.judge(&entry.check[index], run, index, &job, others);
                }
                TestState::Refused => {
                    let reason = result.reason.unwrap_or_else(|| "refused".to_string());
                    note_refused(run, index, reason);
                }
                TestState::Cancelled => note_cancelled(run, index, result.reason),
            },
        }
        self.outstanding = self.outstanding.saturating_sub(1);
        Ok(())
    }

    fn outcome(&mut self, entry: &QueueEntry, job_id: &str, result: TestResult) -> JobOutcome {
        let (ports, work_dir, stage_id) = (self.ports, self.work_dir, self.stage.id.as_str());
        let limit = MAX_RECORD_BYTES as usize;
        let log = ports.test_log_tail(work_dir, stage_id, job_id, &result, limit);
        let output = log.unwrap_or_else(|error| {
            self.warn_once(
                &entry.id,
                format!("cannot read a check job's log: {error:#}"),
            );
            result.output
        });
        let streams = ports.test_streams(work_dir, stage_id, job_id);
        let streams = streams.unwrap_or_else(|error| {
            self.warn_once(
                &entry.id,
                format!("cannot read a check job's streams: {error:#}"),
            );
            None
        });
        JobOutcome {
            exit_code: result.exit_code,
            timed_out: result.state == TestState::TimedOut,
            output,
            streams,
            started_at: result.started_at,
            finished_at: result.finished_at,
        }
    }

    fn judge(
        &self,
        criterion: &AcceptanceCriterion,
        run: &mut CheckRun,
        index: usize,
        job: &JobOutcome,
        others: &[Span],
    ) {
        let first = !run.confirming;
        let command = &mut run.commands[index];
        let passed = match &command.rerun {
            None => self.whole_passed(criterion, job),
            Some(rerun) => match rerun_read(rerun, &self.cwd, job) {
                RerunRead::Passed => true,
                RerunRead::Failed => false,
                // It says nothing of the unit: the whole command runs instead.
                RerunRead::Unproven => {
                    *command = unsubmitted();
                    return;
                }
            },
        };
        if passed {
            command.result = Some(CommandResult::Passed);
            return;
        }
        command.result = Some(CommandResult::Failed {
            attributable: !run.contract_writer_seen && attributable(job, others, self.now),
            output_tail: attempt::tail(&job.output, MAX_EXCERPT_BYTES),
        });
        if first {
            command.rerun = rerun_command(criterion, &self.cwd, job);
        }
    }

    /// A runner that selected no test exits 0 and proves nothing, unless the
    /// criterion expects another exit code and so judges the run by itself.
    fn whole_passed(&self, criterion: &AcceptanceCriterion, job: &JobOutcome) -> bool {
        let expects_failure = matches!(criterion,
            AcceptanceCriterion::Extended(check) if check.exit_code.unwrap_or(0) != 0);
        passes(criterion, job)
            && (expects_failure
                || adapter_read(criterion.command(), &self.cwd, job)
                    != AdapterRead::Classified(RunOutcome::NotSelected))
    }
}

/// A command loom refuses for good. On a first run that is no failure (DP4). A
/// refused rerun cannot confirm the failure already seen, so the run ends
/// Undecided: the unit is neither passed nor charged.
pub(super) fn note_refused(run: &mut CheckRun, index: usize, reason: String) {
    if run.confirming {
        run.lost_runs = MAX_LOST_RUNS;
        let first = run.first_failure.take().unwrap_or_default();
        run.first_failure = Some(format!("{first}\nthe rerun was refused: {reason}"));
    }
    run.commands[index].result = Some(CommandResult::Refused { reason });
}

/// A job that ended without a result of its command.
fn note_cancelled(run: &mut CheckRun, index: usize, reason: Option<String>) {
    run.commands[index].job_id = None;
    let reason = reason.unwrap_or_else(|| "its job was cancelled without a reason".to_string());
    if STOPPED_REASONS.contains(&reason.as_str()) {
        return;
    }
    run.lost_runs = run.lost_runs.saturating_add(1);
    if run.lost_runs >= MAX_LOST_RUNS {
        run.first_failure = Some(reason);
    }
}
