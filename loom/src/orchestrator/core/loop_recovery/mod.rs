mod completion_failure;
mod no_progress;
mod park;
mod resume;

#[cfg(test)]
mod park_disposition_tests;
#[cfg(test)]
mod park_no_progress_tests;
#[cfg(test)]
mod park_tests;

use std::path::Path;

use anyhow::Result;
use chrono::Utc;

use crate::fs::session_files::load_session_exact;
use crate::models::session::{SessionExitReason, SessionType};
use crate::models::stage::StageStatus;
use crate::native_worker::index::{stage_disposition, stage_units, NativeDisposition};
use crate::native_worker::model::{Ownership, Phase};
use crate::orchestrator::core::orchestrator::PendingPark;
use crate::orchestrator::core::Orchestrator;
use crate::orchestrator::monitor::MonitorEvent;
use crate::subagent_lifecycle::claude_running::{claude_start_running, unpaired_start_bound};
use crate::subagent_lifecycle::store::{replay, ChildDisposition};

use super::{clear_status_line, event_targets_current_session, requeue_after_handoff};

pub(super) use park::{
    exhausted_reason, never_worked_reason, not_logged_in_reason, review_headline, with_pane_notes,
};

impl Orchestrator {
    pub(super) fn handle_loop_recovery_event(&mut self, event: MonitorEvent) -> Result<()> {
        match event {
            MonitorEvent::StageWaitingForInput {
                stage_id,
                session_id,
            } => {
                clear_status_line();
                if let Some(sid) = session_id {
                    eprintln!("Stage '{stage_id}' (session '{sid}') is waiting for user input");
                } else {
                    eprintln!("Stage '{stage_id}' is waiting for user input");
                }
                Ok(())
            }
            MonitorEvent::StageResumedExecution { stage_id } => {
                clear_status_line();
                eprintln!("Stage '{stage_id}' resumed execution after user input");
                Ok(())
            }
            MonitorEvent::CompletionPending {
                stage_id,
                session_id,
                fingerprint,
                repeat_count,
            } => {
                self.on_completion_blocker(&stage_id, &session_id, &fingerprint, repeat_count, None)
            }
            MonitorEvent::CompletionBlocked {
                stage_id,
                session_id,
                fingerprint,
                repeat_count,
                escalation,
            } => self.on_completion_blocker(
                &stage_id,
                &session_id,
                &fingerprint,
                repeat_count,
                Some(escalation),
            ),
            _ => unreachable!("non-recovery event sent to recovery dispatcher"),
        }
    }

    pub(super) fn finish_handoff_and_requeue(
        &mut self,
        stage_id: &str,
        session_id: &str,
        cause: &str,
        reason: SessionExitReason,
    ) -> Result<()> {
        let pending = self.pending_parks.get(stage_id);
        if let Some(park) = pending.filter(|park| park.session_id == session_id) {
            let park = park.clone();
            return self.finish_handoff_and_park(
                stage_id,
                session_id,
                park.review_reason,
                park.reason,
            );
        }
        let survivors = self.take_down_stage_agents(stage_id, session_id, reason)?;
        if !survivors.is_empty() {
            warn_survivors(stage_id, cause, &survivors);
            return Ok(());
        }

        let mut still_current = false;
        self.update_stage(stage_id, |stage| {
            if !event_targets_current_session(stage, session_id)
                || stage.status != StageStatus::NeedsHandoff
            {
                return Ok(());
            }
            still_current = true;
            requeue_after_handoff(stage)
        })?;
        if !still_current {
            return Ok(());
        }
        self.graph.mark_queued(stage_id)?;
        eprintln!("Stage '{stage_id}' re-queued for continuation after {cause}");
        Ok(())
    }

