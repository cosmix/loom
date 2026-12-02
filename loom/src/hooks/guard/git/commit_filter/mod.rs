//! Commit ownership and attribution checks.

mod attribution;
#[cfg(test)]
mod entry_tests;
#[cfg(test)]
mod scratch_tests;
#[cfg(test)]
mod tests;

use std::sync::LazyLock;

use regex::Regex;

use crate::hooks::guard::context::Context;
use crate::hooks::guard::paths::git_target;
use crate::hooks::guard::verdict::{Block, Unparsed, Verdict};
use crate::parser::shell_lex::{Command, Parsed};

const GATE_VAR: &str = "LOOM_MAIN_AGENT_PID";

static EVAL_TARGET: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(^|[\s;&|("'])git(\s|$)|loom\s+stage\s+complete"#)
        .expect("valid eval target pattern")
});

static GIT_ASSIGNMENT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^[A-Za-z_][A-Za-z0-9_]*=["']?(git|commit)["']?$"#)
        .expect("valid git assignment pattern")
});

pub(crate) fn check(ctx: &Context<'_>) -> Result<Verdict, Unparsed> {
    let Some(command) = ctx.command().filter(|_| ctx.tool_name() == "Bash") else {
        return Ok(Verdict::Allow);
    };
    let parsed = ctx.parse()?;
    if let Some(reason) = isolation_bypass(parsed) {
        return Ok(Verdict::Block(Block::new(
            "isolation-bypass",
            isolation_message(reason),
        )));
    }

    let git_commit = git_target::runs_commit(parsed);
    let stage_commit = runs_stage(parsed, "commit");
    let subagent = ctx.is_subagent();
    let session_commit = git_commit && in_stage_session(ctx);
    let subagent_git = subagent && (git_commit || parsed.commands.iter().any(adds_all));
    let scratch_only =
        (session_commit || subagent_git) && git_target::targets_scratch_only(ctx, parsed);

    if subagent {
        if (subagent_git && !scratch_only) || stage_commit || indirection_intent(parsed) {
            return Ok(Verdict::Block(Block::new("subagent-git", SUBAGENT_GIT)));
        }
        if runs_stage(parsed, "complete") {
            return Ok(Verdict::Block(Block::new(
                "subagent-complete",
                SUBAGENT_COMPLETE,
            )));
        }
    }
    if session_commit && !scratch_only {
        return Ok(Verdict::Block(Block::new("no-git-commit", NO_GIT_COMMIT)));
    }
    if git_commit || stage_commit {
        return Ok(attribution::check(command).map_or(Verdict::Allow, Verdict::Block));
    }
    Ok(Verdict::Allow)
}

fn isolation_bypass(parsed: &Parsed) -> Option<&'static str> {
    if parsed.commands.iter().any(unsets_gate) {
        Some("unsetting LOOM_MAIN_AGENT_PID (the subagent-detection gate)")
    } else if parsed
        .commands
        .iter()
        .any(|command| command.invokes("eval"))
        && EVAL_TARGET.is_match(&strip_embedded_content(parsed))
    {
        Some("wrapping git/loom in eval (hides the command from isolation checks)")
    } else {
        None
    }
}

fn unsets_gate(command: &Command) -> bool {
    (command.invokes("unset") && command.has_arg(GATE_VAR))
        || command
            .words
            .windows(2)
            .any(|pair| pair[0].value == "-u" && pair[1].value == GATE_VAR)
}

fn strip_embedded_content(parsed: &Parsed) -> String {
    let mut words = parsed.commands.iter().flat_map(|command| &command.words);
    let mut stripped = Vec::new();
    while let Some(word) = words.next() {
        if matches!(word.value.as_str(), "-m" | "--message") {
            words.next();
        }
        if !word.value.starts_with("--message=") {
            stripped.push(word.raw.as_str());
        }
    }
    stripped.join(" ")
}

fn adds_all(command: &Command) -> bool {
    command.invokes("git")
        && ["-A", "--all", "."]
            .into_iter()
            .any(|arg| command.has_arg_pair("add", arg))
}

fn runs_stage(parsed: &Parsed, verb: &str) -> bool {
    parsed
        .commands
        .iter()
        .any(|command| command.invokes("loom") && command.has_arg_pair("stage", verb))
}

fn indirection_intent(parsed: &Parsed) -> bool {
    parsed.has_plain_word(|word| GIT_ASSIGNMENT.is_match(word))
        && parsed.has_plain_word(|word| word.contains('$'))
}

fn in_stage_session(ctx: &Context<'_>) -> bool {
    ctx.var("LOOM_STAGE_ID").is_some()
        && ctx.var("LOOM_SESSION_ID").is_some()
        && ctx.var("LOOM_HOOK_CONTEXT").as_deref() != Some("1")
}

const SUBAGENT_GIT: &str = r#" ⛔ BLOCKED: Subagent attempting git operation.

You are a SUBAGENT (spawned via Task tool). Per CLAUDE.md rules:
- NEVER run `git commit` - only the main agent commits
- NEVER run `loom stage commit` - only the main agent commits
- NEVER run `git add -A` or `git add .` - main agent handles staging

Your job is to:
1. Write code to your assigned files
2. Run the tests for the code you wrote and its module (`cargo test <filter>`,
   `cargo test --test <name>`) - never the full suite, the stage's gate runs it
3. Report what you changed, and what you did NOT verify
4. Let the main agent handle ALL git operations and the full verification run

The main agent will commit your work after all subagents complete.
"#;

const SUBAGENT_COMPLETE: &str = r#" ⛔ BLOCKED: Subagent attempting to complete stage.

You are a SUBAGENT (spawned via Task tool). Per CLAUDE.md rules:
- NEVER run `loom stage complete` - only the main agent completes stages

Your job is to:
1. Complete your assigned work
2. Report results back to the main agent
3. Let the main agent handle stage completion

The main agent will complete the stage after all subagents finish.
"#;

const NO_GIT_COMMIT: &str = r#" ⛔ BLOCKED: no git commit in a loom stage session.

Commit with `git add <specific-files>` then `loom stage commit <stage-id> -m "type(scope): description"`, and wait for it with `loom request status <id> --wait 90`; never run `git commit`.
"#;

fn isolation_message(reason: &str) -> String {
    format!(
        r#" ⛔ BLOCKED: git/loom command uses an isolation-bypass pattern.
Reason: {reason}

Run git/loom directly, without env -u / unset / eval wrappers. The main agent
owns all commits and stage completion (CLAUDE.md rule 5); bypassing the guard
causes lost work and broken attribution.
"#
    )
}
