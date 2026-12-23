//! The signal-writing step of a stage agent spawn, split out of `stage_spawn.rs`.

use std::borrow::Cow;
use std::path::PathBuf;

use crate::models::failure::FailureType;
use crate::models::session::Session;
use crate::models::stage::Stage;
use crate::models::worktree::Worktree;
use crate::orchestrator::busy::{self, BusyOp};
use crate::orchestrator::signals::{
    generate_contract_signal, generate_signal_with_skills, rewrite_recovery_signal, SignalInputs,
};
use crate::orchestrator::tick::Phase;

use super::stage_executor::get_dependency_status;
use super::stage_spawn::AgentKind;
use super::Orchestrator;

impl Orchestrator {
    /// The stage a signal describes. `--manual` fills no queue
    /// (`fill_stage_queue`), so its signal is that of a stage without units.
    pub(super) fn signal_stage<'a>(&self, stage: &'a Stage) -> Cow<'a, Stage> {
        if !self.config.manual_mode || !stage.has_unit_queue() {
            return Cow::Borrowed(stage);
        }
        let mut stage = stage.clone();
        stage.unit_record.units.clear();
        Cow::Owned(stage)
    }

    /// The signal this spawn delivers: the waiting recovery signal, else a fresh
    /// one. A retry writes its recovery signal for a queue, so a manual spawn
    /// of a stage with units rewrites it.
    pub(super) fn spawn_signal(
        &mut self,
        stage: &Stage,
        worktree: &Worktree,
        session: &Session,
        outgoing: Option<&str>,
        kind: AgentKind,
        recovery: Option<PathBuf>,
    ) -> Option<PathBuf> {
        let Some(recovery) = recovery else {
            return self.write_agent_signal(stage, worktree, session, outgoing, kind);
        };
        let described = self.signal_stage(stage);
        if matches!(described, Cow::Borrowed(_)) {
            return Some(recovery);
        }
        let work_dir = self.config.work_dir.clone();
        let rewritten = busy::while_busy(
            &work_dir,
            Phase::Spawning,
            BusyOp::BriefGeneration,
            &stage.id,
            || rewrite_recovery_signal(&session.id, &described, &work_dir),
        );
        rewritten
            .map_err(|error| self.settle_failed_signal(&stage.id, &session.id, kind, &error))
            .ok()
    }

    /// Write `kind`'s signal for this spawn. Generating it can fail (e.g. an
    /// unwritable signals dir); contain it rather than propagating
    /// and killing the daemon (O-11): an implementer's failure marks the stage
    /// Blocked, a contract writer's goes to `writer_launch_failed`.
    fn write_agent_signal(
        &mut self,
        stage: &Stage,
        worktree: &Worktree,
        session: &Session,
        outgoing: Option<&str>,
        kind: AgentKind,
    ) -> Option<PathBuf> {
        // Building the knowledge pack can take minutes; keep the tick fresh meanwhile.
        let work_dir = self.config.work_dir.clone();
        busy::while_busy(
            &work_dir,
            Phase::Spawning,
            BusyOp::BriefGeneration,
            &stage.id,
            || self.generate_agent_signal(stage, worktree, session, outgoing, kind),
        )
    }

    fn generate_agent_signal(
        &mut self,
        stage: &Stage,
        worktree: &Worktree,
        session: &Session,
        outgoing: Option<&str>,
        kind: AgentKind,
    ) -> Option<PathBuf> {
        let generated = match kind {
            AgentKind::Contract => generate_contract_signal(
                session,
                stage,
                worktree,
                &self.config.work_dir,
                self.skill_index.as_ref(),
                &self.detected_languages,
            ),
            AgentKind::Implementation => {
                let deps = get_dependency_status(stage, &self.graph);
                let handoff_file =
                    self.continuation_handoff_or_block(&stage.id, outgoing, &session.id)?;
                generate_signal_with_skills(&SignalInputs {
                    session,
                    stage: &self.signal_stage(stage),
                    worktree,
                    dependencies_status: &deps,
                    handoff_file: handoff_file.as_deref(),
                    git_history: None,
                    work_dir: &self.config.work_dir,
                    skill_index: self.skill_index.as_ref(),
                    detected_languages: &self.detected_languages,
                })
            }
        };
        match generated {
            Ok(path) => Some(path),
            Err(error) => {
                self.settle_failed_signal(&stage.id, &session.id, kind, &error);
                None
            }
        }
    }

    fn settle_failed_signal(
        &mut self,
        stage_id: &str,
        session_id: &str,
        kind: AgentKind,
        error: &anyhow::Error,
    ) {
        let reason = format!("Failed to generate signal file: {error:#}");
        match kind {
            AgentKind::Implementation => self.block_and_undo_session(
                stage_id,
                session_id,
                FailureType::InfrastructureError,
                reason,
            ),
            AgentKind::Contract => self.writer_launch_failed(stage_id, session_id, &reason),
        }
    }
}
