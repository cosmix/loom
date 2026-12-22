//! The spawn tail every worktree stage agent goes through, split out of
//! `stage_executor.rs` so the contract-phase handlers
//! (`event_handler/contract_phase.rs`) reuse it: a v2 standard stage with
//! contracts runs its `Stage` session and, beside it until the freeze, a
//! `Contract` session (`companion.rs`), both spawned from here.

use std::path::{Path, PathBuf};

use anyhow::Result;
use chrono::Utc;

use crate::models::failure::FailureType;
use crate::models::session::{Session, SessionType};
use crate::models::stage::{Stage, StageStatus};
use crate::models::worktree::Worktree;
use crate::orchestrator::busy::{self, BusyOp};
use crate::orchestrator::merge_lifecycle::MergeLifecycle;
use crate::orchestrator::tick::Phase;

use super::crash_classification::spawn_failure_type;
use super::session_lifecycle::HeldAtLaunch;
use super::stage_executor::StartDisposition;
use super::Orchestrator;

/// Which agent a stage spawn starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AgentKind {
    /// The `Stage` session that implements the stage.
    Implementation,
    /// The `Contract` session that writes and freezes a v2 stage's contract
    /// tests beside the implementer.
    Contract,
}

impl AgentKind {
    fn session_type(self) -> SessionType {
        match self {
            Self::Implementation => SessionType::Stage,
            Self::Contract => SessionType::Contract,
        }
    }
}

impl Orchestrator {
    /// Spawn `kind`'s agent for `stage` into `worktree`.
    ///
    /// An implementer's `stage` is `Queued` (a fresh attempt, from
    /// `start_stage`) and ends `Executing` with the new session assigned. A
    /// contract writer's is already running and keeps its status. `base` is the
    /// branch the worktree was cut from, recorded once the spawn succeeds;
    /// `None` keeps the recorded one.
    ///
    /// Every failure is contained rather than propagating to the orchestrator
    /// loop and killing the daemon while the stage is Executing (O-11): an
    /// implementer's marks the stage Blocked, a contract writer's goes to
    /// `writer_launch_failed` and leaves the stage to its session.
    pub(super) fn spawn_stage_agent(
        &mut self,
        stage: Stage,
        worktree: Worktree,
        base: Option<String>,
        kind: AgentKind,
    ) -> Result<StartDisposition> {
        let stage_id = stage.id.clone();
        let outgoing_session_id = match kind {
            AgentKind::Implementation => stage.session.clone(),
            AgentKind::Contract => stage.unit_record.contract_session.clone(),
        };
        let Some((session, recovery_signal)) = self.write_ahead_agent_session(&stage, kind) else {
            return Ok(StartDisposition::Deferred);
        };
        let Some(stage) = self.mark_agent_executing(&stage_id, &session.id, kind)? else {
            return Ok(StartDisposition::Deferred);
        };
        if !self.spawn_checks_passed(&stage, &session.id, kind) {
            return Ok(StartDisposition::Deferred);
        }
        refresh_stage_overlay(&stage_id, &self.config.repo_root, &self.config.work_dir);

        let signal_path = match recovery_signal {
            // Reuse the pre-written recovery signal.
            Some((_, recovery_path)) => recovery_path,
            None => {
                let outgoing = outgoing_session_id.as_deref();
                match self.write_agent_signal(&stage, &worktree, &session, outgoing, kind) {
                    Some(path) => path,
                    None => return Ok(StartDisposition::Deferred),
                }
            }
        };

        // Stale recovery signals from earlier attempts must not accumulate. The
        // stage session may run under a recovery id, so a writer's spawn, which
        // would keep only its own id, removes none.
        if kind == AgentKind::Implementation {
            self.cleanup_stale_recovery_signals(&stage_id, &session.id);
        }

        let launched = self.launch_agent(&stage, &worktree, session, &signal_path, kind);
        if let Some(spawned) = launched {
            self.record_spawned_agent(&stage, worktree, base, spawned, kind);
            return Ok(StartDisposition::Launched);
        }
        Ok(StartDisposition::Deferred)
    }

    /// Resolve the session `kind` runs as and write its record ahead of the
    /// stage being marked Executing (see `write_ahead_session`'s invariant
    /// doc). Only the implementation spawn honours a pending recovery signal
    /// (C-5): that signal briefs a stage session, not a contract writer.
    ///
    /// Returns `None` if the write-ahead failed; the failure is settled.
    fn write_ahead_agent_session(
        &mut self,
        stage: &Stage,
        kind: AgentKind,
    ) -> Option<(Session, Option<(String, PathBuf)>)> {
        match kind {
            AgentKind::Implementation => self.write_ahead_session(stage, &stage.id),
            AgentKind::Contract => {
                let session = Session::new_contract(&stage.id);
                if let Err(e) = self.write_ahead_contract_session(&session) {
                    self.writer_launch_failed(&stage.id, &session.id, &format!("{e:#}"));
                    return None;
                }
                Some((session, None))
            }
        }
    }

