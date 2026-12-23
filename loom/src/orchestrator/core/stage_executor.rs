//! Stage execution logic - creating worktrees, spawning sessions

use std::{collections::HashSet, ops::ControlFlow};

use anyhow::Result;
use chrono::Utc;

use crate::models::stage::{Stage, StageStatus, StageType};
use crate::orchestrator::busy::{self, BusyOp};
use crate::orchestrator::scheduling_report::{self, BlockReason, BlockedStage, SchedulingReport};
use crate::orchestrator::signals::DependencyStatus;
use crate::orchestrator::tick::Phase;
use crate::verify::contracts::store::load_freeze;

use super::companion::{has_contract_phase, needs_contract_writer};
use super::lifecycle_snapshot::StageSnapshot;
use super::session_adoption::AdoptionResult;
use super::stage_spawn::AgentKind;
use super::unit_dispatch;
use super::Orchestrator;

impl Orchestrator {
    fn adoption_disposition(&mut self, stage_id: &str) -> Result<Option<StartDisposition>> {
        Ok(match self.adopt_live_session_if_present(stage_id)? {
            AdoptionResult::Adopted => Some(StartDisposition::Adopted),
            AdoptionResult::Unknown => Some(StartDisposition::Deferred),
            AdoptionResult::Absent => None,
        })
    }

    pub(in crate::orchestrator::core) fn fill_stage_queue(&self, stage: &Stage) -> Result<()> {
        // The pre-spawn gates have checked the claims. Fill before launch so
        // the spawn guard sees the queue. Manual mode ends after one tick, so
        // a queue there would refuse every writer and admit none.
        if !self.config.manual_mode {
            unit_dispatch::fill_queue(&self.config.work_dir, stage)?;
        }
        Ok(())
    }

    fn start_worktree_stage(&mut self, stage: Stage) -> Result<StartDisposition> {
        let stage_id = stage.id.as_str();
        // For worktree stages: attempt worktree creation BEFORE marking as Executing
        // This ensures we don't leave stages in Executing state if worktree creation fails
        let Some((resolved, worktree)) = self.resolve_worktree(stage_id, &stage)? else {
            return Ok(StartDisposition::Deferred);
        };

        // Run the before-stage checks on the pristine worktree, then provision
        // it. Either one failing blocks the stage.
        if !self.pre_spawn_gates_passed(&stage, &worktree.path, resolved.branch_name())? {
            return Ok(StartDisposition::Deferred);
        }

        if !self.freeze_record_readable(&stage) {
            return Ok(StartDisposition::Deferred);
        }
        self.fill_stage_queue(&stage)?;
        let stage_id = stage.id.clone();
        let base = resolved.branch_name().to_string();
        let definition = stage.clone();
        let disposition = self.spawn_stage_agent(
            stage,
            worktree.clone(),
            Some(base),
            AgentKind::Implementation,
        )?;
        // The contract writer works beside the stage session and never without it.
        if disposition == StartDisposition::Launched
            && needs_contract_writer(&definition, &self.config.work_dir)
        {
            self.start_writer_beside(&stage_id, worktree);
        }
        Ok(disposition)
    }

    /// Whether the start can tell if `stage`'s contracts are frozen. A freeze
    /// record that cannot be read leaves no safe guess, since the stage may or
    /// may not need its contract writer: the stage is blocked instead.
    fn freeze_record_readable(&mut self, stage: &Stage) -> bool {
        if !has_contract_phase(stage) {
            return true;
        }
        let Err(e) = load_freeze(&self.config.work_dir, &stage.id) else {
            return true;
        };
        self.block_stranded_stage(
            &stage.id,
            format!("Failed to read the contract freeze record: {e:#}"),
        );
        false
    }

    /// Publish the current tick's "why isn't this stage running" snapshot to
    /// `.loom/work/scheduling.json` for the dashboards to read.
    ///
    /// Written every pass, including when nothing is blocked — an empty report
    /// is the signal that the previous complaint has cleared.
    fn publish_scheduling_report(&self) {
        let mut blocked: Vec<BlockedStage> = self
            .spawn_blocks
            .iter()
            .filter_map(|(stage_id, reason)| {
                Some(BlockedStage {
                    stage_id: stage_id.clone(),
                    queued_since: *self.queued_since.get(stage_id)?,
                    reason: reason.clone(),
                })
            })
            .collect();

        // Stable order so the dashboards do not reshuffle between frames.
        blocked.sort_by(|a, b| a.stage_id.cmp(&b.stage_id));

        let report = SchedulingReport {
            blocked,
            codex_lane_unavailable: self.codex_lane_note.clone(),
            agy_lane_unavailable: self.agy_lane_note.clone(),
            native_subagents: self.native_subagent_lines(),
            provider_limits: unit_dispatch::provider_limits(&self.config.work_dir),
            unbound_units: unit_dispatch::unbound_units(&self.config.work_dir),
        };
        scheduling_report::write(&self.config.work_dir, &report);
    }

