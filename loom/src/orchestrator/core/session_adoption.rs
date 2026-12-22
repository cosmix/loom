//! Live-session adoption at stage spawn time, and the graph resync for a
//! stage the executor must not start.
//!
//! Adoption walks only a `Queued` stage to `Executing`, and escalates to
//! `Blocked` on a tracked-incumbent conflict rather than picking a session.

use anyhow::Result;
use chrono::Utc;

use crate::models::failure::FailureType;
use crate::models::session::Session;
use crate::models::stage::{Stage, StageStatus};
use crate::orchestrator::coherence::{live_contract_writers, live_stage_sessions};
use crate::orchestrator::scheduling_report::BlockReason;
use crate::orchestrator::session_registry::{identityless_record_is_dead, Admission};

use super::companion::{needs_contract_writer, track_contract_session};
use super::stage_block::StageBlock;
use super::Orchestrator;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AdoptionResult {
    Adopted,
    Absent,
    Unknown,
}

impl Orchestrator {
    /// Bring the graph node of a stage the executor was handed as `Queued`
    /// in line with a stage file that says otherwise.
    ///
    /// The file is the authority: a stage whose file has moved on (to a
    /// dispute, a review, a handoff, a failure) since the last sync was put
    /// there on purpose, and starting it would walk it back out of that
    /// status — adoption re-linking a live agent, or a spawn putting a second
    /// one in the worktree. Resyncing the node takes it out of
    /// `ready_stages`, so the executor stops being handed it.
    pub(super) fn sync_unstartable_node(&mut self, stage_id: &str, status: &StageStatus) {
        let synced = match status {
            StageStatus::Executing => self.graph.mark_executing(stage_id),
            StageStatus::Completed => self.graph.mark_completed(stage_id).map(|_| ()),
            // A synchronisation, not a transition: `mark_status` would warn
            // that most of these are unreachable from `Queued`.
            other => self.graph.force_status(stage_id, other.clone()),
        };
        if let Err(error) = synced {
            tracing::warn!(
                stage_id = %stage_id,
                disk_status = %status,
                %error,
                "Failed to sync the graph node of a stage whose file is not startable"
            );
        }
    }

    /// Refuse to spawn a second agent over one that is still alive. A daemon
    /// crash can leave a stage `Executing` with a session that is
    /// unreachable (e.g. an orphaned tmux server) but still running; if the
    /// stage is later requeued (`loom stage reset`, or any other path that
    /// walks it back to `Queued`), scheduling it again here would spawn a
    /// duplicate agent into the same worktree alongside the first. Adopt the
    /// live session instead of spawning a duplicate.
    ///
    /// Adoption walks only a `Queued` stage to `Executing`; the executor calls
    /// this only for one (see `start_stage`), and the walk refuses any other
    /// status under the stage lock.
    ///
    /// Each kind is adopted into its own slot. The worker slot takes only
    /// sessions of the stage's WORKER kind (`Stage` for a standard stage,
    /// `Knowledge` for a knowledge stage): an adjudication session carries the
    /// stage's own `stage_id` and is not the agent doing the work. The live
    /// contract writer of an unfrozen stage goes to the writer slot first. It
    /// is no worker: with a writer alone the answer is `Absent`, the stage
    /// stays `Queued`, and the caller launches the stage session beside it.
    ///
    /// Unknown inventory defers this spawn attempt without stopping the daemon.
    pub(super) fn adopt_live_session_if_present(
        &mut self,
        stage_id: &str,
    ) -> Result<AdoptionResult> {
        let stage = self.load_stage(stage_id)?;
        let work_dir = &self.config.work_dir;
        let inventory = live_contract_writers(work_dir, &stage)
            .and_then(|writers| Ok((writers, live_stage_sessions(work_dir, &stage)?)));
        let (writers, workers) = match inventory {
            Ok(live) => live,
            Err(error) => {
                tracing::warn!(stage_id = %stage_id, %error,
                    "Session ownership is uncertain; deferring stage spawn");
                let detail = format!("session ownership is uncertain: {error:#}");
                self.spawn_blocks.insert(
                    stage_id.to_string(),
                    BlockReason::OwnershipUncertain { detail },
                );
                return Ok(AdoptionResult::Unknown);
            }
        };
        if !self.adopt_live_writer(&stage, writers) {
            return Ok(AdoptionResult::Adopted);
        }
        Ok(self.adopt_live_worker(stage_id, workers))
    }

