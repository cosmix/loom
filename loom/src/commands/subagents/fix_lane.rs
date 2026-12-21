//! A native unit (codex or agy) whose own attempt fails moves up its provider's ladder. Once a review
//! round covering the whole change is recorded, a start would be a fix of returned work, and fixes for
//! code a native worker wrote go to a Claude worker, so the start is refused here.

use anyhow::{Context, Result};

use crate::verify::review::store;
use crate::{native_worker::model::Provider, relay::emit::RelayContext};

/// The refusal text for `loom subagents start --provider <provider>`, or `None` when the start may proceed. A
/// context without a stage or a work directory is left to the later guards. An unreadable round store is an
/// error: the start is neither admitted nor refused without knowing whether a full round exists.
pub(super) fn refusal(context: &RelayContext, provider: Provider) -> Result<Option<String>> {
    let (Some(stage_id), Some(work_dir)) =
        (context.stage_id.as_deref(), context.work_dir.as_deref())
    else {
        return Ok(None);
    };
    let full_round = store::has_unscoped_round(work_dir, stage_id).with_context(|| {
        format!(
            "cannot read the review rounds of stage '{stage_id}' to decide whether a {provider} start \
             would be a fix"
        )
    })?;
    Ok(full_round.then(|| {
        format!(
            "a review round covering the whole change is recorded for stage '{stage_id}', so a start on \
             {provider} would be a fix: a failing test, failed criterion or review finding in code {provider} \
             wrote goes to a Claude fix worker (`loom-software-engineer`, then the escalation \
             ladder), never back to {provider}"
        )
    }))
}

#[cfg(test)]
#[path = "fix_lane_tests.rs"]
mod tests;
