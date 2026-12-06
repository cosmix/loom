//! Exact lifecycle evidence lookup for transcript classification.

use std::fs;
use std::path::{Path, PathBuf};

use crate::provider_data::ledger::StartedAgentTypeIndex;
use crate::subagent_lifecycle::{self, LifecycleIndex, WorkerOutcome};

use super::{DoneEvidence, SubagentState, SubagentSummary};

pub(in crate::commands::subagents) struct Context {
    stage_id: String,
    loom_session_id: String,
    index: Option<LifecycleIndex>,
    starts: StartedAgentTypeIndex,
}

pub(super) struct Evidence {
    pub(super) agent_type: Option<String>,
    outcome: Option<WorkerOutcome>,
}

struct TranscriptIdentity {
    parent_session_id: String,
    path: PathBuf,
}

pub(in crate::commands::subagents) fn load_active(work_dir: Option<&Path>) -> Option<Context> {
    let stage_id = std::env::var("LOOM_STAGE_ID").ok()?;
    let loom_session_id = std::env::var("LOOM_SESSION_ID").ok()?;
    Some(Context::load(work_dir, stage_id, loom_session_id))
}

impl Context {
    pub(in crate::commands::subagents) fn load(
        work_dir: Option<&Path>,
        stage_id: String,
        loom_session_id: String,
    ) -> Self {
        let index = work_dir.and_then(|dir| subagent_lifecycle::replay(dir).ok());
        Self {
            stage_id,
            loom_session_id,
            index,
            starts: StartedAgentTypeIndex::load(work_dir),
        }
    }

    pub(super) fn evidence(&self, transcript: &Path, agent_id: &str) -> Evidence {
        let Some(identity) = transcript_identity(transcript, agent_id) else {
            return Evidence {
                agent_type: None,
                outcome: None,
            };
        };
        let agent_type = self
            .starts
            .resolve_exact(
                &self.stage_id,
                &identity.parent_session_id,
                &self.loom_session_id,
                agent_id,
            )
            .map(|metadata| metadata.agent_type);
        let outcome = self.index.as_ref().and_then(|index| {
            let outcome = index.claude_outcome(
                &self.stage_id,
                &self.loom_session_id,
                &identity.parent_session_id,
                agent_id,
                &identity.path,
            );
            // With a readable journal, inconclusive evidence leaves transcript classification in charge.
            if let WorkerOutcome::Unknown(reason) = &outcome {
                if reason == "no matching lifecycle evidence"
                    || index.stage_records(&self.stage_id).is_ok()
                {
                    return None;
                }
            }
            Some(outcome)
        });
        Evidence {
            agent_type,
            outcome,
        }
    }
}

impl Evidence {
    pub(super) fn apply(self, summary: &mut SubagentSummary) {
        let Some(outcome) = self.outcome else { return };
        match outcome {
            WorkerOutcome::Succeeded => {
                summary.state = SubagentState::Done;
                summary.done_evidence = Some(DoneEvidence::Lifecycle);
            }
            WorkerOutcome::Failed(reason) => {
                summary.state = SubagentState::Failed;
                summary.done_evidence = None;
                summary.terminal_reason = Some(reason);
            }
            WorkerOutcome::Cancelled(reason) => {
                summary.state = SubagentState::Cancelled;
                summary.done_evidence = None;
                summary.terminal_reason = Some(reason);
            }
            WorkerOutcome::Unknown(reason) => {
                summary.state = SubagentState::Unknown;
                summary.done_evidence = None;
                summary.terminal_reason = Some(reason);
                summary.final_report = None;
            }
            WorkerOutcome::Active | WorkerOutcome::Stalled(_) => {}
        }
    }
}

fn transcript_identity(transcript: &Path, agent_id: &str) -> Option<TranscriptIdentity> {
    let path = fs::canonicalize(transcript).ok()?;
    let expected = format!("agent-{agent_id}.jsonl");
    if path.file_name()?.to_str()? != expected {
        return None;
    }
    let subagents = path.parent()?;
    if subagents.file_name()?.to_str()? != "subagents" {
        return None;
    }
    let parent_session_id = subagents.parent()?.file_name()?.to_str()?.to_owned();
    Some(TranscriptIdentity {
        parent_session_id,
        path,
    })
}
