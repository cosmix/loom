use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;

pub const LIFECYCLE_VERSION: u16 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum WorkerIdentity {
    ClaudeSubagent {
        stage_id: String,
        loom_session_id: String,
        parent_session_id: String,
        agent_id: String,
        agent_type: String,
        transcript_path: PathBuf,
    },
    ClaudeTeammate {
        stage_id: String,
        loom_session_id: String,
        parent_session_id: String,
        team_name: String,
        teammate_name: String,
    },
}

impl WorkerIdentity {
    pub(crate) fn stage_id(&self) -> &str {
        match self {
            Self::ClaudeSubagent { stage_id, .. } | Self::ClaudeTeammate { stage_id, .. } => {
                stage_id
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LifecycleProducer {
    ClaudeSubagentStop,
    ClaudeTeammateIdle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LifecycleState {
    Idle,
    Completed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LifecycleRecord {
    pub version: u16,
    pub event_id: String,
    pub producer: LifecycleProducer,
    pub identity: WorkerIdentity,
    pub observed_at: DateTime<Utc>,
    pub state: LifecycleState,
    pub evidence: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerOutcome {
    Active,
    Succeeded,
    Failed(String),
    Cancelled(String),
    /// A worker the bounded wait found alive but making no progress within its
    /// stall budget. Bounded waits check Claude transcript progress and native
    /// Codex worker progress. The
    /// lifecycle journal does not emit it as terminal evidence. Matches that
    /// treat [`WorkerOutcome::Unknown`] as non-terminal must do so here too.
    Stalled(String),
    Unknown(String),
}
