//! One stage's pass before placement (common.md DP2): holds and owns, starts,
//! throttle marks, ends, checks and reviews, in one write of the queue.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};

use super::ports::UnitPorts;
use super::{check_jobs, review_pass, UnitTickState};
use crate::fs::stage_admission;
use crate::git::worktree::stage_worktree_path;
use crate::models::stage::units::UnitSpec;
use crate::models::stage::{Implementer, Stage};
use crate::native_worker::model::{CancelRequest, NativeUnitState};
use crate::units::attempt;
use crate::units::bind::ClaudeEnd;
use crate::units::decide::{fill, ready, reviews};
use crate::units::queue::{
    self, QueueEntry, StartRefusal, UnitKind, UnitQueue, UnitState, Verdict,
};
use crate::units::throttle::ThrottleSignal;

mod marks;
mod settle;

/// How a refusal starts that an unreadable unit-claims record caused.
const CLAIMS_UNREAD: &str = "the unit-claims record cannot be read: ";

/// What one stage's pass tells the placement and the admission state.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct StagePassReport {
    /// Every lagging signal read on this pass.
    pub(super) signals: Vec<ThrottleSignal>,
    /// For each attempt whose worker returned on this pass (success, own
    /// failure or throttle; not lost, not a daemon stop): its provider and start.
    pub(super) ended: Vec<(Implementer, Option<DateTime<Utc>>)>,
    /// The unit-claims record could not be read: which units it holds is unknown,
    /// so nothing of this stage is placed on this tick.
    pub(super) holds_unread: bool,
}

/// One executing daemon-run stage, everything before placement (DP2), in
/// one `queue::update` under the stage admission lock.
pub(super) fn stage_pass(
    ports: &dyn UnitPorts,
    state: &mut UnitTickState,
    work_dir: &Path,
    repo_root: &Path,
    stage: &Stage,
    session_id: &str,
    now: DateTime<Utc>,
) -> Result<StagePassReport> {
    // Lock order: stage admission, then queue. Reset and retry drop the queue under this lock.
    let _admission = stage_admission::lock_for_daemon(work_dir, &stage.id)
        .with_context(|| format!("passing over the units of stage '{}'", stage.id))?;
    // A reset that ran since the caller looked leaves no queue; `update` would create an empty one.
    if queue::load(work_dir, &stage.id)?.is_none() {
        return Ok(StagePassReport::default());
    }
    let mut pass = Pass {
        ports,
        work_dir,
        repo_root,
        worktree: stage_worktree_path(stage, repo_root)?,
        stage,
        session_id,
        now,
        state,
        report: StagePassReport::default(),
        passed: Vec::new(),
        writer_ended: false,
    };
    let claims = pass.read_claims();
    let saved = queue::update(work_dir, &stage.id, |queue| {
        pass.run(queue, &claims);
        Ok(())
    });
    let Pass { state, report, .. } = pass;
    if saved.is_err() {
        // The caller never sees this report: its transcript signals are read again next tick.
        state.claude_offsets.retain(|(id, _), _| *id != stage.id);
    }
    saved.map(|()| report)
}

/// Logs `message` the first time `key` is seen.
pub(super) fn warn_once(warned: &mut HashSet<String>, key: String, message: &str) {
    if warned.insert(key) {
        tracing::warn!("{message}");
    }
}

/// The brief of an entry that waits again: its attempt brief, or the unit's own
/// brief when that one cannot be written (DP7).
pub(super) fn next_brief(
    work_dir: &Path,
    worktree: &Path,
    stage_id: &str,
    entry: &mut QueueEntry,
    warned: &mut HashSet<String>,
) {
    entry.brief = match attempt::write_attempt_brief(work_dir, worktree, stage_id, entry) {
        Ok(path) => path.display().to_string(),
        Err(error) => {
            warn_once(
                warned,
                format!("{stage_id}/{}/attempt-brief-{}", entry.id, entry.attempt),
                &format!(
                    "stage '{stage_id}': attempt {} of unit '{}' starts from the unit's own brief, its attempt brief cannot be written: {error:#}",
                    entry.attempt, entry.id
                ),
            );
            entry.plan_brief.clone()
        }
    };
}

/// The unit-claims record as one tick reads it: the held ids and the units
/// with their owns from the repository root, or why each cannot be read.
struct Claims {
    held: Result<HashSet<String>, String>,
    units: Result<Vec<UnitSpec>, String>,
}

impl Claims {
    fn error(&self) -> Option<&str> {
        let held = self.held.as_ref().err();
        held.or(self.units.as_ref().err()).map(String::as_str)
    }
}

/// A native invocation's state and its cancel request; None when its record is gone.
type NativeRead = Option<(NativeUnitState, Option<CancelRequest>)>;

/// One pass over one stage. No error of one entry leaves it: an error out of
/// `queue::update` would discard every change of the pass, on every tick.
struct Pass<'a> {
    ports: &'a dyn UnitPorts,
    work_dir: &'a Path,
    repo_root: &'a Path,
    worktree: PathBuf,
    stage: &'a Stage,
    session_id: &'a str,
    now: DateTime<Utc>,
    state: &'a mut UnitTickState,
    report: StagePassReport,
    /// Writer entries that passed on this tick.
    passed: Vec<String>,
    /// A writer entry's worker ended on this tick, so the tree may have changed.
    writer_ended: bool,
}

