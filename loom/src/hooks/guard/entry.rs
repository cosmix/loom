//! `loom hook run <name>`: read one PreToolUse payload, run the guard, answer.
//!
//! Exit 0 allows (a warning or a pinned command rides on stdout), exit 2
//! blocks with the tag `[<guard>/<rule>]` starting the first stderr line.
//! Exit 1 would not block, so no failure path uses it. Nothing here logs:
//! `main` installs a stderr `tracing` subscriber, and a line before the tag
//! would break the stderr contract.

use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, PoisonError};

use serde_json::Value;

use super::block_ledger::{self, json_object, json_string, Entry, Row};
use super::context::Context;
use super::deadline::{Watchdog, GUARD_DEADLINE};
use super::payload;
use super::registry::interest::blocks_on_unparsed;
use super::registry::{self, Guard, OnBadPayload};
use super::verdict::{Block, Pinned, Unparsed, Verdict};

/// Serialises the panic-hook swap, which is process-global.
static PANIC_HOOK: Mutex<()> = Mutex::new(());

const BAD_PAYLOAD: &str = " LOOM: BLOCKED - tool call metadata could not be parsed (the hook input was empty or not a JSON object with a tool_name). Retry the call.";
const INTERNAL: &str = " LOOM: BLOCKED - the guard failed internally; retry the call.";
const OVERRAN: &str = " LOOM: BLOCKED - the guard ran past its deadline; retry the call.";

/// Run the guard `name` on the payload read from `stdin`; returns the exit
/// code. An unknown name allows, leaving stdin unread.
pub(crate) fn run(
    name: &str,
    stdin: impl Read + Send + 'static,
    env: &dyn Fn(&str) -> Option<String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let Some(guard) = registry::find(name) else {
        let _ = writeln!(
            err,
            "loom hook run: unknown hook {name:?}; allowing the call"
        );
        return 0;
    };
    run_guard(guard, stdin, env, out, err)
}

/// `run` for a resolved guard.
pub(super) fn run_guard(
    guard: &Guard,
    stdin: impl Read + Send + 'static,
    env: &dyn Fn(&str) -> Option<String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let required = guard
        .requires_env
        .iter()
        .all(|key| env(key).is_some_and(|value| !value.is_empty()));
    if !required {
        return 0;
    }
    let process_dir = std::env::current_dir().and_then(std::fs::canonicalize).ok();
    let lookup = Box::new(env);
    let Some(payload) = payload::read(stdin) else {
        let ctx = Context::new(lookup, Value::Null, process_dir);
        return bad_payload(guard, &ctx, err);
    };
    let ctx = Context::new(lookup, payload, process_dir);
    if !guard.handles(ctx.tool_name()) {
        return 0;
    }
    let watchdog = Watchdog::arm(GUARD_DEADLINE, overran(guard.name, &ctx));
    let checked = check_quietly(guard, &ctx);
    if !watchdog.answer() {
        // The expiry action exits; should it ever return, the call stays
        // refused.
        return 2;
    }
    match checked {
        Some(Ok(verdict)) => answer(guard.name, &ctx, verdict, out, err),
        Some(Err(Unparsed)) => refuse_unparsed(guard, &ctx, err),
        None => refuse(guard.name, &ctx, Block::new("internal", INTERNAL), err),
    }
}

/// Refuse a command the guard could not parse, when the command can reach one
/// of the guard's blocks; otherwise allow it silently.
fn refuse_unparsed(guard: &Guard, ctx: &Context, err: &mut dyn Write) -> i32 {
    if !blocks_on_unparsed(guard.name, ctx.command().unwrap_or("")) {
        return 0;
    }
    let reason = ctx.parse_error().map_or_else(
        || "a nested script was refused".to_string(),
        ToString::to_string,
    );
    let message = format!(
        " LOOM: BLOCKED - the command could not be parsed ({reason}). Fix the quoting and retry."
    );
    refuse(guard.name, ctx, Block::new("unparsed", message), err)
}

