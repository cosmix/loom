//! The check of a unit whose worker returned (common.md DP4, DP5, DP9): its
//! commands run as host test jobs, a failure is run again when nothing else
//! writes the tree, and the result becomes the entry's verdict. The check run
//! file holds the job ids, so a daemon restart runs nothing twice.

mod results;
mod verdict;

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{ensure, Result};
use chrono::{DateTime, Utc};

use super::ports::{SubmitAnswer, UnitPorts};
use crate::git::worktree::stage_worktree_path;
use crate::host_verify::new_job_id;
use crate::host_verify::test_jobs::TestRequest;
use crate::models::stage::{AcceptanceCriterion, Implementer, Stage};
use crate::units::attempt::{
    self, CheckCommand, CheckRun, CommandResult, MAX_LOST_RUNS, MAX_VOID_CONFIRMATIONS,
};
use crate::units::decide::checks::{run_verdict, to_submit, RunVerdict, Span, MAX_STAGE_TEST_JOBS};
use crate::units::queue::{QueueEntry, UnitQueue, UnitState, Verdict};
use crate::verify::criteria::DEFAULT_COMMAND_TIMEOUT;

/// DP4 for one stage: submits, reads and judges the check jobs of every
/// entry with verdict Checking or Unconfirmed. Called inside the closure of
/// `stage_pass`. Returns the ids of entries whose check reached a final verdict.
pub(super) fn drive_checks(
    ports: &dyn UnitPorts,
    warned: &mut HashSet<String>,
    work_dir: &Path,
    stage: &Stage,
    repo_root: &Path,
    queue: &mut UnitQueue,
    now: DateTime<Utc>,
) -> Result<Vec<String>> {
    let worktree = stage_worktree_path(stage, repo_root)?;
    let dir = PathBuf::from(stage.working_dir.as_deref().unwrap_or("."));
    let mut pass = CheckPass {
        ports,
        warned,
        work_dir,
        stage,
        cwd: worktree.join(&dir),
        worktree,
        dir,
        contract_writer: ports.contract_writer_out(work_dir, stage),
        now,
        outstanding: 0,
        full: false,
    };
    let open: Vec<usize> = (0..queue.units.len())
        .filter(|&index| is_open(&queue.units[index]))
        .collect();
    pass.outstanding = open
        .iter()
        .map(|&index| pass.jobs_out(&queue.units[index]))
        .sum();
    let mut finished = Vec::new();
    for index in open {
        if let Err(error) = pass.drive_one(queue, index) {
            pass.warn_once(
                &queue.units[index].id,
                format!("its check waits for the next tick: {error:#}"),
            );
        }
        let entry = &queue.units[index];
        if entry.state == UnitState::Ended && !is_open(entry) {
            finished.push(entry.id.clone());
        }
    }
    Ok(finished)
}

/// The entry's check has no final verdict yet.
fn is_open(entry: &QueueEntry) -> bool {
    entry.state == UnitState::Ended
        && matches!(
            entry.verdict,
            Some(Verdict::Checking | Verdict::Unconfirmed)
        )
}

struct CheckPass<'a> {
    ports: &'a dyn UnitPorts,
    warned: &'a mut HashSet<String>,
    work_dir: &'a Path,
    stage: &'a Stage,
    worktree: PathBuf,
    /// The stage's working directory, relative to the worktree.
    dir: PathBuf,
    /// `dir` inside the worktree: where every check runs.
    cwd: PathBuf,
    contract_writer: bool,
    now: DateTime<Utc>,
    /// Jobs submitted and without a result, over the open entries.
    outstanding: usize,
    /// The test lane answered that it takes no more on this pass.
    full: bool,
}

