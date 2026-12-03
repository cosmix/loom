//! Bash forms that deliver whole files or line ranges to the agent.

use std::collections::HashSet;

use crate::parser::shell_lex::{Command, Parsed, Redirect, Terminator, Word};

use super::read_discipline::{self, ReadKind};
use super::{Block, Context, Verdict};

pub(super) fn scan(ctx: &Context, parsed: &Parsed, warnings: &mut Vec<String>) -> Option<Block> {
    let mut cwd_moved = false;
    // Each check reads the file and the session ledger, so a path named
    // again in the same call is not checked again: thousands of repeats of
    // one large file would outlast the hook's deadline.
    let mut checked: HashSet<(&str, bool)> = HashSet::new();
    for (index, command) in parsed.commands.iter().enumerate() {
        let Some(program) = command.program() else {
            continue;
        };
        let kind = match program {
            "cd" | "pushd" | "popd" => {
                cwd_moved = true;
                continue;
            }
            "cat" => Some(ReadKind::Full),
            "head" | "tail" => head_tail(program, command.args()),
            "sed" => sed(command.args()),
            _ => None,
        };
        let Some(kind) = kind else {
            continue;
        };
        if matches!(kind, ReadKind::Full) && stdout_captured(parsed, index) {
            continue;
        }
        for word in command.args() {
            let path = word.value.as_str();
            if path.is_empty() || path.starts_with('-') || (cwd_moved && !path.starts_with('/')) {
                continue;
            }
            if !checked.insert((path, matches!(kind, ReadKind::Full))) {
                continue;
            }
            match read_discipline::check(ctx, path, &kind) {
                Verdict::Warn(message) => warnings.push(message),
                Verdict::Block(block) => return Some(block),
                _ => {}
            }
        }
    }
    None
}

fn stdout_captured(parsed: &Parsed, index: usize) -> bool {
    let command = &parsed.commands[index];
    if captures(command) {
        return true;
    }
    // A redirect immediately after a subshell close is parsed as a separate,
    // wordless command at the enclosing depth.
    command.depth > 0
        && command.terminator == Terminator::End
        && parsed.commands.get(index + 1).is_some_and(|outer| {
            outer.depth < command.depth && outer.words.is_empty() && captures(outer)
        })
}

fn captures(command: &Command) -> bool {
    command.terminator.is_pipe() || command.redirects.iter().any(captures_stdout)
}

fn captures_stdout(redirect: &Redirect) -> bool {
    match redirect.op {
        "&>" | "&>>" => true,
        ">" | ">>" | ">|" => redirect.fd.unwrap_or(1) == 1,
        ">&" => {
            redirect.fd.unwrap_or(1) == 1
                && !redirect.target.as_ref().is_some_and(|word| {
                    !word.value.is_empty() && word.value.bytes().all(|byte| byte.is_ascii_digit())
                })
        }
        _ => false,
    }
}

fn head_tail(program: &str, args: &[Word]) -> Option<ReadKind> {
    let mut count = "10";
    let mut args = args.iter().map(|arg| arg.value.as_str());
    while let Some(arg) = args.next() {
        let single_dash = arg.strip_prefix('-').filter(|rest| !rest.starts_with('-'));
        if matches!(arg, "-c" | "--bytes" | "--follow")
            || arg.starts_with("--bytes=")
            || arg.starts_with("--follow=")
            || arg.strip_prefix("-c").is_some_and(starts_with_digit)
            || single_dash.is_some_and(|rest| rest.contains(['f', 'F']))
        {
            return None;
        }
        if matches!(arg, "-n" | "--lines") {
            count = args
                .next()
                .filter(|value| !value.is_empty())
                .unwrap_or("10");
        } else if let Some(n) = arg
            .strip_prefix("--lines=")
            .or_else(|| {
                arg.strip_prefix("-n")
                    .filter(|rest| starts_with_digit(rest))
            })
            .or_else(|| single_dash.filter(|rest| starts_with_digit(rest)))
        {
            count = n;
        }
    }
    let start = if program == "head" { "1" } else { "" };
    Some(ReadKind::Range(format!("{start}-{count}")))
}

fn sed(args: &[Word]) -> Option<ReadKind> {
    let mut range = None;
    for word in args {
        let arg = word.value.as_str();
        if !starts_with_digit(arg) {
            continue;
        }
        if arg.ends_with(",$p") {
            return Some(ReadKind::Full);
        }
        let Some(body) = arg.strip_suffix('p') else {
            continue;
        };
        if body
            .match_indices(',')
            .any(|(i, _)| starts_with_digit(&body[i + 1..]))
        {
            range = Some(ReadKind::Range(body.replacen(',', "-", 1)));
        }
    }
    range
}

fn starts_with_digit(value: &str) -> bool {
    value.as_bytes().first().is_some_and(u8::is_ascii_digit)
}