    /// Link the stage to the session record written ahead, in ONE locked
    /// update: an implementer's stage becomes Executing with the session
    /// assigned, a contract writer's names it as the companion.
    ///
    /// Returns `Ok(None)` when the launch must not go on: the stage was marked
    /// Blocked, is on hold, or no longer runs the session a writer goes beside.
    pub(super) fn mark_agent_executing(
        &mut self,
        stage_id: &str,
        session_id: &str,
        kind: AgentKind,
    ) -> Result<Option<Stage>> {
        match kind {
            AgentKind::Implementation => self.mark_implementer_executing(stage_id, session_id),
            AgentKind::Contract => Ok(self.name_contract_writer(stage_id, session_id)),
        }
    }

    /// Mark the stage Executing with the session assigned, so the two can
    /// never be observed apart. A stage that is already Executing keeps its
    /// running attempt clock and graph node.
    ///
    /// A new launch is refused for a stage put on hold after `start_stage`
    /// read it (the hold is taken while the worktree is provisioned). A
    /// session replaced on an Executing stage is never refused.
    fn mark_implementer_executing(
        &mut self,
        stage_id: &str,
        session_id: &str,
    ) -> Result<Option<Stage>> {
        let stage = match self.update_stage(stage_id, |current| {
            let continuing = current.status == StageStatus::Executing;
            if !continuing && current.held {
                return Err(HeldAtLaunch.into());
            }
            current.try_mark_executing()?;
            if !continuing {
                current.begin_attempt(Utc::now());
            }
            current.assign_session(session_id.to_string());
            Ok(())
        }) {
            Ok(stage) => stage,
            Err(e) if e.is::<HeldAtLaunch>() => {
                self.defer_held_launch(stage_id, session_id);
                return Ok(None);
            }
            Err(e) => {
                self.block_and_undo_session(
                    stage_id,
                    session_id,
                    FailureType::InfrastructureError,
                    format!("Failed to mark stage executing: {e:#}"),
                );
                return Ok(None);
            }
        };
        let graph_executing = self
            .graph
            .get_node(stage_id)
            .is_some_and(|node| node.status == StageStatus::Executing);
        if !graph_executing {
            self.mark_graph_executing(stage_id)?;
        }
        Ok(Some(stage))
    }

    /// Spawn the agent, or in manual mode print how to start it by hand.
    /// Returns `None` if the spawn failed; the failure is settled.
    fn launch_agent(
        &mut self,
        stage: &Stage,
        worktree: &Worktree,
        session: Session,
        signal_path: &Path,
        kind: AgentKind,
    ) -> Option<Session> {
        let stage_id = stage.id.as_str();
        #[cfg(test)]
        if FAILING_LAUNCH.get() == Some(kind) {
            let injected = anyhow::anyhow!("injected launch failure");
            self.settle_failed_launch(stage_id, &session.id, kind, &injected);
            return None;
        }
        if self.config.manual_mode {
            print_manual_start(
                stage_id,
                worktree,
                &session,
                signal_path,
                &self.config.work_dir,
            );
            return Some(session);
        }
        let original_session_id = session.id.clone();
        let spawned =
            self.backend
                .spawn_session(kind.session_type(), stage, worktree, session, signal_path);
        let spawned = match spawned {
            Ok(spawned) => spawned,
            Err(spawn_err) => {
                self.settle_failed_launch(stage_id, &original_session_id, kind, &spawn_err);
                return None;
            }
        };
        match kind {
            AgentKind::Implementation => println!("  Started: {stage_id}"),
            AgentKind::Contract => println!("  Started (contract): {stage_id}"),
        }
        // The signal file was written for the write-ahead session id.
        debug_assert_eq!(
            original_session_id, spawned.id,
            "Session ID mismatch: signal file created with '{}' but saving session with '{}'",
            original_session_id, spawned.id
        );
        Some(spawned)
    }

    fn settle_failed_launch(
        &mut self,
        stage_id: &str,
        session_id: &str,
        kind: AgentKind,
        spawn_err: &anyhow::Error,
    ) {
        match kind {
            AgentKind::Implementation => self.block_failed_spawn(stage_id, session_id, spawn_err),
            AgentKind::Contract => {
                self.writer_launch_failed(stage_id, session_id, &format!("{spawn_err:#}"))
            }
        }
    }

    /// Mark the stage Blocked after its spawn failed, rather than propagating
    /// to the orchestrator loop and killing the daemon. Without this, a
    /// transient spawn error strands the stage in Executing on disk;
    /// subsequent `loom run` invocations poll forever because Executing
    /// stages are never re-spawned.
    ///
    /// The worktree and branch stay: a retry reuses a registered worktree as
    /// it is (`get_or_create_worktree`) and recreates a branch only when it
    /// has no commits ahead (`recreate_or_reuse_branch`), so removing them
    /// here would destroy commits, index and untracked files a retry keeps.
    pub(super) fn block_failed_spawn(
        &mut self,
        stage_id: &str,
        session_id: &str,
        spawn_err: &anyhow::Error,
    ) {
        let err_msg = format!("Failed to spawn session for stage {stage_id}: {spawn_err:#}");
        let failure_type = spawn_failure_type(spawn_err);
        self.block_and_undo_session(stage_id, session_id, failure_type, err_msg);
    }