    /// Link the newest of `workers`, the live sessions of the stage's worker
    /// kind, to the stage and track it.
    fn adopt_live_worker(&mut self, stage_id: &str, workers: Vec<Session>) -> AdoptionResult {
        let Some(newest) = workers.into_iter().max_by_key(|s| s.created_at) else {
            return AdoptionResult::Absent;
        };

        // Check the incumbent BEFORE mutating anything: a different session
        // already tracked in memory for this stage means two agents may be
        // live for the same worktree, which is for an operator to resolve,
        // not for adoption to silently pick a side.
        let already_tracked = match self.active_sessions.get(stage_id) {
            Some(existing) if existing.id != newest.id => {
                self.escalate_adoption_conflict(stage_id, &newest.id, &existing.id.clone());
                return AdoptionResult::Adopted;
            }
            Some(_) => true,
            None => false,
        };

        let session_id = newest.id.clone();
        if !self.link_adopted_session_to_stage(stage_id, &session_id) {
            return AdoptionResult::Adopted;
        }
        if !already_tracked && !self.insert_active_session(stage_id, newest) {
            tracing::error!(
                stage_id = %stage_id,
                session_id = %session_id,
                "Adopted session could not be tracked; an active session already exists for this stage"
            );
        }
        AdoptionResult::Adopted
    }

    /// Name one of `writers`, the live `Contract` sessions of `stage` (the one
    /// the stage names, else the newest), in its writer slot and track it. The stage changes in nothing else.
    ///
    /// Returns `false` when a different tracked writer may still run: the stage
    /// is then blocked for an operator, as for two stage sessions.
    fn adopt_live_writer(&mut self, stage: &Stage, writers: Vec<Session>) -> bool {
        let tracked = self.contract_sessions.get(&stage.id).map(|s| s.id.clone());
        // A live writer beside the tracked one is a conflict, whichever of the
        // two the stage names.
        let rival = tracked.as_ref().and_then(|tracked| {
            let other = writers.iter().find(|writer| writer.id != *tracked);
            other.map(|writer| writer.id.clone())
        });
        let named = stage.unit_record.contract_session.as_ref();
        let preferred = writers
            .into_iter()
            .max_by_key(|s| (Some(&s.id) == named, s.created_at));
        let Some(writer) = preferred else {
            return true;
        };
        if !needs_contract_writer(stage, &self.config.work_dir) {
            tracing::warn!(stage_id = %stage.id, session_id = %writer.id,
                "A contract session is live for a stage that needs no writer; leaving it alone");
            return true;
        }
        if let (Some(tracked), Some(rival)) = (tracked, rival) {
            if !self.tracked_writer_cleared(&stage.id) {
                self.escalate_adoption_conflict(&stage.id, &rival, &tracked);
                return false;
            }
        }
        let named = self.update_stage(&stage.id, |current| {
            current.unit_record.contract_session = Some(writer.id.clone());
            Ok(())
        });
        match named {
            Ok(_) => track_contract_session(self, &stage.id, writer),
            // `writer_to_launch` finds it on disk once the stage session runs.
            Err(error) => tracing::warn!(stage_id = %stage.id, session_id = %writer.id,
                error = %format!("{error:#}"),
                "Cannot name the running contract writer in its stage"),
        }
        true
    }

    /// Whether no tracked session stands in the way of a new spawn for
    /// `stage_id`. A tracked incumbent that is alive, cannot be probed, or was
    /// launched too recently to judge defers the spawn (`OwnershipUncertain`);
    /// one proven dead is dropped so the replacement is tracked.
    ///
    /// The caller holds the stage's admission lock (`start_stage`), which is
    /// what makes `Admission::Held` a true claim.
    pub(super) fn tracked_incumbent_cleared(&mut self, stage_id: &str) -> bool {
        let Some(incumbent) = self.active_sessions.get(stage_id).cloned() else {
            return true;
        };
        let Some(detail) = self.why_not_proven_dead(stage_id, &incumbent) else {
            self.active_sessions.remove(stage_id);
            return true;
        };
        self.spawn_blocks.insert(
            stage_id.to_string(),
            BlockReason::OwnershipUncertain { detail },
        );
        false
    }

