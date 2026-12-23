//! Ended workers of one stage's pass (common.md DP3, DP5).

use std::collections::HashMap;

use super::{next_brief, refuse, NativeRead, Pass};
use crate::native_worker::model::{Ownership, Phase};
use crate::native_worker::subagent_probe;
use crate::units::attempt::{self, CheckCommand, CheckRun, Evidence};
use crate::units::bind::ClaudeEnd;
use crate::units::decide::ends::{self, Settled, WorkerEnd};
use crate::units::queue::{AttemptEnd, QueueEntry, UnitQueue, UnitState, Worker};
use crate::utils::text::single_line;

impl Pass<'_> {
    pub(super) fn settle_claude(&mut self, queue: &mut UnitQueue, unit_id: &str, end: &ClaudeEnd) {
        let ended = queue.units.iter_mut().find(|entry| {
            let native = matches!(entry.worker, Some(Worker::Native { .. }));
            entry.id == unit_id && entry.state == UnitState::Started && !native
        });
        if let Some(entry) = ended {
            let end = ends::claude_end(end, self.throttled(entry));
            self.settle(entry, end);
        }
    }

    /// A lagging signal of the entry's Claude worker, at or after its start (TH6).
    fn throttled(&self, entry: &QueueEntry) -> bool {
        // An unbound worker has no known transcript, so it carries no mark.
        let Some(Worker::Claude { agent_id }) = &entry.worker else {
            return false;
        };
        let key = (self.stage.id.clone(), agent_id.clone());
        let mark = self.state.claude_marks.get(&key);
        mark.is_some_and(|at| entry.started_at.is_none_or(|start| *at >= start))
    }

    /// `native` holds every started native entry whose record could be read.
    pub(super) fn settle_native(
        &mut self,
        queue: &mut UnitQueue,
        mut native: HashMap<String, NativeRead>,
    ) {
        for entry in &mut queue.units {
            let Some(read) = native.remove(&entry.id) else {
                continue;
            };
            let Some(end) = self.native_end(entry, &read) else {
                continue;
            };
            entry.refused = None;
            subagent_probe::audit_unit(self.work_dir, &self.stage.id, &entry.id);
            self.settle(entry, end);
        }
    }

    /// How the entry's native worker ended; None while it runs, or while its
    /// processes may still write: nothing of the unit goes on before their release.
    fn native_end(&self, entry: &mut QueueEntry, read: &NativeRead) -> Option<WorkerEnd> {
        let Some((unit, cancel)) = read else {
            let text = "its native record is gone".to_string();
            return Some(WorkerEnd::Requeue(AttemptEnd::Lost, text));
        };
        let end = ends::native_end(unit, cancel.as_ref(), entry.started_at);
        if end.is_none() && unit.phase == Phase::Terminal && unit.ownership == Ownership::Unverified
        {
            let (stage, invocation) = (&self.stage.id, &unit.manifest.invocation_id);
            let text = format!(
                "its worker {invocation} ended and its processes are not proven stopped; the operator proves and releases them with loom subagents release --stage {stage} --invocation {invocation}"
            );
            refuse(entry, self.now, text);
        }
        end
    }

    /// DP3 for one ended worker, and what its answer asks for.
    fn settle(&mut self, entry: &mut QueueEntry, end: WorkerEnd) {
        if ends::returned(&end) {
            let provider = entry.lane.provider();
            self.report.ended.push((provider, entry.started_at));
        }
        self.writer_ended |= entry.is_writer();
        let to_check = end == WorkerEnd::Succeeded && entry.is_writer() && !entry.check.is_empty();
        let evidence = if to_check {
            None
        } else {
            self.save_evidence(entry, &end)
        };
        match ends::settle(entry, end, evidence.clone(), self.now) {
            Settled::ToCheck => self.save_check_run(entry),
            Settled::Requeued => self.brief_again(entry),
            Settled::OwnFailure(_) => {
                let escalation = ends::escalation(entry, None);
                ends::escalate(entry, escalation, evidence, self.now);
                self.brief_again(entry);
            }
            Settled::Passed if entry.is_writer() => self.passed.push(entry.id.clone()),
            Settled::Passed => {}
        }
    }

    /// A writer that waits again reads its earlier attempts; a review entry keeps its brief.
    fn brief_again(&mut self, entry: &mut QueueEntry) {
        if entry.is_writer() && entry.state == UnitState::Waiting {
            let warned = &mut self.state.warned;
            next_brief(self.work_dir, &self.worktree, &self.stage.id, entry, warned);
        }
    }

    fn save_evidence(&mut self, entry: &QueueEntry, end: &WorkerEnd) -> Option<String> {
        let (kind, text) = match end {
            WorkerEnd::Succeeded => (AttemptEnd::Passed, "its worker returned with success"),
            WorkerEnd::Requeue(kind, text) => (*kind, text.as_str()),
            WorkerEnd::OwnFailure(text) => (AttemptEnd::OwnFailure, text.as_str()),
        };
        let own_failure = kind == AttemptEnd::OwnFailure;
        let evidence = Evidence {
            attempt: entry.attempt,
            lane: entry.lane.as_str().to_string(),
            end: kind,
            summary: single_line(text),
            report_tail: self.ports.report_tail(
                self.work_dir,
                &self.stage.id,
                self.session_id,
                entry,
            ),
            output_tail: own_failure.then(|| attempt::tail(text, attempt::MAX_EXCERPT_BYTES)),
        };
        match attempt::save_evidence(self.work_dir, &self.stage.id, &entry.id, &evidence) {
            Ok(path) => Some(path),
            Err(error) => {
                self.warn(
                    &format!("{}/evidence-{}", entry.id, entry.attempt),
                    &format!(
                        "cannot keep the evidence of attempt {} of unit '{}': {error:#}",
                        entry.attempt, entry.id
                    ),
                );
                None
            }
        }
    }

    /// The record `drive_checks` works from; it creates one when this write fails.
    /// A record the attempt already has stays: it holds the job ids and the
    /// worker's end of a tick whose queue write was lost.
    fn save_check_run(&mut self, entry: &QueueEntry) {
        let (stage_id, attempt) = (&self.stage.id, entry.attempt);
        let stored = attempt::load_check_run(self.work_dir, stage_id, &entry.id, attempt);
        // An unreadable one may hold job ids too: `drive_checks` reports it.
        if !matches!(stored, Ok(None)) {
            return;
        }
        let command = CheckCommand {
            job_id: None,
            result: None,
            rerun: None,
        };
        let run = CheckRun {
            unit_id: entry.id.clone(),
            attempt: entry.attempt,
            commands: vec![command; entry.check.len()],
            confirming: false,
            void_confirmations: 0,
            first_failure: None,
            worker_ended_at: self.now,
            lost_runs: 0,
            contract_writer_seen: false,
        };
        if let Err(error) = attempt::save_check_run(self.work_dir, &self.stage.id, &run) {
            self.warn(
                &format!("{}/check-run-{}", entry.id, entry.attempt),
                &format!("cannot save the check of unit '{}': {error:#}", entry.id),
            );
        }
    }
}
