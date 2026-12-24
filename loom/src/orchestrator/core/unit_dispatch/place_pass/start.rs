//! Carries out a placement for one stage: the queue records each start before
//! its token or its native worker exists, so a crash leaves a start the next
//! tick finishes and never a worker the queue does not know (DP2).

use std::collections::HashSet;
use std::os::fd::OwnedFd;

use anyhow::{Context, Result};

use super::super::ports::NativeStart;
use super::super::warn_text;
use super::record::{record, refused, running, unfinished, Decision, Start};
use super::{RefusedShifts, Tick};
use crate::fs::stage_admission::lock_for_daemon;
use crate::fs::stage_store::load_stage;
use crate::fs::work_dir::load_lane_efforts;
use crate::git::worktree::stage_worktree_path;
use crate::models::stage::{Implementer, Stage, StageStatus};
use crate::native_worker::admission::AdmissionOutcome;
use crate::units::attempt;
use crate::units::queue::{self, QueueEntry, UnitQueue, UnitState};
use crate::units::token::{self, ClaimToken};
use crate::units::waits::{self, ShiftReason, WaitReason};

/// What carrying out a start came to.
struct Done {
    recorded: QueueEntry,
    after: QueueEntry,
    /// Set when this tick started it: the provider it left, and why.
    started: Option<(Implementer, Option<ShiftReason>)>,
    /// The native provider a shifted start was refused on.
    refused_onto: Option<Implementer>,
}

