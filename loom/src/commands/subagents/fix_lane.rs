//! Codex writes first implementations only. Once a review round covering the whole change is recorded, a
//! codex start would be a fix, and fixes for codex-written code go to a Claude worker.

use anyhow::{Context, Result};

use crate::relay::emit::RelayContext;
use crate::verify::review::store;

/// The refusal text for `loom subagents start --provider codex`, or `None` when the start may proceed. A
/// context without a stage or a work directory is left to the later guards. An unreadable round store is an
/// error: the start is neither admitted nor refused without knowing whether a full round exists.
pub(super) fn refusal(context: &RelayContext) -> Result<Option<String>> {
    let (Some(stage_id), Some(work_dir)) =
        (context.stage_id.as_deref(), context.work_dir.as_deref())
    else {
        return Ok(None);
    };
    let full_round = store::has_unscoped_round(work_dir, stage_id).with_context(|| {
        format!(
            "cannot read the review rounds of stage '{stage_id}' to decide whether a codex start \
             would be a fix"
        )
    })?;
    Ok(full_round.then(|| {
        format!(
            "a review round covering the whole change is recorded for stage '{stage_id}', so a codex \
             unit would be a fix: a failing test, failed criterion or review finding in code codex \
             wrote goes to a Claude fix worker (`loom-software-engineer`, then the escalation \
             ladder), never back to codex"
        )
    }))
}

#[cfg(test)]
#[path = "fix_lane_tests.rs"]
mod tests;
