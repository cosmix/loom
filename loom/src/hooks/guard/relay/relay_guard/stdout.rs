//! Determine whether a command's stdout reaches the Bash tool result.

use crate::parser::shell_lex::{Command, Parsed, Redirect, Terminator};

pub(super) fn hidden_reason(parsed: &Parsed, mut index: usize) -> Option<&'static str> {
    const CAPTURED: &str = "its stdout is redirected or piped away";
    let mut piped = false;
    loop {
        let command = &parsed.commands[index];
        if command.redirects.iter().any(captures_stdout) {
            return Some(CAPTURED);
        }
        match command.terminator {
            Terminator::Background => return Some("it is detached with &"),
            Terminator::Pipe | Terminator::PipeAmp => {
                if piped {
                    return Some(CAPTURED);
                }
                // A subshell consumer is deeper: it is not `tail -N`, and
                // nothing after it consumes this pipe.
                let Some(next) = super::consumer_head(parsed, index)
                    .filter(|&next| parsed.commands[next].depth == command.depth)
                else {
                    return Some(CAPTURED);
                };
                if !is_tail(&parsed.commands[next]) {
                    return Some(CAPTURED);
                }
                piped = true;
                index = next;
            }
            Terminator::Semi | Terminator::Newline | Terminator::And | Terminator::Or => {
                index = *command.groups.first()?;
            }
            Terminator::End => return None,
        }
    }
}

fn captures_stdout(redirect: &Redirect) -> bool {
    if !matches!(redirect.fd, None | Some(1)) {
        return false;
    }
    match redirect.op {
        ">" | ">>" | ">|" | "&>" | "&>>" => true,
        ">&" => !redirect.target.as_ref().is_some_and(|word| {
            !word.expands
                && !word.value.is_empty()
                && word.value.bytes().all(|byte| byte.is_ascii_digit())
        }),
        _ => false,
    }
}

fn is_tail(command: &Command) -> bool {
    let count = match command.words.as_slice() {
        [tail, count] if tail.value == "tail" => match count.value.strip_prefix('-') {
            Some(count) => count,
            None => return false,
        },
        [tail, flag, count] if tail.value == "tail" && flag.value == "-n" => &count.value,
        _ => return false,
    };
    command.words.iter().all(|word| !word.expands)
        && (1..=9).contains(&count.len())
        && count.bytes().all(|byte| byte.is_ascii_digit())
        && count.bytes().any(|byte| byte != b'0')
}
