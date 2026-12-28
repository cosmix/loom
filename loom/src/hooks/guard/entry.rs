//! `loom hook run <name>`: read one PreToolUse payload, run the guard, answer.
//!
//! Exit 0 allows (a warning or a pinned command rides on stdout), exit 2
//! blocks with the tag `[<guard>/<rule>]` starting the first stderr line.
//! Exit 1 would not block, so no failure path uses it. Nothing here logs:
//! `main` installs a stderr `tracing` subscriber, and a line before the tag
//! would break the stderr contract.
//!
//! agy reads no exit code and no stderr, so under `Wire::Agy` a refusal is
//! `agy::deny` on stdout with exit 0, and one deadline spans the invocation.

use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use serde_json::Value;

use super::agy;
pub(crate) use super::agy::{inject, read_event, working_dir};
use super::block_ledger::{self, json_object, json_string, Entry, Row};
use super::context::Context;
pub(crate) use super::deadline::AGY_DEADLINE;
use super::deadline::{Watchdog, GUARD_DEADLINE};
use super::files::sensitive;
use super::payload;
use super::registry::interest::blocks_on_unparsed;
use super::registry::{self, Guard, OnBadPayload};
use super::verdict::{Block, Pinned, Unparsed, Verdict};

/// Serialises the panic-hook swap, which is process-global.
static PANIC_HOOK: Mutex<()> = Mutex::new(());

const BAD_PAYLOAD: &str = " LOOM: BLOCKED - tool call metadata could not be parsed (the hook input was empty or not a JSON object with a tool_name). Retry the call.";
const INTERNAL: &str = " LOOM: BLOCKED - the guard failed internally; retry the call.";
const OVERRAN: &str = " LOOM: BLOCKED - the guard ran past its deadline; retry the call.";

/// How a refusal reaches the CLI that ran the hook.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wire {
    /// Claude Code and Codex: a tagged stderr line and exit 2.
    Hook,
    /// agy: a JSON object on stdout and exit 0.
    Agy,
}

impl Wire {
    fn refusal_code(self) -> i32 {
        match self {
            Wire::Hook => 2,
            Wire::Agy => 0,
        }
    }

    /// The refusal `message` under its `[<guard>/<rule>]` tag, as this CLI
    /// reads it, ending with a newline.
    pub(super) fn refusal(self, guard: &str, rule: &str, message: &str) -> String {
        let text = format!("[{guard}/{rule}]{message}");
        match self {
            Wire::Hook if text.ends_with('\n') => text,
            Wire::Hook => format!("{text}\n"),
            Wire::Agy => format!("{}\n", agy::deny(&text)),
        }
    }
}

/// The ledger row of the call being judged, for the watchdog to append.
pub(super) type Judged = Arc<Mutex<Option<Entry>>>;

/// Where the answer goes.
struct Reply<'w> {
    wire: Wire,
    out: &'w mut dyn Write,
    err: &'w mut dyn Write,
    /// Set when one watchdog spans the whole invocation; without it each
    /// call is judged under its own.
    judged: Option<&'w Judged>,
}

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

/// The guards that answer agy. The two that only ever advise,
/// `prefer-modern-tools` and `no-preexisting-failures`, are not among them:
/// agy has no way to add a note without blocking.
pub(crate) const AGY_GUARDS: &[&str] = &[
    sensitive::NAME,
    "commit-filter",
    "git-add-guard",
    "worktree-isolation",
    "poll-guard",
];

/// Whether the guard `name` answers agy.
pub(crate) fn speaks_agy(name: &str) -> bool {
    AGY_GUARDS.contains(&name)
}

/// Run the guard `name`, one of [`AGY_GUARDS`], on an agy payload.
pub(crate) fn run_agy_guard(
    name: &str,
    stdin: impl Read + Send + 'static,
    env: &dyn Fn(&str) -> Option<String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let Some(guard) = registry::find(name).filter(|guard| speaks_agy(guard.name)) else {
        return 0;
    };
    let judged = Judged::default();
    let expiry = overran(guard.name, Wire::Agy, Arc::clone(&judged));
    let watchdog = Watchdog::arm(AGY_DEADLINE, expiry);
    serve_agy(guard, stdin, env, out, err, watchdog, &judged)
}