    /// Persist what the spawn produced and start tracking it.
    ///
    /// Persisting the update (pid, Running status) can fail even though a
    /// real agent is now running: the write-ahead record already exists and
    /// `stage.session` names it, so orphan recovery and `loom attach` can
    /// still find the session even if this particular update is lost.
    /// Contain the failure: mark Blocked + InfrastructureError so a retry can
    /// clean up, rather than propagating and killing the daemon (O-11). A
    /// contract writer is ended instead ([`Self::end_unrecorded_writer`]).
    fn record_spawned_agent(
        &mut self,
        stage: &Stage,
        worktree: Worktree,
        base: Option<String>,
        spawned: Session,
        kind: AgentKind,
    ) {
        let stage_id = stage.id.as_str();
        if let Err(e) = self.save_session(&spawned) {
            let err_msg = format!("Failed to save session for stage {stage_id}: {e:#}");
            if kind == AgentKind::Contract {
                return self.end_unrecorded_writer(stage_id, &spawned, &err_msg);
            }
            self.block_stranded_stage(stage_id, err_msg);
            return;
        }

        super::stage_telemetry::record_context_telemetry(self, stage, &spawned.id);
        // The implementer's spawn recorded the worktree both agents work in.
        if kind == AgentKind::Contract {
            self.track_spawned_session(stage_id, spawned);
            return;
        }
        // Merge only executor-owned fields into the fresh record under lock,
        // so the slow spawn cannot clobber a concurrent CLI update (O-22).
        // Session assignment already happened before the spawn (write-ahead);
        // only the worktree/base fields the spawn just learned land here.
        let worktree_id = worktree.id.clone();
        if let Err(e) = self.update_stage(stage_id, |current| {
            current.set_worktree(Some(worktree_id));
            if let Some(base) = base {
                current.set_resolved_base(Some(base));
            }
            Ok(())
        }) {
            let err_msg = format!("Failed to save stage after spawn for {stage_id}: {e:#}");
            self.block_stranded_stage(stage_id, err_msg);
            return;
        }

        if self.track_spawned_session(stage_id, spawned) {
            self.active_worktrees.insert(stage_id.to_string(), worktree);
        }
    }
}

/// Refresh the stage's source-graph overlay BEFORE the signal is generated:
/// the Knowledge Brief embedded in the signal is built from the overlay, so a
/// stale overlay would brief the agent from the pre-stage tree. This mirrors
/// the reconcile `merge_handler.rs` already does before a merge.
///
/// `launch_knowledge_stage` deliberately does not get this call: it runs in the
/// main repo with no worktree, so `reconcile_overlay` would early-return at
/// merge_lifecycle.rs:76-79 anyway - adding it there would just add a
/// pointless full walk of the main repo on every knowledge stage.
///
/// `reconcile_source_graph` is incremental (it reuses a cached entry whenever
/// `body_hash` matches, see refresh/source_graph.rs:212-245), so steady-state
/// cost is proportional to changed files; only the first call on a fresh
/// worktree pays a full walk.
///
/// Wrapped as brief generation: on a fresh worktree the refresh walks the whole
/// tree, and only the brief reads the overlay.
fn refresh_stage_overlay(stage_id: &str, repo_root: &Path, work_dir: &Path) {
    busy::while_busy(
        work_dir,
        Phase::Spawning,
        BusyOp::BriefGeneration,
        stage_id,
        || MergeLifecycle::new(stage_id, repo_root, work_dir).reconcile_overlay(),
    );
}

/// Manual mode: print how to start the agent by hand. Identity env vars are
/// normally exported by the wrapper script; here the user must provide them
/// so hooks and `loom memory` attribute work to the right stage/session.
fn print_manual_start(
    stage_id: &str,
    worktree: &Worktree,
    session: &Session,
    signal_path: &Path,
    work_dir: &Path,
) {
    for line in super::manual_start::manual_stage_start_lines(
        stage_id,
        &worktree.path,
        &session.id,
        signal_path,
        work_dir,
    ) {
        println!("{line}");
    }
}

#[cfg(test)]
thread_local! {
    /// The agent kind whose launches fail on this thread: the backend is a
    /// concrete type, so no test can hand `launch_agent` a failing one.
    pub(super) static FAILING_LAUNCH: std::cell::Cell<Option<AgentKind>> =
        const { std::cell::Cell::new(None) };
}

#[cfg(test)]
#[path = "spawn_publication_tests.rs"]
mod spawn_publication_tests;