impl CheckPass<'_> {
    fn warn_once(&mut self, unit_id: &str, text: String) {
        if self
            .warned
            .insert(format!("check:{}/{unit_id}:{text}", self.stage.id))
        {
            tracing::warn!(stage = %self.stage.id, unit = %unit_id, "{text}");
        }
    }

    fn room(&self) -> usize {
        if self.full {
            return 0;
        }
        MAX_STAGE_TEST_JOBS.saturating_sub(self.outstanding)
    }

    fn load_run(&self, entry: &QueueEntry) -> Result<Option<CheckRun>> {
        attempt::load_check_run(self.work_dir, &self.stage.id, &entry.id, entry.attempt)
    }

    fn save_run(&self, run: &CheckRun) -> Result<()> {
        attempt::save_check_run(self.work_dir, &self.stage.id, run)
    }

    /// An unreadable record counts none: `drive_one` reports it.
    fn jobs_out(&self, entry: &QueueEntry) -> usize {
        let run = self.load_run(entry).ok().flatten();
        let commands = run.map_or_else(Vec::new, |run| run.commands);
        commands
            .iter()
            .filter(|command| job_is_out(command))
            .count()
    }

    /// One entry's pass. The queue changes last, after every record of the
    /// step is on disk, so an error leaves the entry as it was.
    fn drive_one(&mut self, queue: &mut UnitQueue, index: usize) -> Result<()> {
        let entry = &queue.units[index];
        let stored = self.load_run(entry)?;
        let mut run = stored.clone().unwrap_or_else(|| self.new_run(entry));
        ensure!(
            run.commands.len() == entry.check.len(),
            "its check run holds {} commands, its check {}",
            run.commands.len(),
            entry.check.len()
        );
        let others = self.other_writers(queue, index);
        let quiet = others.iter().all(|(_, end)| end.is_some());
        // Sampled on every tick: it may be gone when the rerun's result is judged.
        if run.confirming && self.contract_writer && run.commands.iter().any(job_is_out) {
            run.contract_writer_seen = true;
        }
        for command in 0..run.commands.len() {
            self.read_job(entry, &mut run, command, &others)?;
        }
        if run.lost_runs < MAX_LOST_RUNS {
            if quiet && entry.verdict == Some(Verdict::Unconfirmed) {
                start_confirmation(&mut run);
            }
            // A rerun started beside another writer would be void.
            if quiet || !run.confirming {
                self.submit(entry, &mut run)?;
            }
        }
        if stored.as_ref() != Some(&run) {
            self.save_run(&run)?;
        }
        self.conclude(queue, index, run)
    }

    fn new_run(&self, entry: &QueueEntry) -> CheckRun {
        CheckRun {
            unit_id: entry.id.clone(),
            attempt: entry.attempt,
            commands: vec![unsubmitted(); entry.check.len()],
            confirming: false,
            void_confirmations: 0,
            first_failure: None,
            worker_ended_at: self.now,
            lost_runs: 0,
            contract_writer_seen: false,
        }
    }

    /// When each other writer of the tree wrote; an open end is a writer that
    /// is out now. A writer is out until its worker ends, and not while its own
    /// check runs.
    fn other_writers(&mut self, queue: &UnitQueue, index: usize) -> Vec<Span> {
        let mut spans: Vec<Span> = Vec::new();
        if self.contract_writer {
            spans.push((DateTime::<Utc>::MIN_UTC, None));
        }
        let others = queue.units.iter().enumerate();
        for (_, other) in others.filter(|(at, other)| *at != index && other.is_writer()) {
            let past = other.attempts.iter();
            spans.extend(
                past.filter_map(|record| Some((record.started_at?, Some(record.ended_at)))),
            );
            spans.extend(self.current_span(other));
        }
        spans
    }

    fn current_span(&mut self, other: &QueueEntry) -> Option<Span> {
        match other.state {
            UnitState::Waiting => None,
            UnitState::Started => Some((other.started_at.unwrap_or(self.now), None)),
            // Its worker may have started before the queue said so.
            UnitState::Admitted if other.lane.provider() != Implementer::Claude => {
                Some((other.started_at.unwrap_or(self.now), None))
            }
            UnitState::Admitted => {
                match self
                    .ports
                    .claimed_at(self.work_dir, &self.stage.id, &other.id)
                {
                    Ok(claimed) => claimed.map(|at| (at, None)),
                    // Unknown is out: no unit is charged beside a possible writer.
                    Err(error) => {
                        self.warn_once(&other.id, format!("cannot read its claim: {error:#}"));
                        Some((DateTime::<Utc>::MIN_UTC, None))
                    }
                }
            }
            // A final verdict has an attempt record.
            UnitState::Ended if is_open(other) => {
                let run = self.load_run(other).ok().flatten();
                let ended = run.map_or(self.now, |run| run.worker_ended_at);
                Some((other.started_at?, Some(ended)))
            }
            UnitState::Ended => None,
        }
    }

    /// Each id is on disk before its job exists: a daemon that stops between
    /// the two leaves an id with no job, which `read_job` clears.
    fn submit(&mut self, entry: &QueueEntry, run: &mut CheckRun) -> Result<()> {
        for index in to_submit(run, self.room()) {
            // A refused rerun has ended the run.
            if self.room() == 0 || run.lost_runs >= MAX_LOST_RUNS {
                break;
            }
            let job_id = new_job_id();
            run.commands[index].job_id = Some(job_id.clone());
            self.save_run(run)?;
            let request = self.request(entry, &run.commands[index], &entry.check[index]);
            match self.ports.submit_test(self.work_dir, &job_id, request) {
                Ok(SubmitAnswer::Queued) => self.outstanding += 1,
                Ok(SubmitAnswer::Full) => {
                    run.commands[index].job_id = None;
                    self.full = true;
                }
                Ok(SubmitAnswer::Refused(reason)) => {
                    self.warn_once(&entry.id, format!("a check command is refused: {reason}"));
                    run.commands[index].job_id = None;
                    results::note_refused(run, index, reason);
                }
                // The job may exist: the next tick finds it or submits again.
                Err(error) => {
                    self.outstanding += 1;
                    self.warn_once(
                        &entry.id,
                        format!("cannot submit a check command: {error:#}"),
                    );
                }
            }
        }
        Ok(())
    }

    fn request(
        &self,
        entry: &QueueEntry,
        command: &CheckCommand,
        criterion: &AcceptanceCriterion,
    ) -> TestRequest {
        let (timeout, exclusive) = match criterion {
            AcceptanceCriterion::Simple(_) => (DEFAULT_COMMAND_TIMEOUT, false),
            AcceptanceCriterion::Extended(check) => {
                (check.timeout(DEFAULT_COMMAND_TIMEOUT), check.exclusive)
            }
        };
        let rerun = command.rerun.as_ref().map(|rerun| rerun.command.as_str());
        TestRequest {
            stage_id: self.stage.id.clone(),
            command: rerun.unwrap_or(criterion.command()).to_string(),
            dir: self.dir.clone(),
            timeout_secs: timeout.as_secs(),
            tag: Some(format!("unit {} attempt {}", entry.id, entry.attempt)),
            exclusive,
        }
    }
}

fn job_is_out(command: &CheckCommand) -> bool {
    command.job_id.is_some() && command.result.is_none()
}

/// A command with no job, no result and no rerun by name.
fn unsubmitted() -> CheckCommand {
    CheckCommand {
        job_id: None,
        result: None,
        rerun: None,
    }
}

/// Clears each failed command for its rerun (DP4).
fn start_confirmation(run: &mut CheckRun) {
    if run.confirming
        || run.void_confirmations >= MAX_VOID_CONFIRMATIONS
        || run_verdict(run) != RunVerdict::Unconfirmed
    {
        return;
    }
    for command in &mut run.commands {
        if let Some(CommandResult::Failed { output_tail, .. }) = &command.result {
            run.first_failure.get_or_insert_with(|| output_tail.clone());
            command.job_id = None;
            command.result = None;
        }
    }
    run.confirming = true;
    run.contract_writer_seen = false;
}

#[cfg(test)]
#[path = "check_jobs_tests.rs"]
mod tests;
