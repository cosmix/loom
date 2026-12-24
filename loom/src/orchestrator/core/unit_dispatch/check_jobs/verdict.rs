//! Gives an entry the verdict of its check run (common.md DP4, DP5, DP9).

use anyhow::{Error, Result};

use super::super::stage_pass::{next_brief, refuse};
use super::CheckPass;
use crate::fs::work_dir::load_lane_efforts;
use crate::units::attempt::{
    self, CheckRun, CommandResult, Evidence, MAX_LOST_RUNS, MAX_VOID_CONFIRMATIONS,
};
use crate::units::decide::checks::{conflicting_unit, run_verdict, RunVerdict};
use crate::units::decide::ends::{escalate, escalation};
use crate::units::queue::{AttemptEnd, AttemptRecord, QueueEntry, UnitQueue, UnitState, Verdict};

impl CheckPass<'_> {
    /// Turns the check run into the entry's verdict.
    pub(super) fn conclude(
        &mut self,
        queue: &mut UnitQueue,
        index: usize,
        mut run: CheckRun,
    ) -> Result<()> {
        let verdict = if run.lost_runs >= MAX_LOST_RUNS {
            Verdict::Undecided
        } else {
            match run_verdict(&run) {
                RunVerdict::Pending => Verdict::Checking,
                RunVerdict::Passed => return self.pass_unit(&mut queue.units[index], &run),
                RunVerdict::OwnFailure(output) => {
                    return self.charge(queue, index, &run, output);
                }
                RunVerdict::Unconfirmed => {
                    if run.confirming {
                        // Clearing the mark counts a void rerun once.
                        run.void_confirmations = run.void_confirmations.saturating_add(1);
                        run.confirming = false;
                        run.contract_writer_seen = false;
                        self.save_run(&run)?;
                    }
                    if run.void_confirmations >= MAX_VOID_CONFIRMATIONS {
                        Verdict::Undecided
                    } else {
                        Verdict::Unconfirmed
                    }
                }
            }
        };
        if verdict == Verdict::Undecided {
            return self.leave_undecided(&mut queue.units[index], &run);
        }
        queue.units[index].verdict = Some(verdict);
        Ok(())
    }

    /// A check run that cannot be read holds its entry: the refusal stands on
    /// it, and past the grace the entry is undecided, so the watch reports it
    /// and a fix request can take it over. Its worker is taken to have ended
    /// when the refusal began.
    pub(super) fn hold_unreadable(&mut self, entry: &mut QueueEntry, error: &Error) -> Result<()> {
        let text = format!("its check run cannot be read: {error:#}");
        self.warn_once(&entry.id, text.clone());
        refuse(entry, self.now, text.clone());
        if entry.expired_refusal(self.now).is_none() {
            return Ok(());
        }
        let since = entry.refused.as_ref().map_or(self.now, |held| held.since);
        let mut run = CheckRun::new(entry, since);
        run.first_failure = Some(text);
        self.leave_undecided(entry, &run)
    }

    /// The record keeps the attempt's writing span, which a fix that takes the
    /// entry over would otherwise lose: `other_writers`, the attempt brief and
    /// the family record read it.
    fn leave_undecided(&self, entry: &mut QueueEntry, run: &CheckRun) -> Result<()> {
        let summary = "its check is undecided".to_string();
        let kept = run.first_failure.clone();
        let evidence = self.evidence(entry, AttemptEnd::Lost, summary, kept)?;
        record_attempt(entry, run, AttemptEnd::Lost, evidence);
        entry.verdict = Some(Verdict::Undecided);
        Ok(())
    }

    fn pass_unit(&self, entry: &mut QueueEntry, run: &CheckRun) -> Result<()> {
        let mut summary = "check passed".to_string();
        for command in &run.commands {
            if let Some(CommandResult::Refused { reason }) = &command.result {
                summary.push_str(&format!("; a command was refused: {reason}"));
            }
        }
        let evidence = self.evidence(entry, AttemptEnd::Passed, summary, None)?;
        record_attempt(entry, run, AttemptEnd::Passed, evidence);
        entry.verdict = Some(Verdict::Passed);
        Ok(())
    }

    /// DP5 and DP9: the failure is the unit's own.
    fn charge(
        &mut self,
        queue: &mut UnitQueue,
        index: usize,
        run: &CheckRun,
        output: String,
    ) -> Result<()> {
        let working_dir = self.stage.working_dir.as_deref();
        let conflict = conflicting_unit(&output, &queue.units[index].id, queue, working_dir);
        let mut summary = "its check failed".to_string();
        if let Some((other, owns)) = &conflict {
            let owns = owns.join(", ");
            summary.push_str(&format!(" and names files of unit {other}: {owns}"));
        }
        let entry = &mut queue.units[index];
        let evidence = self.evidence(entry, AttemptEnd::OwnFailure, summary, Some(output))?;
        let next = escalation(entry, conflict);
        let efforts = load_lane_efforts(self.work_dir);
        escalate(entry, next, Some(evidence), run.worker_ended_at, &efforts);
        if entry.state == UnitState::Waiting {
            next_brief(
                self.work_dir,
                &self.worktree,
                &self.stage.id,
                entry,
                self.warned,
            );
        }
        Ok(())
    }

    fn evidence(
        &self,
        entry: &QueueEntry,
        end: AttemptEnd,
        summary: String,
        output_tail: Option<String>,
    ) -> Result<String> {
        let (stage_id, session) = (&self.stage.id, self.stage.session.as_deref());
        let evidence = Evidence {
            attempt: entry.attempt,
            lane: entry.lane.as_str().to_string(),
            end,
            summary,
            report_tail: self.ports.report_tail(
                self.work_dir,
                stage_id,
                session.unwrap_or_default(),
                entry,
            ),
            output_tail,
        };
        attempt::save_evidence(self.work_dir, stage_id, &entry.id, &evidence)
    }
}

/// The attempt whose check this run is, as it ended with its worker.
fn record_attempt(entry: &mut QueueEntry, run: &CheckRun, end: AttemptEnd, evidence: String) {
    entry.attempts.push(AttemptRecord {
        attempt: entry.attempt,
        lane: entry.lane.as_str().to_string(),
        started_at: entry.started_at,
        ended_at: run.worker_ended_at,
        end,
        evidence: Some(evidence),
    });
}
