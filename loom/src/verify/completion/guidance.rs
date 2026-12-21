//! The text a failed completion check prints: how to fix it or dispute it.

/// The guidance for a failed acceptance, wiring, wiring-test, artifact or
/// reachable check: fix it, or dispute a check no correct work could pass or that fails only
/// because of where completion runs. Block is refused while the latest
/// completion shows a failing criterion, an indexed goal-backward gap
/// (`[artifact n]`, `[wiring n]`, `[wiring_tests n]`, `[reachable n]`), a
/// frozen contract or an impact-selected test. The host job's report prints it too when its
/// goal-backward check failed (`host_verify/wait_report.rs`).
pub(crate) fn failure_guidance(stage_id: &str) -> String {
    let dispute = format!("    loom stage dispute-criteria {stage_id}");
    [
        format!("  Fix the issues and run 'loom stage complete {stage_id}' again\n"),
        format!(
            "  A check no correct implementation could pass gets a dispute, never a weakened fix. \
             Commit first, then file each dispute, one after another, then run `loom stage verdict {stage_id} --wait 540` once, in the foreground (shell-call timeout above 540 s). \
             It waits for your filings to reach loom, reports a refused filing with the command to rerun, and prints the verdict; run it again while it prints `pending`. The dispute commands:"
        ),
        format!("{dispute} --criterion-index <n> --reason \"<why>\"  ([criterion n])"),
        format!("{dispute} --field wiring --criterion-index <n> --reason \"<why>\"  ([wiring n])"),
        format!(
            "{dispute} --field wiring-tests --criterion-index <n> --reason \"<why>\"  \
             ([wiring_tests n])"
        ),
        format!(
            "{dispute} --field artifacts --criterion-index <n> --reason \"<why>\"  \
             ([artifact n])"
        ),
        format!(
            "{dispute} --field reachable --criterion-index <n> --reason \"<why>\"  \
             ([reachable n])"
        ),
        "  <n> is the number in the label above; --failure-output <path> ships the captured \
         output as evidence. This routes to the adjudicator, which can amend the check. Do \
         not reach for --no-verify — it needs an operator proof the sandbox denies by \
         design — and do not corrupt the artifact to satisfy a check you believe is wrong."
            .to_string(),
        "  A criterion that fails only because of where completion runs (no network, \
         unreadable git metadata, the command timeout, a sandbox denial) is disputed, never \
         blocked: name every such criterion in one filing with a repeatable \
         --criterion-index <n> flag. loom stage block is for a credential, a host install or \
         a decision only a person can make, and loom refuses it while the latest \
         `loom stage complete` shows a failing criterion, an indexed goal-backward gap, a \
         frozen contract or an impact-selected test."
            .to_string(),
    ]
    .join("\n")
}

#[cfg(test)]
#[path = "guidance_tests.rs"]
mod tests;