    /// Clear a launched stage's scheduling bookkeeping and republish the
    /// report at once: a launch can take minutes (brief generation), and the
    /// started stage must not sit in the report until the pass ends.
    fn record_started(&mut self, stage_id: &str) {
        self.tick_states.forget_stage(stage_id);
        self.note_stage_started(stage_id);
        self.queued_since.remove(stage_id);
        self.spawn_blocks.remove(stage_id);
        self.publish_scheduling_report();
    }

    /// Readiness comes from the stage files, base-branch resolution from the
    /// graph. A dependency completed and merged by an out-of-process write
    /// (`loom stage complete` on a knowledge stage) after this tick's graph
    /// sync would otherwise be ready by its file but `Executing` in the graph,
    /// and every child would be refused as `SchedulingNotReady`.
    fn project_ready_dependencies(&mut self, snapshot: &StageSnapshot, ready_ids: &[String]) {
        for stage_id in ready_ids {
            let Some((stage, _)) = snapshot.records.get(stage_id) else {
                continue;
            };
            for dep in &stage.dependencies {
                self.graph.set_node_merged(dep, true);
                if let Err(error) = self.graph.mark_completed(dep) {
                    tracing::warn!(dep = %dep, %error, "Cannot project completed dependency");
                }
            }
        }
    }

    /// Start ready stages by creating worktrees and spawning sessions.
    pub(super) fn start_ready_stages(&mut self) -> Result<usize> {
        // Watchdog + runtime-safety pass; see `coherence::begin_scheduling_pass`.
        self.begin_scheduling_pass();

        let snapshot = self.stage_snapshot()?;
        let ready_ids = snapshot.ready_ids();
        self.project_ready_dependencies(&snapshot, &ready_ids);
        self.refresh_codex_lane_note(&snapshot);
        self.refresh_agy_lane_note(&snapshot);
        self.refresh_native_providers(&snapshot);
        self.spawn_blocks.clear();
        let now = Utc::now();
        let mut started = 0;
        let max = self.stages_at_once();
        for stage_id in &ready_ids {
            self.queued_since.entry(stage_id.clone()).or_insert(now);
            let running = self.active_sessions.len();
            if running >= max {
                self.record_capped_stage(stage_id, running, max);
                continue;
            }
            match self.start_stage(stage_id) {
                Ok(StartDisposition::Deferred) => {}
                Ok(StartDisposition::Launched | StartDisposition::Adopted) => {
                    started += 1;
                    self.record_started(stage_id);
                }
                // One stage's lock or file must not end the daemon for the rest.
                Err(error) => {
                    let detail = format!("failed to start: {error:#}");
                    tracing::warn!(stage_id = %stage_id, %detail, "Stage not started; retrying next tick");
                    self.spawn_blocks
                        .insert(stage_id.clone(), BlockReason::OwnershipUncertain { detail });
                }
            }
        }

        self.forget_unready(&ready_ids);
        self.publish_scheduling_report();

        Ok(started)
    }

    /// Recompute the codex lane note. The first lane check runs the sandbox
    /// qualification probe, so the tick is kept fresh while it runs.
    fn refresh_codex_lane_note(&mut self, snapshot: &StageSnapshot) {
        let stages = snapshot.records.values().map(|(stage, _)| stage);
        let work_dir = self.config.work_dir.clone();
        self.codex_lane_note = busy::while_busy(
            &work_dir,
            Phase::Spawning,
            BusyOp::CodexLaneProbe,
            "codex",
            || scheduling_report::codex_lane_note(stages, crate::codex::codex_lane),
        );
    }

    /// Recompute the agy lane note. The first lane check runs the sandbox
    /// qualification probe, so the tick is kept fresh while it runs.
    fn refresh_agy_lane_note(&mut self, snapshot: &StageSnapshot) {
        let stages = snapshot.records.values().map(|(stage, _)| stage);
        let work_dir = self.config.work_dir.clone();
        self.agy_lane_note = busy::while_busy(
            &work_dir,
            Phase::Spawning,
            BusyOp::AgyLaneProbe,
            "agy",
            || scheduling_report::agy_lane_note(stages, crate::agy::agy_lane),
        );
    }

    /// Drop bookkeeping for stages that are no longer ready (started,
    /// completed, blocked, or re-parked) so "queued for X" never counts
    /// time from a previous life.
    fn forget_unready(&mut self, ready_ids: &[String]) {
        let ready_id_set: HashSet<&str> = ready_ids.iter().map(String::as_str).collect();
        self.queued_since
            .retain(|id, _| ready_id_set.contains(id.as_str()));
        self.units
            .capped_stages
            .retain(|id| ready_id_set.contains(id.as_str()));
    }

