//! `loom hook unit-claim`: the spawn guard's unit-queue check (decision D4.2).
#![allow(dead_code)] // Nothing calls these yet: replaced by stage claude-units.

use anyhow::Result;

/// Reads the PreToolUse payload on stdin and prints one verdict envelope line.
pub fn unit_claim() -> Result<()> {
    todo!("replaced by stage claude-units")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ClaimVerdict {
    /// The call names an admitted unit exactly; its token is claimed.
    Allow { unit_id: String },
    /// Refused, with the text the guard prints after "BLOCKED: ".
    Deny(String),
    /// The stage has no unit queue: the guard behaves as at the stage base.
    Pass,
}

/// Every check, in order, for one PreToolUse payload.
pub(crate) fn decide(
    _work_dir: &std::path::Path,
    _stage_id: &str,
    _payload: &serde_json::Value,
) -> ClaimVerdict {
    todo!("replaced by stage claude-units")
}

/// One line: the verdict as the shell reads it.
pub(crate) fn envelope(_verdict: &ClaimVerdict) -> String {
    todo!("replaced by stage claude-units")
}