/// `serve` on an agy payload under the one `watchdog`. The answer is held back
/// until the guard claims it, so an expiry never adds to a half-written one.
pub(super) fn serve_agy(
    guard: &Guard,
    stdin: impl Read + Send + 'static,
    env: &dyn Fn(&str) -> Option<String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
    watchdog: Watchdog,
    judged: &Judged,
) -> i32 {
    let mut answer = Vec::new();
    let reply = Reply {
        wire: Wire::Agy,
        out: &mut answer,
        err,
        judged: Some(judged),
    };
    let code = serve(guard, || agy::read(stdin), env, reply);
    if watchdog.answer() {
        let _ = out.write_all(&answer);
    }
    code
}

/// The sensitive-files guard on an agy payload.
#[cfg(test)]
pub(crate) fn run_agy(
    stdin: impl Read + Send + 'static,
    env: &dyn Fn(&str) -> Option<String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    run_agy_guard(sensitive::NAME, stdin, env, out, err)
}

/// `run` for a resolved guard.
pub(super) fn run_guard(
    guard: &Guard,
    stdin: impl Read + Send + 'static,
    env: &dyn Fn(&str) -> Option<String>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let reply = Reply {
        wire: Wire::Hook,
        out,
        err,
        judged: None,
    };
    serve(guard, || Some(vec![payload::read(stdin)?]), env, reply)
}

/// Judge each payload `read` gives, up to the first refusal.
fn serve(
    guard: &Guard,
    read: impl FnOnce() -> Option<Vec<Value>>,
    env: &dyn Fn(&str) -> Option<String>,
    mut reply: Reply,
) -> i32 {
    let required = guard
        .requires_env
        .iter()
        .all(|key| env(key).is_some_and(|value| !value.is_empty()));
    if !required {
        return 0;
    }
    let hook_dir = std::env::current_dir().and_then(std::fs::canonicalize).ok();
    let wire = reply.wire;
    let context = |payload: Value| {
        let dir = call_dir(wire, &payload, &hook_dir);
        Context::new(Box::new(env), payload, dir)
    };
    let refused = match read() {
        None => bad_payload(guard, &context(Value::Null), &mut reply),
        Some(payloads) => payloads
            .into_iter()
            .any(|payload| judge(guard, &context(payload), &mut reply)),
    };
    if refused {
        reply.wire.refusal_code()
    } else {
        0
    }
}

/// The directory the guards take for the process's own. Claude Code and Codex
/// run a hook in the project; agy runs it beside `hooks.json`, so there the
/// payload's `cwd` stands in.
fn call_dir(wire: Wire, payload: &Value, hook_dir: &Option<PathBuf>) -> Option<PathBuf> {
    match wire {
        Wire::Hook => hook_dir.clone(),
        Wire::Agy => payload["cwd"]
            .as_str()
            .filter(|dir| Path::new(dir).is_absolute())
            .and_then(|dir| std::fs::canonicalize(dir).ok()),
    }
}

/// Run the guard on one call and write its answer; whether it refused.
fn judge(guard: &Guard, ctx: &Context, reply: &mut Reply) -> bool {
    if !guard.handles(ctx.tool_name()) {
        return false;
    }
    let watchdog = watch(guard.name, ctx, reply);
    let checked = check_quietly(guard, ctx);
    if watchdog.is_some_and(|watchdog| !watchdog.answer()) {
        // The expiry action wrote the refusal and exits; should it ever
        // return, the call stays refused.
        return true;
    }
    match checked {
        Some(Ok(verdict)) => answer(guard.name, ctx, verdict, reply),
        Some(Err(Unparsed)) => refuse_unparsed(guard, ctx, reply),
        None => refuse(guard.name, ctx, Block::new("internal", INTERNAL), reply),
    }
}

