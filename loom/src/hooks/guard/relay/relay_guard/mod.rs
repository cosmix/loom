//! Keep relay request lines visible to the PostToolUse hook.

mod kind;
mod marker;
mod stdout;

#[cfg(test)]
mod help_exempt_contract_tests;
#[cfg(test)]
mod help_tests;
#[cfg(test)]
mod tests;

use crate::hooks::guard::context::Context;
use crate::hooks::guard::verdict::{Block, Unparsed, Verdict};
use crate::parser::shell_lex::{Command, Parsed};
use crate::relay::RequestKind;

pub(crate) fn check(ctx: &Context) -> Result<Verdict, Unparsed> {
    if ctx.tool_name() != "Bash"
        || !ctx.command().is_some_and(|text| {
            text.contains("loom") || text.contains("LOOM_R") || text.contains("RELAY_V1")
        })
    {
        return Ok(Verdict::Allow);
    }
    let parsed = ctx.parse()?;
    let invocations: Vec<_> = parsed
        .commands
        .iter()
        .enumerate()
        .filter_map(|(index, command)| Some((index, kind::invocation(command)?)))
        .collect();
    if invocations.is_empty() {
        return Ok(Verdict::Allow);
    }
    for &(index, kind) in &invocations {
        if kind::guards_stdout(kind) {
            if let Some(reason) = stdout_reason(ctx, parsed, index) {
                return Ok(block("relay-stdout", &parsed.commands[index], kind, reason));
            }
        }
    }
    if let Some((index, kind)) = filtered_invocation(parsed, &invocations) {
        return Ok(block(
            "relay-filter",
            &parsed.commands[index],
            kind,
            "a pipe consumer filters on the relay line",
        ));
    }
    if invocations.iter().any(|&(_, kind)| kind.is_control()) {
        marker::write(ctx);
    }
    Ok(Verdict::Allow)
}

fn stdout_reason(ctx: &Context, parsed: &Parsed, index: usize) -> Option<&'static str> {
    if ctx.run_in_background() || ctx.tool_input()["run_in_background"].as_str() == Some("true") {
        Some("it runs in the background")
    } else if parsed.commands[index].depth > 0 {
        Some("it runs inside a command substitution, subshell or sh -c payload; run it as a bare top-level command")
    } else {
        stdout::hidden_reason(parsed, index)
    }
}

fn filtered_invocation(
    parsed: &Parsed,
    invocations: &[(usize, RequestKind)],
) -> Option<(usize, RequestKind)> {
    let mut stages = vec![None; parsed.commands.len()];
    for &(index, kind) in invocations {
        for stage in std::iter::once(index).chain(parsed.commands[index].groups.iter().copied()) {
            stages[stage].get_or_insert((index, kind));
        }
    }
    let mut incoming = vec![None; stages.len()];
    for (stage, invocation) in stages.into_iter().enumerate() {
        let relay = match (invocation, incoming[stage]) {
            (Some(direct), Some(upstream)) => {
                Some(std::cmp::min_by_key(direct, upstream, |relay| relay.0))
            }
            (direct, upstream) => direct.or(upstream),
        };
        let Some(relay) = relay else {
            continue;
        };
        let Some(head) = consumer_head(parsed, stage) else {
            continue;
        };
        if is_filter(&parsed.commands[head]) {
            return Some(relay);
        }
        if let Some(next) = pipe_consumer(parsed, stage, head) {
            incoming[next] = Some(relay);
        }
    }
    None
}

/// The first command after the pipe that ends `stage`, whatever group or
/// subshell opens there; a subshell's is deeper than `stage`.
fn consumer_head(parsed: &Parsed, stage: usize) -> Option<usize> {
    let command = &parsed.commands[stage];
    if !command.terminator.is_pipe() {
        return None;
    }
    let head = stage + 1 + command.nested;
    let next = parsed.commands.get(head)?;
    (next.depth >= command.depth).then_some(head)
}

/// The stage that carries the relay output on from the consumer at `head`.
fn pipe_consumer(parsed: &Parsed, stage: usize, head: usize) -> Option<usize> {
    let command = &parsed.commands[stage];
    let (index, next) = parsed
        .commands
        .iter()
        .enumerate()
        .skip(head)
        .find(|(_, next)| next.depth <= command.depth)?;
    // The pipeline goes on past a subshell only through its wordless closer;
    // a command with words there follows a subshell that ended the pipeline.
    let past_subshell = parsed.commands[head].depth > command.depth;
    if next.depth != command.depth || (past_subshell && !next.words.is_empty()) {
        return None;
    }
    // A group consumes the pipe as a unit. Continue at its closer, which
    // carries the group's outgoing pipe.
    Some(if next.groups.len() > command.groups.len() {
        next.groups[0]
    } else {
        index
    })
}

fn is_filter(command: &Command) -> bool {
    matches!(
        command.program(),
        Some(
            "grep"
                | "egrep"
                | "fgrep"
                | "rg"
                | "ag"
                | "sed"
                | "awk"
                | "perl"
                | "python"
                | "python3"
                | "jq"
                | "head"
                | "cut"
                | "tr"
                | "sort"
                | "uniq"
                | "tee"
                | "wc"
                | "cat"
        )
    ) && command.args().iter().any(|word| {
        word.value.contains("LOOM_R")
            || word.value.contains("RELAY_V1")
            || word.value.contains("^LOOM")
    })
}

fn block(rule: &'static str, command: &Command, kind: RequestKind, reason: &str) -> Verdict {
    let words = std::iter::once("loom")
        .chain(
            command
                .args()
                .iter()
                .take(2)
                .map(|word| word.value.as_str())
                .take_while(|word| !word.starts_with('-')),
        )
        .collect::<Vec<_>>()
        .join(" ");
    Verdict::Block(Block::new(
        rule,
        format!(
            " BLOCKED: `{words}` relays a {kind} request through the LOOM_RELAY_V1 line on its stdout, and this call would hide it ({reason}). Run it alone, in the foreground, unredirected; `2>&1 | tail -N` is the only filter allowed."
        ),
    ))
}