fn bad_payload(guard: &Guard, ctx: &Context, err: &mut dyn Write) -> i32 {
    if guard.on_bad_payload == OnBadPayload::Allow {
        return 0;
    }
    let block = Block::new("bad-payload", BAD_PAYLOAD)
        .with_tool("unknown")
        .with_subject("");
    refuse(guard.name, ctx, block, err)
}

/// What the watchdog does once the guard `name` overruns its deadline:
/// record the block, print its tag line and exit 2, whatever the guard's
/// bad-payload policy. Like a panic, an overrun means the guard never
/// judged the call, and only a block keeps it from running unjudged. The
/// line goes through a duplicate of the stderr descriptor: the guard's
/// thread may hold the stderr lock.
fn overran(name: &'static str, ctx: &Context) -> impl FnOnce() + Send + 'static {
    let row = Row {
        guard: name,
        rule: "internal",
        tool: ctx.tool_name(),
        subject: ctx.command().unwrap_or(""),
    };
    let entry = Entry::new(ctx, &row);
    move || {
        if let Ok(fd) = std::io::stderr().as_fd().try_clone_to_owned() {
            let _ = std::fs::File::from(fd)
                .write_all(format!("[{name}/internal]{OVERRAN}\n").as_bytes());
        }
        if let Some(entry) = entry {
            entry.append();
        }
        std::process::exit(2);
    }
}

/// The guard's verdict, or `None` when it panicked. The panic message is
/// silenced so nothing precedes the tag on stderr.
fn check_quietly(guard: &Guard, ctx: &Context) -> Option<Result<Verdict, Unparsed>> {
    let _swap = PANIC_HOOK.lock().unwrap_or_else(PoisonError::into_inner);
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let result = catch_unwind(AssertUnwindSafe(|| (guard.check)(ctx)));
    std::panic::set_hook(previous);
    result.ok()
}

fn answer(
    name: &str,
    ctx: &Context,
    verdict: Verdict,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    match verdict {
        Verdict::Allow => 0,
        Verdict::Warn(text) => {
            let context = format!("LOOM_HOOK_WARN: {text}");
            let output = hook_output(&[("additionalContext", json_string(&context))]);
            let _ = writeln!(out, "{output}");
            0
        }
        Verdict::Pinned(pinned) => {
            let _ = writeln!(out, "{}", pinned_output(ctx, &pinned));
            0
        }
        Verdict::Block(block) => refuse(name, ctx, block, err),
    }
}

/// Record the block and print its tag line; exit 2.
fn refuse(name: &str, ctx: &Context, block: Block, err: &mut dyn Write) -> i32 {
    let guard = block.guard.unwrap_or(name);
    let row = Row {
        guard,
        rule: block.rule,
        tool: block.tool.as_deref().unwrap_or("Bash"),
        subject: block
            .subject
            .as_deref()
            .unwrap_or_else(|| ctx.command().unwrap_or("")),
    };
    block_ledger::record(ctx, &row);
    let newline = if block.message.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    let _ = write!(err, "[{guard}/{}]{}{newline}", block.rule, block.message);
    2
}

/// The allow that replaces the command; only the payload's `timeout` and
/// `description` carry over, so `run_in_background` and sandbox overrides
/// never ride on an explicit allow.
fn pinned_output(ctx: &Context, pinned: &Pinned) -> String {
    let mut input = vec![("command", json_string(&pinned.command))];
    for key in ["timeout", "description"] {
        if let Some(value) = ctx.tool_input().get(key).filter(|v| !v.is_null()) {
            input.push((key, value.to_string()));
        }
    }
    hook_output(&[
        ("permissionDecision", json_string("allow")),
        ("permissionDecisionReason", json_string(&pinned.reason)),
        ("updatedInput", json_object(&input)),
        ("additionalContext", json_string(&pinned.context)),
    ])
}

/// `{"hookSpecificOutput":{"hookEventName":"PreToolUse", <fields>}}`.
fn hook_output(fields: &[(&str, String)]) -> String {
    let mut specific = vec![("hookEventName", json_string("PreToolUse"))];
    specific.extend(fields.iter().cloned());
    json_object(&[("hookSpecificOutput", json_object(&specific))])
}