    /// Take down the agents of a stage `begin_handoff` latched, then park it in
    /// `NeedsHumanReview` with `review_reason` for an operator.
    ///
    /// Parked only once every agent is confirmed gone: approving the review
    /// re-queues the stage, which must not admit a second writer. The session
    /// is released so the approval finds no live worker to refuse on. The
    /// status reason is the short constant because it is logged at ERROR. The
    /// review reason carries agent-controlled pane lines and is stored only in
    /// the stage record: the transition announcement prints and notifies the
    /// reason's one-line [`review_headline`], which stops before the pane text.
    ///
    /// The park stays in `pending_parks` until it is applied, so the handoff
    /// retry of a deferred one parks the stage and never requeues it.
    pub(super) fn finish_handoff_and_park(
        &mut self,
        stage_id: &str,
        session_id: &str,
        review_reason: String,
        reason: SessionExitReason,
    ) -> Result<()> {
        let park = PendingPark {
            session_id: session_id.to_string(),
            review_reason: review_reason.clone(),
            reason,
        };
        self.pending_parks.insert(stage_id.to_string(), park);
        let _admission =
            crate::fs::stage_admission::lock_for_daemon(&self.config.work_dir, stage_id)?;
        let mut survivors = self.take_down_stage_agents(stage_id, session_id, reason)?;
        survivors.extend(self.take_down_writer(stage_id, reason)?);
        if !survivors.is_empty() {
            warn_survivors(stage_id, "a stall park", &survivors);
            return Ok(());
        }

        let mut parked = false;
        self.update_stage(stage_id, |stage| {
            if !event_targets_current_session(stage, session_id)
                || stage.status != StageStatus::NeedsHandoff
            {
                return Ok(());
            }
            parked = true;
            stage.force_status_with_reason(StageStatus::NeedsHumanReview, "stall park");
            stage.replace_review_reason(review_reason);
            stage.release_session();
            Ok(())
        })?;
        self.pending_parks.remove(stage_id);
        if !parked {
            return Ok(());
        }
        self.graph
            .mark_status(stage_id, StageStatus::NeedsHumanReview)?;
        eprintln!("Stage '{stage_id}' parked for human review");
        Ok(())
    }
}

/// Why a stage stays in `NeedsHandoff`: an agent outlived its kill.
fn warn_survivors(stage_id: &str, cause: &str, survivors: &[String]) {
    eprintln!(
        "Stage '{stage_id}' stays in NeedsHandoff after {cause}: session(s) {} are still \
         alive after the kill attempt, so re-queueing would put a second agent in the \
         same worktree. Take them down with \
         'loom stage reset {stage_id} --kill-session'.",
        survivors.join(", ")
    );
}

/// The children of `session_id` in `stage_id`: native workers
/// ([`native_workers_hold`]) and the session's journaled subagents hold its
/// lead, and a Claude subagent start with no stop yet counts while it is recent.
fn session_child_disposition(
    work_dir: &Path,
    stage_id: &str,
    session_id: &str,
) -> ChildDisposition {
    let native = match native_workers_hold(work_dir, stage_id, session_id) {
        Ok(held) => held,
        Err(reason) => return ChildDisposition::Unknown(reason),
    };
    let index = match replay(work_dir) {
        Ok(index) => index,
        Err(error) => return ChildDisposition::Unknown(error.to_string()),
    };
    match index.session_child_disposition(stage_id, session_id) {
        ChildDisposition::NoChildren
            if native
                || claude_start_running(
                    &index,
                    work_dir,
                    stage_id,
                    session_id,
                    Utc::now(),
                    unpaired_start_bound(work_dir, stage_id),
                ) =>
        {
            ChildDisposition::Active
        }
        journal => journal,
    }
}

/// Whether a native worker holds `session_id`'s lead, or why that cannot be
/// told. A contract writer runs beside the stage session, so only the workers it
/// started hold it; every worker of the stage, a predecessor's included, holds
/// any other session.
fn native_workers_hold(work_dir: &Path, stage_id: &str, session_id: &str) -> Result<bool, String> {
    let writer = load_session_exact(work_dir, session_id)
        .ok()
        .flatten()
        .is_some_and(|session| session.session_type == SessionType::Contract);
    if !writer {
        return match stage_disposition(work_dir, stage_id) {
            NativeDisposition::None => Ok(false),
            NativeDisposition::Active(_) => Ok(true),
            NativeDisposition::Unverified(reason) => Err(reason),
        };
    }
    let mut held = false;
    for unit in stage_units(work_dir, stage_id) {
        // A record that cannot be read may be the writer's own.
        let unit = unit.map_err(|error| format!("stage {stage_id}: {error}"))?;
        if unit.manifest.owner_session_id != session_id {
            continue;
        }
        if unit.ownership == Ownership::Unverified {
            let id = &unit.manifest.invocation_id;
            return Err(format!("native worker {id}: ownership unverified"));
        }
        held |= unit.phase != Phase::Terminal || unit.ownership == Ownership::Held;
    }
    Ok(held)
}