    /// [`Self::tracked_incumbent_cleared`] for the writer slot, asked before a
    /// live writer found on disk replaces the tracked one. It records no spawn
    /// block: the caller decides what a writer that may still run means.
    pub(super) fn tracked_writer_cleared(&mut self, stage_id: &str) -> bool {
        let Some(incumbent) = self.contract_sessions.get(stage_id).cloned() else {
            return true;
        };
        if let Some(detail) = self.why_not_proven_dead(stage_id, &incumbent) {
            tracing::warn!(stage_id = %stage_id, %detail, "Keeping the tracked contract writer");
            return false;
        }
        self.contract_sessions.remove(stage_id);
        true
    }

    /// Why the tracked `incumbent` may still be running, or `None` when it is
    /// proven dead.
    fn why_not_proven_dead(&self, stage_id: &str, incumbent: &Session) -> Option<String> {
        let probe_failure = match self.backend.is_session_alive(incumbent) {
            Ok(false)
                if identityless_record_is_dead(
                    &self.config.work_dir,
                    incumbent,
                    Admission::Held,
                    Utc::now(),
                ) =>
            {
                tracing::warn!(
                    stage_id = %stage_id,
                    incumbent_session = %incumbent.id,
                    "Dropping a dead tracked session before its replacement"
                );
                return None;
            }
            Ok(_) => String::new(),
            Err(error) => format!(": probe failed: {error:#}"),
        };
        Some(format!(
            "tracked session '{}' may still be running; it must end before a replacement \
             starts{probe_failure}",
            incumbent.id
        ))
    }

    /// Escalate instead of adopting: a different session is already tracked
    /// in memory than the newest live session found on disk for this stage.
    /// Adopting either over the other would silently abandon whichever
    /// loses, so this marks the stage `Blocked` and names both sessions so
    /// an operator can decide.
    fn escalate_adoption_conflict(&mut self, stage_id: &str, newest_id: &str, existing_id: &str) {
        let reason = format!(
            "adoption refused: session '{newest_id}' is live for the stage but the daemon \
             already tracks '{existing_id}' for it; two agents may be working the same \
             worktree — take one down with 'loom stage reset {stage_id} --kill-session'"
        );
        self.block_stage(
            stage_id,
            StageBlock::new(FailureType::InfrastructureError, vec![reason.clone()]),
        );
        super::clear_status_line();
        eprintln!("{reason}");
    }

    /// Assign `session_id` to the `Queued` stage and walk it to `Executing`.
    /// Returns `false` on failure (already logged), including a stage whose
    /// file is no longer `Queued`, in which case the caller must not proceed
    /// to tracking.
    fn link_adopted_session_to_stage(&mut self, stage_id: &str, session_id: &str) -> bool {
        tracing::warn!(
            stage_id = %stage_id,
            session_id = %session_id,
            "Adopting live session instead of spawning a duplicate agent"
        );
        if let Err(e) = self.update_stage(stage_id, |current| {
            anyhow::ensure!(
                current.status == StageStatus::Queued,
                "stage is {}, not Queued; a live session is adopted only into a queued stage",
                current.status
            );
            current.assign_session(session_id.to_string());
            current.try_mark_executing()?;
            current.begin_attempt(Utc::now());
            Ok(())
        }) {
            tracing::error!(
                stage_id = %stage_id,
                session_id = %session_id,
                error = %e,
                "Failed to adopt live session"
            );
            return false;
        }
        if let Err(e) = self.graph.mark_executing(stage_id) {
            tracing::warn!(
                stage_id = %stage_id,
                error = %e,
                "Graph state out of sync while adopting a live session"
            );
        }
        true
    }
}

#[cfg(test)]
#[path = "session_adoption_tests.rs"]
mod session_adoption_tests;

#[cfg(test)]
#[path = "companion_adoption_tests.rs"]
mod companion_adoption_tests;
