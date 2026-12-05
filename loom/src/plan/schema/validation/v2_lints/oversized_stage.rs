//! A `standard` stage with more contracts than one contract session, one freeze and one completion run
//! handle quickly. Measured on 160 past stages of one repository: median 7 contracts, 90th percentile 17.

use super::{LintContext, LintFinding};
use crate::plan::schema::{detect_stage_type, StageType};

/// A stage with more contracts than this draws the warning. Revisit when the measured 90th percentile moves.
const MAX_CONTRACTS: usize = 16;

pub(super) fn check(ctx: &LintContext<'_>, out: &mut Vec<LintFinding>) {
    for stage in &ctx.metadata.loom.stages {
        let count = stage.contracts.len();
        if count > MAX_CONTRACTS && detect_stage_type(stage) == StageType::Standard {
            let message = format!(
                "Stage '{}' has {count} contracts, more than {MAX_CONTRACTS}: split it at a seam so each \
                 stage's contract session, freeze and completion run stay short",
                stage.id
            );
            out.push(LintFinding::in_stage(stage, message, false));
        }
    }
}

#[cfg(test)]
#[path = "oversized_stage_tests.rs"]
mod tests;
