//! What a session reads after it files a dispute.

use std::path::Path;

/// The step printed after `Filed dispute #<id>`: file the other disputes, then wait for the verdict.
pub(super) fn next_step(stage_id: &str, successor: &str) -> String {
    format!(
        "The stage is now in NeedsAdjudication. {}",
        wait_steps(stage_id, successor)
    )
}

/// What follows the relay notice. The daemon has applied nothing yet, and `loom stage verdict`
/// refuses until it has.
pub(super) fn relayed_next_step(stage_id: &str, successor: &str, request_id: &str) -> String {
    format!(
        "Do not end your turn. Once the `LOOM relay: received` line confirms the filing, see it \
         applied with `loom request status {request_id} --wait 90`. {}",
        wait_steps(stage_id, successor)
    )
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
