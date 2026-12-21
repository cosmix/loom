//! What a session reads after it files a dispute.

use std::path::Path;

use crate::models::dispute::DisputeKind;
use crate::models::stage::dispute_budgets;

/// Whether the daemon has already counted this filing in the stage on disk.
#[derive(Clone, Copy)]
pub(super) enum Filing {
    Filed,
    /// Relayed or queued: the printed budget adds it.
    Unfiled,
}

pub(super) fn budget_note(stage_id: &str, kind: &DisputeKind, filing: Filing) -> Option<String> {
    let result = (|| {
        let work_dir = crate::commands::common::work_dir_path()?;
        let mut stage = crate::fs::stage_store::load_stage(stage_id, &work_dir)?;
        if matches!(filing, Filing::Unfiled) {
            dispute_budgets::spend(&mut stage, kind);
        }
        Ok::<_, anyhow::Error>(dispute_budgets::dispute_budget_line(&stage, kind))
    })();
    match result {
        Ok(line) => Some(line),
        Err(error) => {
            tracing::debug!(%error, "could not load dispute budget");
            None
        }
    }
}

/// The step printed after `Filed dispute #<id>`: file the other disputes, then wait for the verdict.
pub(super) fn next_step(stage_id: &str, successor: &str) -> String {
    format!(
        "The stage is now in NeedsAdjudication. {}",
        wait_steps(stage_id, successor)
    )
}

/// What follows the relay notice. `loom stage verdict --wait` waits for this
/// filing to reach the daemon and for every verdict to be applied.
pub(super) fn relayed_next_step(stage_id: &str, successor: &str, request_id: &str) -> String {
    format!(
        "Do not end your turn. File every other dispute you have, each kind with its own \
         command, then run `loom stage verdict {stage_id} --wait 540` in the foreground, with a \
         shell-call timeout longer than 540 s (again while it prints `pending`). It waits until \
         the daemon has filed this request ({request_id}) and applied every verdict, then prints \
         what changed; continue with what it prints. A session that ends its turn instead is \
         retired when the verdict is applied, and a fresh session starts {successor}. Do not run \
         `loom stage complete` while a dispute is open."
    )
}

/// What a relayed filing writes to stderr: the budget note, when there is one, then the next step.
/// Stdout takes neither, so the relay line stays its last line (`relay::emit`).
pub(super) fn relayed_report(
    budget: Option<String>,
    stage_id: &str,
    successor: &str,
    request_id: &str,
) -> String {
    let step = relayed_next_step(stage_id, successor, request_id);
    match budget {
        Some(budget) => format!("{budget}\n{step}"),
        None => step,
    }
}

/// What a queued filing prints. There is no dispute id: the daemon allocates it at filing time,
/// under the per-stage lock that makes ids sequential.
pub(super) fn queued_report(stage_id: &str, successor: &str, spool: &Path) -> String {
    format!(
        "Queued a dispute for stage '{stage_id}' for the loom daemon to file.\nQueued at: {}\n\n\
         There is no dispute id yet: the daemon allocates one when it files the dispute on its \
         next poll.\n\
         Do not end your turn. Run `loom status` until the stage reads NeedsAdjudication. {}",
        spool.display(),
        wait_steps(stage_id, successor)
    )
}

fn wait_steps(stage_id: &str, successor: &str) -> String {
    format!(
        "File every other dispute you have, each kind with its own command, then run \
         `loom stage verdict {stage_id} --wait 540` in the foreground, with a shell-call timeout \
         longer than 540 s (again while it prints `pending`), and continue with what it prints. \
         A session that ends its turn instead is retired when the verdict is applied, and a \
         fresh session starts {successor}. Do not run `loom stage complete` while a dispute is \
         open."
    )
}

#[cfg(test)]
#[path = "dispute_next_step_tests.rs"]
mod tests;
