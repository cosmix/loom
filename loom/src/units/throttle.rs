use crate::models::stage::Implementer;
use chrono::{DateTime, Utc};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThrottleSource {
    CodexError,
    CodexTurnFailed,
    AgyPromptError,
    ClaudeApiError,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ThrottleSignal {
    pub provider: Implementer,
    pub at: DateTime<Utc>,
    pub source: ThrottleSource,
}
#[path = "throttle_claude.rs"]
mod claude;

pub use claude::{claude_rows, ClaudeRead, MAX_CLAUDE_READ_BYTES};

/// Whether a provider's error code or text names a throttle, by the marker
/// table of this module. `code` is the provider's own error code as text:
/// Claude's row `error` field, an agy JSON-RPC error code, `None` for Codex.
pub fn classify_text(code: Option<&str>, text: &str) -> bool {
    let _ = (code, text);
    todo!("replaced by stage throttle-signals")
}
