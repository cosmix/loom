//! Polling, sleep, Bash read and pathless Git diagnostics.

mod reads;
mod receipts;
#[cfg(test)]
mod tests;

use super::super::context::{Ancestry, Context};
use super::super::session_ledger;
use super::super::verdict::{Block, Unparsed, Verdict};
use super::{progress, read_discipline};
use crate::parser::shell_lex::Parsed;

const OUTSIDE_STAGE: &str = "`loom subagents watch` runs only inside a loom stage; outside one, wait for the Agent tool's completion notification instead of polling.";
const OWNED_WATCH: &str = "the first watch already owns this wait; a second one only returns AlreadyWaiting (exit 4) without another monitor; wait for the first watch notification, then harvest each terminal report once.";

pub(crate) fn check(ctx: &Context) -> Result<Verdict, Unparsed> {
    let Some(raw) = ctx.command().filter(|_| ctx.tool_name() == "Bash") else {
        return Ok(Verdict::Allow);
    };
    let parsed = ctx.parse()?;
    let mut warnings = Vec::new();
    warnings.extend(sleep_warning(ctx, parsed));
    if let Some(block) = repeat(ctx, raw, parsed, &mut warnings) {
        return Ok(Verdict::Block(block));
    }
    if let Some(block) = reads::scan(ctx, parsed, &mut warnings) {
        return Ok(Verdict::Block(block));
    }
    warnings.extend(git_warning(ctx, parsed));

    if warnings.is_empty() {
        Ok(Verdict::Allow)
    } else {
        Ok(Verdict::Warn(warnings.join(" | ")))
    }
}

fn sleep_warning(ctx: &Context, parsed: &Parsed) -> Option<String> {
    let arg = progress::commands(parsed)
        .filter(|command| command.invokes("sleep"))
        .filter_map(|command| command.args().first())
        .map(|word| word.value.as_str())
        .find(|arg| !arg.is_empty())?;
    let (number, multiplier) = match arg.as_bytes().last()? {
        b's' => (&arg[..arg.len() - 1], 1.0),
        b'm' => (&arg[..arg.len() - 1], 60.0),
        b'h' => (&arg[..arg.len() - 1], 3600.0),
        b'd' => (&arg[..arg.len() - 1], 86400.0),
        _ => (arg, 1.0),
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let valid = number.split_once('.').map_or_else(
        || digits(number),
        |(whole, fraction)| digits(whole) && digits(fraction),
    );
    if !valid || number.parse::<f64>().ok()? * multiplier < 30.0 {
        return None;
    }
    let advice = if ctx.var("LOOM_STAGE_ID").is_some() {
        "Wait on the real signal instead: one background `loom subagents watch --worker <kind>:<id> ... --timeout 3600`, never re-armed."
    } else {
        OUTSIDE_STAGE
    };
    Some(format!(
        "`sleep {arg}` burns a turn doing nothing. {advice}"
    ))
}

fn repeat(ctx: &Context, raw: &str, parsed: &Parsed, warnings: &mut Vec<String>) -> Option<Block> {
    let (op, key) = if let Some((op, key)) = progress::subagents_poll(parsed, raw) {
        (Some(op), key)
    } else if progress::countable(parsed, raw) {
        let key = raw
            .split(progress::shell_space)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        (None, key)
    } else {
        return None;
    };
    let ledger = session_ledger::ledger_file(ctx, "polls");
    let occurrence = session_ledger::count(&ledger, &key) + 1;
    let (rule, message, can_deny) = match op {
        Some(progress::Subagents::Watch) if occurrence >= 2 => {
            ("repeat-watch", OWNED_WATCH.to_owned(), true)
        }
        watch if watch != Some(progress::Subagents::Watch) && occurrence >= 3 => (
            "repeat-poll",
            poll_message(ctx, op, &key, occurrence),
            occurrence >= 5,
        ),
        _ => {
            session_ledger::append(&ledger, &[&key]);
            return None;
        }
    };
    if can_deny
        && ctx.var("LOOM_MAIN_AGENT_PID").is_some()
        && ctx.main_agent_ancestry() == Ancestry::Yes
        && read_discipline::deny_enabled(ctx)
    {
        return Some(Block::new(rule, format!(" ⛔ BLOCKED: {message}")));
    }
    warnings.push(message);
    session_ledger::append(&ledger, &[&key]);
    None
}

fn poll_message(
    ctx: &Context,
    op: Option<progress::Subagents>,
    key: &str,
    occurrence: usize,
) -> String {
    let prefix = if occurrence >= 5 {
        "stop polling and "
    } else {
        ""
    };
    let mut message = format!(
        "`{key}` has run {occurrence} times this session - {prefix}act on what you already know instead of checking again"
    );
    if op == Some(progress::Subagents::List) {
        message.push_str(": ");
        if let Some(id) = receipts::active(ctx) {
            message.push_str(&format!(
                "act on what you know: use `loom subagents wait --receipt {id} --timeout 3600`."
            ));
        } else if ctx.var("LOOM_STAGE_ID").is_some() {
            message.push_str("forward state is unresolved; repeated list polling will not resolve it. Run one background call: `loom subagents watch --worker <kind>:<id> ... --timeout 3600`; never re-arm it. The unowned `loom subagents watch --timeout 3600` lacks the required worker identity; use explicit exact-id recovery if identities are unavailable, and never retry or cancel.");
        } else {
            message.push_str(OUTSIDE_STAGE);
        }
    }
    message
}

fn git_warning(ctx: &Context, parsed: &Parsed) -> Option<String> {
    let command = progress::commands(parsed).find(|command| {
        command.invokes("git")
            && matches!(command.args(), [op, args @ ..] if matches!(op.value.as_str(), "show" | "diff")
                && !args.iter().any(|arg| git_scoped(ctx, &arg.value)))
    })?;
    let segment = command
        .effective()
        .iter()
        .map(|word| word.value.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    Some(format!(
        "`{segment}` ran with no path - run --stat first, then per-file -- <path>"
    ))
}

fn git_scoped(ctx: &Context, arg: &str) -> bool {
    matches!(
        arg,
        "--" | "-s" | "--no-patch" | "--stat" | "--name-only" | "--name-status"
    ) || (!arg.starts_with('-')
        && !arg.contains("..")
        && (arg.contains(['/', ':'])
            || read_discipline::resolve(ctx, arg).is_some_and(|path| path.exists())))
}
