//! Claude throttle rows read from a started worker's transcript.

use std::path::Path;

use super::ThrottleSignal;

/// Most bytes one call reads from a transcript.
pub const MAX_CLAUDE_READ_BYTES: u64 = 512 * 1024;

/// What one read of a worker's transcript found.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaudeRead {
    /// Throttle rows read, oldest first; each at its row's own timestamp.
    pub signals: Vec<ThrottleSignal>,
    /// The offset to pass to the next call for this worker.
    pub offset: u64,
}

/// The throttle rows appended to a Claude worker's transcript since `offset`.
/// `transcript`, `parent_session_id` and `agent_id` are the start row's own
/// values (`subagent_lifecycle::claude_running::StartedWorker`).
pub fn claude_rows(
    transcript: &Path,
    parent_session_id: &str,
    agent_id: &str,
    offset: u64,
) -> anyhow::Result<ClaudeRead> {
    let _ = (transcript, parent_session_id, agent_id, offset);
    todo!("replaced by stage throttle-signals")
}
