//! Relay kinds selected by loom's command-line spelling.

use crate::parser::shell_lex::{Command, Word};
use crate::relay::RequestKind;

pub(super) fn invocation(command: &Command) -> Option<RequestKind> {
    if !command.invokes("loom") || is_help_request(command.args()) {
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
        ("stage", "units") if arg(2) == "amend" => "subagents:control",
        ("knowledge", "context") => "telemetry",
        ("subagents", "start" | "message" | "cancel") => "subagents:control",
        // `loom check <stage-id> --static` reads the tree locally and writes no relay request.
        ("check", _) if command.has_arg("--static") => return None,
        ("check", _) => "check",
        ("handoff", _) => "handoff",
        _ => return None,
    };
    wire.parse().ok()
}

/// A call that asks for help relays nothing: `--help` or `-h` with no option word before it.
/// The rule is conservative: after an option (`loom stage commit s1 -m -h`, which clap rejects)
/// the call is still treated as one that relays. Every word up to the help word must be literal,
/// because an expansion can put `--` or an option in front of it.
fn is_help_request(args: &[Word]) -> bool {
    args.iter()
        .position(|word| matches!(word.value.as_str(), "--help" | "-h"))
        .is_some_and(|at| {
            args[..=at].iter().all(is_literal)
                && args[..at].iter().all(|word| !word.value.starts_with('-'))
        })
}

/// Whether the shell passes the word on as written: no parameter or command substitution,
/// `$'..'`, glob, brace or tilde expansion. Judged on the raw text, so a quoted metacharacter
/// counts too, which only keeps the call relaying.
fn is_literal(word: &Word) -> bool {
    !word.raw.starts_with('~') && !word.raw.contains(['$', '`', '*', '?', '[', '{'])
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