impl Tick<'_> {
    /// Writes one stage's decisions and starts what they admit.
    pub(super) fn apply(
        &self,
        stage_id: &str,
        session_id: &str,
        decisions: Vec<(String, Decision)>,
        refused_shifts: &mut RefusedShifts,
        warned: &mut HashSet<String>,
    ) {
        if decisions.is_empty() {
            return;
        }
        let Some((_lock, stage)) = self.lock_stage(stage_id, session_id, warned) else {
            return;
        };
        let efforts = load_lane_efforts(self.work_dir).with_plan(&stage.unit_record.units);
        let recorded = queue::update(self.work_dir, stage_id, |queue| {
            Ok(record(queue, decisions, self.now, &efforts))
        });
        match recorded {
            Ok(starts) => {
                let done: Vec<Done> = starts
                    .into_iter()
                    .map(|start| self.start(&stage, session_id, start, warned))
                    .collect();
                note_shifts(refused_shifts, stage_id, &done);
                self.save_starts(stage_id, done, warned);
            }
            Err(error) => warn_text(
                warned,
                format!("stage '{stage_id}': its placement cannot be saved: {error:#}"),
            ),
        }
    }

    /// Finishes the starts the queue records and nothing carried out: a crash
    /// after the save, a token that could not be written, a token lost.
    pub(super) fn finish_starts(
        &self,
        stage_id: &str,
        session_id: &str,
        queue: &UnitQueue,
        refused_shifts: &mut RefusedShifts,
        warned: &mut HashSet<String>,
    ) {
        let admitted = queue.units.iter();
        let admitted: Vec<&QueueEntry> = admitted
            .filter(|entry| entry.state == UnitState::Admitted)
            .collect();
        if admitted.is_empty() {
            return;
        }
        let Some((_lock, stage)) = self.lock_stage(stage_id, session_id, warned) else {
            return;
        };
        let tokens = self.offered_or_claimed(stage_id);
        let mut done = Vec::new();
        for entry in admitted {
            match self.already_started(stage_id, entry, &tokens) {
                // Its figures went with the tick that started it.
                Ok(Some(after)) => done.push(Done {
                    recorded: entry.clone(),
                    after: QueueEntry {
                        ready_since: None,
                        ..after
                    },
                    started: None,
                    refused_onto: None,
                }),
                Ok(None) => done.push(self.start(&stage, session_id, unfinished(entry), warned)),
                Err(text) => warn_text(
                    warned,
                    format!(
                        "stage '{stage_id}': cannot tell whether unit '{}' started, {text}",
                        entry.id
                    ),
                ),
            }
        }
        note_shifts(refused_shifts, stage_id, &done);
        self.save_starts(stage_id, done, warned);
    }

    /// The stage under its admission lock; None when the lock is busy or the
    /// session it was listed with no longer executes it.
    fn lock_stage(
        &self,
        stage_id: &str,
        session_id: &str,
        warned: &mut HashSet<String>,
    ) -> Option<(OwnedFd, Stage)> {
        let locked = lock_for_daemon(self.work_dir, stage_id)
            .and_then(|lock| Ok((lock, load_stage(stage_id, self.work_dir)?)));
        match locked {
            Ok((lock, stage)) => {
                let current = stage.status == StageStatus::Executing
                    && stage.session.as_deref() == Some(session_id);
                current.then_some((lock, stage))
            }
            Err(error) => {
                let text = format!("stage '{stage_id}': nothing is placed this tick: {error:#}");
                warn_text(warned, text);
                None
            }
        }
    }

    /// The unit and attempt of every token of the stage. `admitted` is read
    /// first: a claim between the two reads moves a token from the first list
    /// to the second, and the other order would miss it.
    fn offered_or_claimed(&self, stage_id: &str) -> Result<HashSet<(String, u32)>> {
        let mut tokens = token::admitted(self.work_dir, stage_id)?;
        tokens.extend(token::claimed(self.work_dir, stage_id)?);
        let tokens = tokens.into_iter();
        Ok(tokens.map(|token| (token.unit_id, token.attempt)).collect())
    }

    /// The entry as its start left it; None when the start was not carried out.
    fn already_started(
        &self,
        stage_id: &str,
        entry: &QueueEntry,
        tokens: &Result<HashSet<(String, u32)>>,
    ) -> Result<Option<QueueEntry>, String> {
        if entry.lane.provider() != Implementer::Claude {
            let found = self.running_since(stage_id, entry);
            return found.map_err(|error| format!("its worker: {error:#}"));
        }
        let tokens = tokens.as_ref();
        let tokens = tokens.map_err(|error| format!("its token: {error:#}"))?;
        let known = tokens.contains(&(entry.id.clone(), entry.attempt));
        Ok(known.then(|| entry.clone()))
    }

    /// The entry with the invocation created since its start was decided.
    fn running_since(&self, stage_id: &str, entry: &QueueEntry) -> Result<Option<QueueEntry>> {
        let since = entry.started_at.unwrap_or(self.now);
        let found = self
            .ports
            .native_since(self.work_dir, stage_id, &entry.id, since)?;
        Ok(found.map(|invocation_id| running(entry, invocation_id)))
    }

    fn start(
        &self,
        stage: &Stage,
        session_id: &str,
        start: Start,
        warned: &mut HashSet<String>,
    ) -> Done {
        let Start {
            entry,
            before,
            shift,
        } = start;
        let left = before.lane.provider();
        let provider = entry.lane.provider();
        // An error says whether the entry stays `Admitted` or waits again.
        let result = if provider == Implementer::Claude {
            self.offer_token(&stage.id, &entry)
                .map_err(|error| (true, format!("{error:#}")))
        } else {
            self.start_native(stage, session_id, &entry)
        };
        match result {
            Ok(after) => Done {
                recorded: entry,
                after,
                started: Some((left, shift)),
                refused_onto: None,
            },
            Err((stays, text)) => {
                let message = format!(
                    "stage '{}': unit '{}' cannot start: {text}",
                    stage.id, entry.id
                );
                warn_text(warned, message);
                let after = match stays {
                    true => entry.clone(),
                    false => refused(before, text, self.now),
                };
                Done {
                    recorded: entry,
                    after,
                    started: None,
                    refused_onto: (shift.is_some() && !stays).then_some(provider),
                }
            }
        }
    }

    /// Starts the entry's native worker. A start that errs after its record was
    /// created leaves a live invocation, which the entry takes: it must not
    /// start elsewhere beside it. The error's flag is set when that cannot be
    /// looked up: the entry then stays `Admitted` and `finish_starts` asks again.
    fn start_native(
        &self,
        stage: &Stage,
        session_id: &str,
        entry: &QueueEntry,
    ) -> Result<QueueEntry, (bool, String)> {
        let text = match self.admit_native(stage, session_id, entry) {
            Ok(after) => return Ok(after),
            Err(text) => text,
        };
        match self.running_since(&stage.id, entry) {
            Ok(Some(found)) => Ok(QueueEntry {
                ready_since: None,
                ..found
            }),
            Ok(None) => Err((false, text)),
            Err(error) => {
                let text = format!("{text}; whether its worker started cannot be read: {error:#}");
                Err((true, text))
            }
        }
    }

    /// Offers the entry to the stage session.
    fn offer_token(&self, stage_id: &str, entry: &QueueEntry) -> Result<QueueEntry> {
        let agent_type = entry.agent_type.clone();
        let claim = ClaimToken {
            unit_id: entry.id.clone(),
            attempt: entry.attempt,
            kind: entry.kind,
            agent_type: agent_type.context("the entry names no agent type")?,
            model: entry.model.clone(),
            effort: entry.effort.clone(),
            prompt_head: token::prompt_head(stage_id, &entry.id, entry.attempt, &entry.brief),
            scope: entry.scope.clone(),
            admitted_at: self.now,
        };
        token::write(self.work_dir, stage_id, &claim).context("writing its token")?;
        Ok(QueueEntry {
            ready_since: None,
            ..entry.clone()
        })
    }

    /// Starts the entry's native worker; the error is the refusal's text.
    fn admit_native(
        &self,
        stage: &Stage,
        session_id: &str,
        entry: &QueueEntry,
    ) -> Result<QueueEntry, String> {
        let (brief, shown_brief_path) = stage_worktree_path(stage, self.repo_root)
            .and_then(|worktree| attempt::start_brief(self.work_dir, &worktree, entry))
            .map_err(|error| format!("its brief cannot be read: {error:#}"))?;
        let (Some(model), Some(effort)) = (entry.model.clone(), entry.effort.clone()) else {
            return Err("the entry names no model or no effort".to_string());
        };
        let unit = NativeStart {
            unit_id: entry.id.clone(),
            provider: entry.lane.provider(),
            model,
            effort,
            brief,
            shown_brief_path,
            owner_session_id: session_id.to_string(),
        };
        let (AdmissionOutcome::Admitted { invocation_id }
        | AdmissionOutcome::AlreadyAdmitted { invocation_id }) =
            self.ports.admit_unit(self.work_dir, stage, &unit)?;
        Ok(QueueEntry {
            ready_since: None,
            ..running(entry, invocation_id)
        })
    }

    /// Writes what the starts came to, then counts their waits and shifts: a
    /// crash in between loses a figure and never counts one twice.
    fn save_starts(&self, stage_id: &str, done: Vec<Done>, warned: &mut HashSet<String>) {
        if done.iter().any(|done| done.after != done.recorded) {
            let saved = queue::update(self.work_dir, stage_id, |queue| {
                for done in &done {
                    let started = queue.units.iter_mut().find(|entry| {
                        entry.id == done.recorded.id && entry.state == UnitState::Admitted
                    });
                    if let Some(entry) = started {
                        *entry = done.after.clone();
                    }
                }
                Ok(())
            });
            if let Err(error) = saved {
                let text = format!("stage '{stage_id}': its starts cannot be saved: {error:#}");
                return warn_text(warned, text);
            }
        }
        for done in &done {
            if let Err(error) = self.note_figures(stage_id, done) {
                warn_text(
                    warned,
                    format!("the waits file cannot be written: {error:#}"),
                );
            }
        }
    }

    /// DP8 and AD3: the wait and the shift of an entry this tick started.
    fn note_figures(&self, stage_id: &str, done: &Done) -> Result<()> {
        let Some((left, shift)) = done.started else {
            return Ok(());
        };
        if let Some(reason) = shift {
            waits::note_shift(self.work_dir, self.plan_id, left, reason)?;
        }
        let Some(since) = done.recorded.ready_since else {
            return Ok(());
        };
        let provider = done.after.lane.provider();
        let key = (stage_id.to_string(), done.after.id.clone());
        let reason = match self.previous.get(&key) {
            Some((reason, _)) => *reason,
            None if self.admission.of(provider).ceiling.is_some() => WaitReason::Ceiling,
            None => WaitReason::WorkingLimit,
        };
        let secs = u64::try_from((self.now - since).num_seconds()).unwrap_or(0);
        waits::note_worker_wait(self.work_dir, self.plan_id, provider, reason, secs)
    }
}

/// Keeps the providers a shifted start was refused on, until the unit starts.
fn note_shifts(refused_shifts: &mut RefusedShifts, stage_id: &str, done: &[Done]) {
    for done in done {
        let key = (stage_id.to_string(), done.recorded.id.clone());
        if done.started.is_some() || done.after.state == UnitState::Started {
            refused_shifts.remove(&key);
        } else if let Some(provider) = done.refused_onto {
            let refused = refused_shifts.entry(key).or_default();
            if !refused.contains(&provider) {
                refused.push(provider);
            }
        }
    }
}