impl Pass<'_> {
    /// The order matters: a start is bound before its end is read, a mark is read
    /// before the end it explains is sorted, and an end is settled before its check
    /// is driven; a failed check queues no review.
    fn run(&mut self, queue: &mut UnitQueue, claims: &Claims) {
        self.apply_claims(queue, claims);
        let claude_ends = self.bind(queue);
        self.claude_marks(queue, &claude_ends);
        let native = self.read_native(queue);
        self.native_marks(queue, &native);
        for (unit_id, end) in claude_ends {
            self.settle_claude(queue, &unit_id, &end);
        }
        self.settle_native(queue, native);
        self.list_stray(queue);
        self.drive_checks(queue);
        review_pass::queue_reviews(
            self.ports,
            &mut self.state.warned,
            self.work_dir,
            self.stage,
            queue,
            &self.passed,
        );
        ready::note_drained(queue, self.now);
    }

    fn warn(&mut self, key: &str, message: &str) {
        let key = format!("{}/{key}", self.stage.id);
        let message = format!("stage '{}': {message}", self.stage.id);
        warn_once(&mut self.state.warned, key, &message);
    }

    fn read_claims(&mut self) -> Claims {
        let held = self.ports.held_units(self.work_dir, &self.stage.id);
        let units = self.ports.effective_units(self.work_dir, self.stage);
        let claims = Claims {
            held: held.map_err(|error| format!("{error:#}")),
            units: units
                .map(|units| fill::rooted(units, self.stage.working_dir.as_deref()))
                .map_err(|error| format!("{error:#}")),
        };
        if let Some(error) = claims.error() {
            self.report.holds_unread = true;
            self.warn("claims", &format!("{CLAIMS_UNREAD}{error}"));
        }
        claims
    }

    fn apply_claims(&mut self, queue: &mut UnitQueue, claims: &Claims) {
        if let Ok(held) = &claims.held {
            ready::apply_held(queue, held);
        }
        if let Ok(units) = &claims.units {
            ready::apply_owns(queue, units);
        }
        let error = claims.error();
        for entry in &mut queue.units {
            let planned = matches!(entry.kind, UnitKind::Implement | UnitKind::Lead);
            match error {
                Some(error) if planned && entry.state == UnitState::Waiting && !entry.held => {
                    refuse(entry, self.now, format!("{CLAIMS_UNREAD}{error}"));
                }
                None if is_claims_refusal(entry) => entry.refused = None,
                _ => {}
            }
        }
    }

    /// Binds the starts and gives the ends the binding read.
    fn bind(&mut self, queue: &mut UnitQueue) -> Vec<(String, ClaudeEnd)> {
        let bound = self.ports.bind_starts(
            self.work_dir,
            &self.stage.id,
            self.session_id,
            queue,
            self.now,
        );
        let report = bound.unwrap_or_else(|error| {
            self.warn("bind", &format!("cannot bind Claude starts: {error:#}"));
            Default::default()
        });
        self.ports.apply_report(queue, &report);
        for unit_id in &report.give_backs {
            if let Err(error) = self.ports.give_back(self.work_dir, &self.stage.id, unit_id) {
                self.warn(
                    &format!("{unit_id}/give-back"),
                    &format!("cannot give back the token of unit '{unit_id}': {error:#}"),
                );
            }
        }
        for agent_id in &report.unread_rows {
            self.warn(
                &format!("unread-row/{agent_id}"),
                &format!(
                    "the start of agent '{agent_id}' names no admitted unit or cannot be read"
                ),
            );
        }
        report.ended
    }

    /// Lists the changed paths no unit owns, when a writer's worker ended (DP6).
    fn list_stray(&mut self, queue: &UnitQueue) {
        if !self.writer_ended {
            return;
        }
        let saved = self
            .ports
            .changed_paths(self.work_dir, self.stage)
            .and_then(|changed| {
                let stray = reviews::stray_paths(queue, &changed);
                attempt::save_stray(self.work_dir, &self.stage.id, &stray)
            });
        if let Err(error) = saved {
            self.warn("stray", &format!("cannot list the stray paths: {error:#}"));
        }
    }

    fn drive_checks(&mut self, queue: &mut UnitQueue) {
        let open = |entry: &QueueEntry| {
            matches!(
                entry.verdict,
                Some(Verdict::Checking | Verdict::Unconfirmed)
            )
        };
        if !queue.units.iter().any(open) {
            return;
        }
        let settled = check_jobs::drive_checks(
            self.ports,
            &mut self.state.warned,
            self.work_dir,
            self.stage,
            self.repo_root,
            queue,
            self.now,
        );
        match settled {
            Ok(ids) => self.passed.extend(ids.into_iter().filter(|id| {
                queue.units.iter().any(|entry| {
                    entry.id == *id && entry.is_writer() && entry.verdict == Some(Verdict::Passed)
                })
            })),
            Err(error) => self.warn("checks", &format!("cannot drive the checks: {error:#}")),
        }
    }
}

fn started(queue: &UnitQueue) -> impl Iterator<Item = &QueueEntry> {
    let entries = queue.units.iter();
    entries.filter(|entry| entry.state == UnitState::Started)
}

/// Sets why the entry stands still; `since` stays that of a standing refusal.
pub(super) fn refuse(entry: &mut QueueEntry, now: DateTime<Utc>, text: String) {
    let since = entry
        .refused
        .as_ref()
        .map_or(now, |standing| standing.since);
    entry.refused = Some(StartRefusal { since, text });
}

fn is_claims_refusal(entry: &QueueEntry) -> bool {
    let refused = entry.refused.as_ref();
    refused.is_some_and(|refusal| refusal.text.starts_with(CLAIMS_UNREAD))
}

#[cfg(test)]
#[path = "stage_pass_tests.rs"]
pub(super) mod tests;
