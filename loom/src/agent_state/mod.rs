//! Subagent-state rules shared by `loom subagents`, which reads a whole
//! transcript file, and the planner session bridge, which reads one line at a
//! time. They cover structural progress, stall detection, background task IDs
//! and safe IDs. [`TranscriptIdentity`] extracts the parent session and agent
//! IDs from a subagent transcript path.

pub mod background_id;
mod handback;
pub mod progress;
pub mod safe_id;
pub mod stall;
mod transcript_identity;
pub mod transcript_tail;

pub use background_id::background_task_id;
pub(crate) use handback::{handback_message, transcript_handed_back, HandbackFold};
pub use progress::{AgentProgress, SubagentState, DEFAULT_DONE_DEBOUNCE_SECS};
pub use safe_id::is_safe_id;
pub use stall::stall_reason;
pub use transcript_identity::TranscriptIdentity;
