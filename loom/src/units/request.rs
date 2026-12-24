use std::path::{Path, PathBuf};

use anyhow::{bail, Context};
use chrono::Utc;

use crate::models::stage::{units::Lane, AcceptanceCriterion, Stage};
use crate::native_worker::admission::read_worktree_brief;

use super::attempt::write_fix_brief;
use super::decide::fill::set_lane;
use super::efforts::LaneEfforts;
use super::queue::{self, QueueEntry, UnitKind, UnitState, Verdict};
use crate::fs::work_dir::load_lane_efforts;

/// Most `--check` commands one fix request carries.
pub const MAX_FIX_CHECKS: usize = 8;
/// Longest `--check` command, in bytes.
pub const MAX_FIX_CHECK_BYTES: usize = 1024;

/// A relayed `loom subagents start`: the stage session asks for a fix unit
/// (common.md NL4, DP12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FixRequest {
    /// The fix unit's id (`crate::units::queue::is_unit_id`).
    pub unit_id: String,
    /// The absolute brief path the session named; read under the stage
    /// worktree through `native_worker::admission::read_worktree_brief`.
    pub brief_path: PathBuf,
    /// sha256 of the brief as the session's command read it.
    pub brief_sha256: String,
    /// The session marked the fix mechanical: it starts on `haiku`.
    pub mechanical: bool,
    /// Commands that confirm the fix (DP4), in the order given.
    pub check: Vec<String>,
}

/// Why `check` cannot be a fix request's commands, or None. Real in the
/// skeleton. At most `MAX_FIX_CHECKS` commands; each one line (no `\n`,
/// `\r` or NUL), not blank after trimming, at most `MAX_FIX_CHECK_BYTES`.
/// The texts: "at most 8 --check commands may be given" and
/// "--check must be one line of 1 to 1024 bytes" (numbers from the constants).
/// The CLI, the relay payload decoder, the relay guard and `request_unit`
/// all call it, so the rule has one home.
pub fn check_refusal<S: AsRef<str>>(check: &[S]) -> Option<String> {
    if check.len() > MAX_FIX_CHECKS {
        return Some(format!(
            "at most {MAX_FIX_CHECKS} --check commands may be given"
        ));
    }
    for command in check {
        let command = command.as_ref();
        if command.len() > MAX_FIX_CHECK_BYTES
            || command.contains(['\n', '\r', '\0'])
            || command.trim().is_empty()
        {
            return Some(format!(
                "--check must be one line of 1 to {MAX_FIX_CHECK_BYTES} bytes"
            ));
        }
    }
    None
}

/// Adds a `fix` entry for `request` to the stage's queue. Called by the
/// inbox drain (`orchestrator/core/inbox_drain/worker_control.rs`) with the
/// stage admission lock held, after it checked that `session_id` owns the
/// stage and the stage is Executing. `Ok` is the id of the queued entry;
/// `Err` is the refusal the session reads.
pub fn request_unit(
    work_dir: &Path,
    stage: &Stage,
    _session_id: &str,
    request: &FixRequest,
) -> Result<String, String> {
    let stage_id = &stage.id;
    let unit_id = &request.unit_id;
    if !queue::is_unit_id(unit_id) {
        return Err(format!(
            "unit id '{unit_id}' must match ^[a-z0-9][a-z0-9-]*$ and be at most 64 bytes"
        ));
    }
    if let Some(reason) = check_refusal(&request.check) {
        return Err(reason);
    }
    if queue::load(work_dir, stage_id)
        .map_err(|error| format!("{error:#}"))?
        .is_none()
    {
        return Err(format!(
            "stage '{stage_id}' does not run its workers from a unit queue; spawn the fix worker yourself"
        ));
    }
    let (_, bytes) =
        read_worktree_brief(work_dir, stage, &request.brief_path, &request.brief_sha256)?;
    queue::update(work_dir, stage_id, |queue| {
        let existing = queue.units.iter_mut().find(|entry| &entry.id == unit_id);
        let attempt = match existing.as_deref() {
            Some(entry) => takeover_attempt(stage_id, entry)?,
            None => 1,
        };
        let brief = write_fix_brief(work_dir, stage_id, unit_id, &bytes)?;
        let efforts = load_lane_efforts(work_dir);
        let mut fix = fix_entry(request, brief.display().to_string(), attempt, &efforts);
        if let Some(entry) = existing {
            fix.owns = std::mem::take(&mut entry.owns);
            fix.after = std::mem::take(&mut entry.after);
            fix.attempts = std::mem::take(&mut entry.attempts);
            *entry = fix;
        } else {
            queue.units.push(fix);
        }
        queue.drained_at = None;
        Ok(())
    })
    .map_err(|error| format!("{error:#}"))?;

    Ok(unit_id.clone())
}

fn takeover_attempt(stage_id: &str, entry: &QueueEntry) -> anyhow::Result<u32> {
    let QueueEntry {
        id, kind, state, ..
    } = entry;
    if !entry.is_writer() {
        bail!("'{id}' is a review; the daemon queues reviews, and after the queue has drained this session spawns them itself");
    }
    let stuck = *state == UnitState::Waiting && entry.expired_refusal(Utc::now()).is_some();
    if !matches!(entry.verdict, Some(Verdict::Exhausted | Verdict::Undecided)) && !stuck {
        bail!("unit '{id}' is already queued in stage '{stage_id}' ({kind:?}, {state:?}); only a unit that is exhausted, undecided or cannot start may be taken over");
    }
    entry
        .attempt
        .checked_add(1)
        .context("unit attempt overflow")
}

fn fix_entry(
    request: &FixRequest,
    brief: String,
    attempt: u32,
    efforts: &LaneEfforts,
) -> QueueEntry {
    let lane = if request.mechanical {
        Lane::Haiku
    } else {
        Lane::Sonnet
    };
    let mut entry = QueueEntry {
        id: request.unit_id.clone(),
        kind: UnitKind::Fix,
        lane,
        agent_type: None,
        model: None,
        effort: None,
        brief: brief.clone(),
        plan_brief: brief,
        after: Vec::new(),
        owns: Vec::new(),
        check: request
            .check
            .iter()
            .cloned()
            .map(AcceptanceCriterion::Simple)
            .collect(),
        scope: None,
        mechanical: request.mechanical,
        open_design: false,
        attempt,
        same_rung_requeues: 0,
        state: UnitState::Waiting,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict: None,
        attempts: Vec::new(),
    };
    set_lane(&mut entry, lane, efforts);
    entry
}

#[cfg(test)]
#[path = "request_check_tests.rs"]
mod check_tests;

#[cfg(test)]
#[path = "request_tests.rs"]
mod tests;