/// Refuse a command the guard could not parse, when the command can reach one
/// of the guard's blocks; otherwise allow it silently.
fn refuse_unparsed(guard: &Guard, ctx: &Context, reply: &mut Reply) -> bool {
    if !blocks_on_unparsed(guard.name, ctx.command().unwrap_or("")) {
        return false;
    }
    let reason = ctx.parse_error().map_or_else(
        || "a nested script was refused".to_string(),
        ToString::to_string,
    );
    let message = format!(
        " LOOM: BLOCKED - the command could not be parsed ({reason}). Fix the quoting and retry."
    );
    refuse(guard.name, ctx, Block::new("unparsed", message), reply)
}

fn bad_payload(guard: &Guard, ctx: &Context, reply: &mut Reply) -> bool {
    if guard.on_bad_payload == OnBadPayload::Allow {
        return false;
    }
    let block = Block::new("bad-payload", BAD_PAYLOAD)
        .with_tool("unknown")
        .with_subject("");
    refuse(guard.name, ctx, block, reply)
}

/// Put the call under a deadline: note its ledger row for the invocation's
/// watchdog, or arm the call's own.
fn watch(name: &'static str, ctx: &Context, reply: &Reply) -> Option<Watchdog> {
    let row = Row {
        guard: name,
        rule: "internal",
        tool: ctx.tool_name(),
        subject: ctx.command().unwrap_or(""),
    };
    let entry = Entry::new(ctx, &row);
    if let Some(judged) = reply.judged {
        *judged.lock().unwrap_or_else(PoisonError::into_inner) = entry;
        return None;
    }
    let expiry = overran(name, reply.wire, Arc::new(Mutex::new(entry)));
    Some(Watchdog::arm(GUARD_DEADLINE, expiry))
}

/// What the watchdog does once the guard `name` overruns its deadline:
/// record the block, print the refusal and exit with its code, whatever the
/// guard's bad-payload policy. Like a panic, an overrun means the guard never
/// judged the call, and only a block keeps it from running unjudged. The
/// text goes through a duplicate of the descriptor: the guard's thread may
/// hold the stream's lock.
fn overran(name: &'static str, wire: Wire, judged: Judged) -> impl FnOnce() + Send + 'static {
    move || {
        let descriptor = match wire {
            Wire::Hook => std::io::stderr().as_fd().try_clone_to_owned(),
            Wire::Agy => std::io::stdout().as_fd().try_clone_to_owned(),
        };
        if let Ok(fd) = descriptor {
            let text = wire.refusal(name, "internal", OVERRAN);
            let _ = std::fs::File::from(fd).write_all(text.as_bytes());
        }
        let entry = judged.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some(entry) = entry {
            entry.append();
        }
        std::process::exit(wire.refusal_code());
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

/// Write `verdict`; whether it is a refusal. A warning and a pinned command are
/// Claude Code's format, and agy takes neither: it prints nothing, which
/// leaves the call to agy's own checks.
fn answer(name: &str, ctx: &Context, verdict: Verdict, reply: &mut Reply) -> bool {
    match verdict {
        Verdict::Allow => false,
        Verdict::Warn(_) | Verdict::Pinned(_) if reply.wire == Wire::Agy => false,
        Verdict::Warn(text) => {
            let context = format!("LOOM_HOOK_WARN: {text}");
            let output = hook_output(&[("additionalContext", json_string(&context))]);
            let _ = writeln!(reply.out, "{output}");
            false
        }
        Verdict::Pinned(pinned) => {
            let _ = writeln!(reply.out, "{}", pinned_output(ctx, &pinned));
            false
        }
        Verdict::Block(block) => refuse(name, ctx, block, reply),
    }
}

/// Record the block and write the refusal; always true.
fn refuse(name: &str, ctx: &Context, block: Block, reply: &mut Reply) -> bool {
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
    let text = reply.wire.refusal(guard, block.rule, &block.message);
    let stream = match reply.wire {
        Wire::Hook => &mut reply.err,
        Wire::Agy => &mut reply.out,
    };
    let _ = stream.write_all(text.as_bytes());
    true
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
