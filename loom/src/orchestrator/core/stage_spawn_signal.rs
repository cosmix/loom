//! The signal-writing step of a stage agent spawn, split out of `stage_spawn.rs`.

use std::path::PathBuf;

use crate::models::failure::FailureType;
use crate::models::session::Session;
use crate::models::stage::Stage;
use crate::models::worktree::Worktree;
use crate::orchestrator::busy::{self, BusyOp};
use crate::orchestrator::signals::{
    generate_contract_signal, generate_signal_with_skills, SignalInputs,
};
use crate::orchestrator::tick::Phase;

use super::stage_executor::get_dependency_status;
use super::stage_spawn::AgentKind;
use super::Orchestrator;

impl Orchestrator {
    /// Write `kind`'s signal for this spawn. Generating it can fail (e.g. an
    /// unwritable signals dir); contain it rather than propagating
    /// and killing the daemon (O-11): an implementer's failure marks the stage
    /// Blocked, a contract writer's goes to `writer_launch_failed`.
    pub(super) fn write_agent_signal(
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
                    stage,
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
