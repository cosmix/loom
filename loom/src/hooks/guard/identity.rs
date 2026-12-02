//! Who is calling: the payload's own fields first, the process tree after.
//!
//! The payload is written by Claude Code, which the agent cannot forge. A
//! subagent's payload carries `agent_type` or a transcript under
//! `subagents/`; the main agent's transcript is `<session_id>.jsonl`. Any
//! other shape is unknown, never main by elimination: an unrecognised
//! subagent layout must fall to the process-tree walk rather than pass.

use std::time::Duration;

use serde_json::Value;

use super::context::{AgentVerdict, Ancestry, Context};
use crate::process::{run_bounded, BoundedOutput};

/// How long one `ps` lookup may take.
const PS_DEADLINE: Duration = Duration::from_secs(1);

pub(super) fn payload_verdict(payload: &Value) -> AgentVerdict {
    let field = |key: &str| payload[key].as_str().unwrap_or("");
    if !field("agent_type").is_empty() {
        return AgentVerdict::Subagent;
    }
    let transcript = field("transcript_path");
    if is_subagent_transcript(transcript) {
        return AgentVerdict::Subagent;
    }
    let session = field("session_id");
    let main_shaped = !transcript.is_empty()
        && !session.is_empty()
        && !transcript.contains("/subagents/")
        && transcript.rsplit('/').next() == Some(&format!("{session}.jsonl"));
    if main_shaped {
        AgentVerdict::Main
    } else {
        AgentVerdict::Unknown
    }
}

/// The shell glob `*/subagents/agent-*.jsonl`, whose `*` also matches `/`.
fn is_subagent_transcript(path: &str) -> bool {
    const MIDDLE: &str = "/subagents/agent-";
    const SUFFIX: &str = ".jsonl";
    path.find(MIDDLE)
        .is_some_and(|i| path.ends_with(SUFFIX) && path.len() >= i + MIDDLE.len() + SUFFIX.len())
}

/// Whether `LOOM_MAIN_AGENT_PID` is in the hook's ancestor chain.
pub(super) fn main_agent_ancestry(ctx: &Context) -> Ancestry {
    let Some(raw) = ctx.var("LOOM_MAIN_AGENT_PID") else {
        return Ancestry::No;
    };
    // A value that is no pid is never found, as the shell's string compare.
    let target = raw.parse::<u32>().ok();
    let me = std::process::id();
    if parent_pid(ctx, me).is_none() {
        return Ancestry::Unknown;
    }
    let mut current = Some(me);
    while let Some(pid) = current.filter(|&pid| pid > 1) {
        if Some(pid) == target {
            return Ancestry::Yes;
        }
        current = parent_pid(ctx, pid);
    }
    Ancestry::No
}

/// Whether `LOOM_MAIN_AGENT_PID` names a process this hook may signal.
pub(super) fn main_pid_signalable(ctx: &Context) -> bool {
    let Some(pid) = ctx
        .var("LOOM_MAIN_AGENT_PID")
        .and_then(|v| v.parse::<i32>().ok())
    else {
        return false;
    };
    pid > 0 && nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None).is_ok()
}

/// The process-tree fallback: a Claude process lies between the nearest
/// Claude ancestor and the main agent's.
pub(super) fn process_tree_says_subagent(ctx: &Context) -> bool {
    let Some(main) = ctx.var("LOOM_MAIN_AGENT_PID") else {
        return false;
    };
    let main = main.parse::<u32>().ok();
    let Some(nearest) = nearest_claude_ancestor(ctx) else {
        return false;
    };
    if Some(nearest) == main {
        return false;
    }
    claude_processes_between(ctx, nearest, main) != Some(0)
}

fn nearest_claude_ancestor(ctx: &Context) -> Option<u32> {
    let mut current = Some(std::process::id());
    while let Some(pid) = current.filter(|&pid| pid > 1) {
        if cmdline_is_claude(&cmdline(ctx, pid)) {
            return Some(pid);
        }
        current = parent_pid(ctx, pid);
    }
    None
}

/// Claude processes strictly above `start` up to `end`; `None` when `end` is
/// not an ancestor of `start`.
fn claude_processes_between(ctx: &Context, start: u32, end: Option<u32>) -> Option<usize> {
    let mut count = 0;
    let mut current = parent_pid(ctx, start);
    while let Some(pid) = current.filter(|&pid| pid > 1) {
        if Some(pid) == end {
            return Some(count);
        }
        if cmdline_is_claude(&cmdline(ctx, pid)) {
            count += 1;
        }
        current = parent_pid(ctx, pid);
    }
    None
}

/// Whether a command line names Claude Code itself: only its first two words
/// count, and a `.claude/hooks` script never does.
pub(super) fn cmdline_is_claude(cmdline: &str) -> bool {
    let head = cmdline
        .split_whitespace()
        .take(2)
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    !head.contains(".claude/hooks") && head.contains("claude")
}

fn parent_pid(ctx: &Context, pid: u32) -> Option<u32> {
    let text = match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        // The command name in parentheses may hold spaces: read after it.
        Ok(stat) => stat
            .rsplit_once(')')?
            .1
            .split_whitespace()
            .nth(1)?
            .to_string(),
        Err(_) => ps(ctx, &["-o", "ppid=", "-p", &pid.to_string()])?,
    };
    text.trim().parse().ok()
}

fn cmdline(ctx: &Context, pid: u32) -> String {
    match std::fs::read(format!("/proc/{pid}/cmdline")) {
        Ok(raw) => String::from_utf8_lossy(&raw).replace('\0', " "),
        Err(_) => ps(ctx, &["-o", "command=", "-p", &pid.to_string()]).unwrap_or_default(),
    }
}

/// `ps <args>` from the hook PATH, bounded; `None` when it cannot run or
/// prints nothing.
fn ps(ctx: &Context, args: &[&str]) -> Option<String> {
    let mut process = ctx.command_for("ps")?;
    process.args(args);
    match run_bounded(&mut process, PS_DEADLINE).ok()? {
        BoundedOutput::Completed(output) if output.status.success() => {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            (!text.is_empty()).then_some(text)
        }
        _ => None,
    }
}