    /// Process a single ready stage.
    pub(super) fn start_stage(&mut self, stage_id: &str) -> Result<StartDisposition> {
        // Reset holds this same per-stage lock from its liveness scan through
        // retirement and publication. Keep it through launch so reset cannot
        // inspect a write-ahead session before its process exists.
        let _admission =
            crate::fs::stage_admission::lock_for_daemon(&self.config.work_dir, stage_id)?;
        let mut stage = match self.startable_stage(stage_id)? {
            ControlFlow::Continue(stage) => stage,
            ControlFlow::Break(disposition) => return Ok(disposition),
        };

        if !self.spawn_dependencies_satisfied(&stage) {
            return Ok(StartDisposition::Deferred);
        }

        if stage.status == StageStatus::WaitingForDeps {
            match self.queue_waiting_stage(stage_id)? {
                ControlFlow::Continue(queued) => stage = queued,
                ControlFlow::Break(disposition) => return Ok(disposition),
            }
        }

        // Both adoption points are behind us: a handle still tracked now is a
        // session no adoption claimed, and a spawn must not run beside it.
        if !self.tracked_incumbent_cleared(stage_id) {
            return Ok(StartDisposition::Deferred);
        }

        if stage.stage_type == StageType::Knowledge {
            return self.start_guarded_knowledge(stage);
        }

        self.start_worktree_stage(stage)
    }

    /// Load `stage_id` and settle what needs no dependency check: a stage the
    /// graph handed over but whose file says otherwise, a held stage, and a
    /// still-live agent worth adopting. Only a Queued stage adopts here; a
    /// WaitingForDeps one is offered adoption by `queue_waiting_stage`. `Break`
    /// carries the disposition. Runs under the admission lock `start_stage` holds.
    fn startable_stage(&mut self, stage_id: &str) -> Result<ControlFlow<StartDisposition, Stage>> {
        let stage = self.load_stage(stage_id)?;
        // The graph handed this stage over as Queued; its file decides.
        if !matches!(
            stage.status,
            StageStatus::Queued | StageStatus::WaitingForDeps
        ) {
            self.sync_unstartable_node(stage_id, &stage.status);
            return Ok(ControlFlow::Break(StartDisposition::Deferred));
        }
        // Skip a held stage, and a knowledge stage while the target is held
        if let Some(reason) = self.spawn_hold_reason(&stage) {
            self.spawn_blocks.insert(stage_id.to_string(), reason);
            return Ok(ControlFlow::Break(StartDisposition::Deferred));
        }
        // Adopt a still-live agent instead of spawning a duplicate into its worktree.
        if stage.status == StageStatus::Queued {
            if let Some(disposition) = self.adoption_disposition(stage_id)? {
                return Ok(ControlFlow::Break(disposition));
            }
        }
        Ok(ControlFlow::Continue(stage))
    }

    /// Transition a WaitingForDeps stage through Queued to reduce the race
    /// window, then offer the second adoption point. `Break` carries the
    /// disposition when an agent was adopted instead. Runs under the admission
    /// lock `start_stage` holds.
    fn queue_waiting_stage(
        &mut self,
        stage_id: &str,
    ) -> Result<ControlFlow<StartDisposition, Stage>> {
        let queued = self.update_stage(stage_id, |current| current.try_mark_queued())?;
        Ok(match self.adoption_disposition(stage_id)? {
            Some(disposition) => ControlFlow::Break(disposition),
            None => ControlFlow::Continue(queued),
        })
    }
}

/// Confirm the stage's Claude Code hooks directory exists, or fail.
///
/// Hooks are the stage's security boundary — the commit filter, git-add guard
/// and worktree file guard all arrive this way — not an optional enhancement. A
/// missing hooks directory is therefore an error, not a silent skip: spawning
/// without them would run the agent unguarded.
///
/// Every session now launches from a per-session capsule
/// (`launch/session_settings.rs`) that embeds the hooks configuration
/// itself, so this no longer writes `.claude/settings.local.json` — it only
/// refuses the spawn when the directory backing those hooks is missing.
pub(super) fn install_required_hooks(
    hooks_dir: Option<std::path::PathBuf>,
    stage_id: &str,
) -> Result<()> {
    hooks_dir.ok_or_else(|| {
        anyhow::anyhow!(
            "Claude Code hooks directory not found; refusing to spawn an unhooked session for stage '{stage_id}'"
        )
    })?;
    Ok(())
}

/// Outcome of an attempt to start a stage.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum StartDisposition {
    Launched,
    Adopted,
    Deferred,
}

/// Get dependency status for signal generation
pub(super) fn get_dependency_status(
    stage: &Stage,
    graph: &crate::plan::ExecutionGraph,
) -> Vec<DependencyStatus> {
    stage
        .dependencies
        .iter()
        .map(|dep_id| {
            let (status, outputs) = if let Some(node) = graph.get_node(dep_id) {
                (format!("{:?}", node.status), node.outputs.clone())
            } else {
                ("Unknown".to_string(), Vec::new())
            };

            DependencyStatus {
                stage_id: dep_id.clone(),
                name: dep_id.clone(),
                status,
                outputs,
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "stage_executor_tests.rs"]
mod stage_executor_tests;
