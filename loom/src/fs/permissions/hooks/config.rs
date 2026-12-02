use anyhow::Result;
use serde_json::{json, Value};
use std::io;
use std::path::{Path, PathBuf};

use super::loom_bin;

/// How one registration runs.
#[derive(Debug, Clone, Copy)]
pub(in crate::fs::permissions) enum Handler {
    /// A script in the hooks directory.
    Script(&'static str),
    /// A guard built into the loom binary: the arguments the binary takes.
    Loom(&'static str),
}

use Handler::{Loom, Script};

/// What precedes a guard's name in [`Handler::Loom`] arguments.
const RUN_PREFIX: &str = "hook run ";

/// The registrations, with every guard run by the running loom binary.
pub(super) fn build(hooks_dir: &str) -> Result<Value> {
    build_from(hooks_dir, std::env::current_exe())
}

/// [`build`] from the answer of `current_exe`; an unusable one is an error and
/// registers nothing.
pub(super) fn build_from(hooks_dir: &str, exe: io::Result<PathBuf>) -> Result<Value> {
    Ok(build_with(hooks_dir, &loom_bin::resolve(exe)?))
}

/// The registrations, with every guard run by `loom_bin`.
pub(in crate::fs::permissions) fn build_with(hooks_dir: &str, loom_bin: &Path) -> Value {
    json!({
        "PreToolUse": pre_tool_hooks(hooks_dir, loom_bin),
        "PostToolUse": [
            script_hook(hooks_dir, "AskUserQuestion", "ask-user-post.sh"),
            script_hook(hooks_dir, "Bash", "codex-forward-result.sh"),
        ],
        "Stop": [
            script_hook(hooks_dir, "*", "commit-guard.sh"),
            script_hook(hooks_dir, "*", "loom-relay-stop.sh"),
        ],
        "UserPromptSubmit": [
            script_hook(hooks_dir, "*", "skill-trigger.sh"),
            script_hook(hooks_dir, "*", "user-prompt-context.sh"),
        ],
        "SessionStart": [script_hook(hooks_dir, "*", "knowledge-orient.sh")],
    })
}

/// The name of every guard the table registers.
pub(super) fn guard_names() -> impl Iterator<Item = &'static str> {
    PRE_TOOL_HOOKS
        .iter()
        .filter_map(|(_, handler)| match handler {
            Loom(arguments) => arguments.strip_prefix(RUN_PREFIX),
            Script(_) => None,
        })
}

/// The shell command running `loom_bin` with `arguments`.
pub(in crate::fs::permissions) fn loom_command(loom_bin: &Path, arguments: &str) -> String {
    let program = shell_escape::escape(loom_bin.to_string_lossy());
    format!("{program} {arguments}")
}

/// Matchers are exact tool names, so every write-tool guard must name each
/// write tool explicitly. `MultiEdit` mutates files exactly as `Edit` does and
/// carries the same `tool_input.file_path`, so it is registered alongside every
/// `Edit` entry below - an unpaired `Edit` entry is a guard MultiEdit bypasses.
///
/// The same reasoning puts `SendMessage` under `codex-forward-guard.sh`: a
/// forwarder that relays codex's output through a message and ends its turn
/// with a summary strips the `--- LOOM-CODEX-EVIDENCE ---` trailer from the
/// report the orchestrator actually harvests (observed 2026-09-02).
///
/// `Monitor` and `PowerShell` run `tool_input.command` as `Bash` does, so a
/// minted invocation id quoted there is refused too. Capsule sessions deny both
/// tools (`SESSION_TOOL_DENIES`); this covers an operator's own session.
const PRE_TOOL_HOOKS: &[(&str, Handler)] = &[
    ("AskUserQuestion", Script("ask-user-pre.sh")),
    ("Bash", Loom("hook run prefer-modern-tools")),
    ("Bash", Loom("hook run commit-filter")),
    ("Bash", Loom("hook run subagent-verify-guard")),
    ("Bash", Loom("hook run git-add-guard")),
    ("Bash", Loom("hook run worktree-isolation")),
    ("Edit", Script("worktree-file-guard.sh")),
    ("MultiEdit", Script("worktree-file-guard.sh")),
    ("Write", Script("worktree-file-guard.sh")),
    ("NotebookEdit", Script("worktree-file-guard.sh")),
    ("Edit", Script("plans-path-guard.sh")),
    ("MultiEdit", Script("plans-path-guard.sh")),
    ("Write", Script("plans-path-guard.sh")),
    ("Read", Script("worktree-file-guard.sh")),
    ("Glob", Script("worktree-file-guard.sh")),
    ("Grep", Script("worktree-file-guard.sh")),
    ("Read", Script("credential-guard.sh")),
    ("Glob", Script("credential-guard.sh")),
    ("Grep", Script("credential-guard.sh")),
    ("Edit", Script("credential-guard.sh")),
    ("MultiEdit", Script("credential-guard.sh")),
    ("Write", Script("credential-guard.sh")),
    ("NotebookEdit", Script("credential-guard.sh")),
    ("Bash", Script("no-preexisting-failures.sh")),
    ("Write", Script("no-preexisting-failures.sh")),
    ("Edit", Script("no-preexisting-failures.sh")),
    ("MultiEdit", Script("no-preexisting-failures.sh")),
    ("Bash", Script("codex-forward-guard.sh")),
    ("Monitor", Script("codex-forward-guard.sh")),
    ("PowerShell", Script("codex-forward-guard.sh")),
    ("Bash", Loom("hook run loom-control-complete")),
    ("Bash", Loom("hook run loom-control-subagents")),
    ("Bash", Loom("hook run loom-relay-guard")),
    ("Edit", Script("codex-forward-guard.sh")),
    ("MultiEdit", Script("codex-forward-guard.sh")),
    ("Write", Script("codex-forward-guard.sh")),
    ("NotebookEdit", Script("codex-forward-guard.sh")),
    ("Read", Script("codex-forward-guard.sh")),
    ("Task", Script("codex-forward-guard.sh")),
    ("Agent", Script("codex-forward-guard.sh")),
    ("SendMessage", Script("codex-forward-guard.sh")),
    ("Task", Script("spawn-guard.sh")),
    ("Agent", Script("spawn-guard.sh")),
    ("Read", Script("read-guard.sh")),
    ("Bash", Loom("hook run poll-guard")),
    ("Write", Script("stage-terminal-guard.sh")),
    ("Edit", Script("stage-terminal-guard.sh")),
    ("MultiEdit", Script("stage-terminal-guard.sh")),
    ("NotebookEdit", Script("stage-terminal-guard.sh")),
    ("Task", Script("stage-terminal-guard.sh")),
    ("Agent", Script("stage-terminal-guard.sh")),
];

fn pre_tool_hooks(hooks_dir: &str, loom_bin: &Path) -> Vec<Value> {
    PRE_TOOL_HOOKS
        .iter()
        .map(|(matcher, handler)| match handler {
            Script(script) => script_hook(hooks_dir, matcher, script),
            Loom(arguments) => hook(matcher, loom_command(loom_bin, arguments)),
        })
        .collect()
}

/// Claude Code runs a hook's command through a shell, so a hooks directory with
/// a space or other metacharacter is quoted into one word. The unexpanded
/// `~/...` default stays bare for that shell to expand the tilde.
fn script_hook(hooks_dir: &str, matcher: &str, script: &str) -> Value {
    let path = format!("{hooks_dir}/{script}");
    let command = if path.starts_with("~/") {
        path
    } else {
        shell_escape::escape(path.into()).into_owned()
    };
    hook(matcher, command)
}

fn hook(matcher: &str, command: String) -> Value {
    json!({
        "matcher": matcher,
        "hooks": [{"type": "command", "command": command}],
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_registered_guard_is_built_into_the_binary() {
        let names: Vec<&str> = super::guard_names().collect();
        assert_eq!(names.len(), 9, "{names:?}");
        for name in names {
            assert!(
                crate::hooks::guard::registry::find(name).is_some(),
                "no built-in guard named {name}"
            );
        }
    }
}
