//! Relay kinds selected by loom's command-line spelling.

use crate::parser::shell_lex::Command;
use crate::relay::RequestKind;

pub(super) fn invocation(command: &Command) -> Option<RequestKind> {
    if !command.invokes("loom") {
        return None;
    }
    let args = command.args();
    let arg = |index: usize| args.get(index).map_or("", |word| word.value.as_str());
    let wire = match (arg(0), arg(1)) {
        ("memory", "note" | "decision" | "change" | "question" | "resolve") => "memory",
        ("stage", "block") => "block",
        ("stage", "commit") => "commit",
        ("stage", "complete") => "complete",
        ("stage", "dispute-criteria") => {
            if command.has_arg_pair("--field", "impact-tests")
                || command.has_arg("--field=impact-tests")
            {
                "file-dispute"
            } else {
                "dispute"
            }
        }
        ("stage", "dispute-findings" | "dispute-contract" | "dispute-integrity") => "file-dispute",
        ("stage", "merge") if command.has_arg("--resolved") => "merge-resolved",
        ("stage", "adjudicate") => "verdict",
        ("stage", "contracts") if arg(2) == "freeze" => "freeze-contracts",
        ("knowledge", "context") => "telemetry",
        ("subagents", "start" | "message" | "cancel") => "subagents:control",
        ("check", _) => "check",
        ("handoff", _) => "handoff",
        _ => return None,
    };
    wire.parse().ok()
}

pub(super) fn guards_stdout(kind: RequestKind) -> bool {
    use RequestKind::*;
    matches!(
        kind,
        Block
            | Commit
            | Dispute
            | FileDispute
            | MergeResolved
            | Verdict
            | FreezeContracts
            | Handoff
            | Check
    )
}
