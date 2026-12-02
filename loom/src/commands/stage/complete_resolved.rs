//! Operator adapter for trusted resolver completion checks.

use anyhow::Result;
use std::path::Path;

use crate::models::stage::Stage;
use crate::verify::completion::CompletionFailure;

pub(crate) fn verify_resolved_completion(stage: &Stage, work_dir: &Path) -> Result<Stage> {
    crate::verify::completion::resolved::verify_resolved_completion_for_operator(
        stage,
        work_dir,
        super::complete_verification::print_event,
    )
    .inspect_err(|error| {
        if CompletionFailure::find(error).is_some() {
            crate::commands::stage::acceptance_runner::print_acceptance_failure_guidance(&stage.id);
        }
    })
}
