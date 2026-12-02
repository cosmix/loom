//! Pin stage completion to the trusted control binary.

mod detect;
mod heredoc;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use super::super::context::Context;
use super::super::control;
use super::super::verdict::{Block, Pinned, Unparsed, Verdict};
use super::heartbeat;
use detect::Attempt;

pub(crate) fn check(ctx: &Context) -> Result<Verdict, Unparsed> {
    check_with_resolver(ctx, |checkout| {
        control::resolve_trusted_loom(&control::default_candidates(ctx), Some(checkout))
    })
}

fn check_with_resolver(
    ctx: &Context,
    resolve: impl FnOnce(&Path) -> Option<PathBuf>,
) -> Result<Verdict, Unparsed> {
    if ctx.tool_name() != "Bash" {
        return Ok(Verdict::Allow);
    }
    let checkout = match control::worktree_root(ctx) {
        Some(root) => Some(root),
        None if confined_knowledge(ctx) => knowledge_checkout(ctx),
        None => return Ok(Verdict::Allow),
    };
    let stage = ctx.var("LOOM_STAGE_ID").unwrap_or_default();
    let session = ctx.var("LOOM_SESSION_ID").unwrap_or_default();
    if let Err(block) = control::check_ids(&stage, &session) {
        return Ok(Verdict::Block(block));
    }
    let raw = ctx.command().unwrap_or_default();
    let parsed = ctx.parse()?;
    let Some(attempt) = detect::completion(parsed).or_else(|| heredoc::completion(raw, parsed))
    else {
        return Ok(Verdict::Allow);
    };
    let Some(checkout) = checkout else {
        return Ok(Verdict::Block(control::control_error(
            "this knowledge session's LOOM_WORK_DIR names no loom state directory, so no loom binary can be trusted",
        )));
    };
    let Some(trusted) = resolve(&checkout) else {
        return Ok(Verdict::Block(control::control_error(
            "no trusted loom binary was found (LOOM_BIN or a fixed install location)",
        )));
    };
    Ok(completion_verdict(ctx, raw, &trusted, &stage, attempt))
}

fn confined_knowledge(ctx: &Context) -> bool {
    ctx.var("LOOM_SESSION_TYPE").as_deref() == Some("knowledge")
        && ctx.var("LOOM_SCRATCH_DIR").is_some()
}

fn knowledge_checkout(ctx: &Context) -> Option<PathBuf> {
    let work_dir = ctx.var("LOOM_WORK_DIR")?;
    let checkout = work_dir.strip_suffix("/.loom/work")?;
    checkout.starts_with('/').then(|| PathBuf::from(checkout))
}

fn completion_verdict(
    ctx: &Context,
    raw: &str,
    trusted: &Path,
    stage: &str,
    attempt: Attempt,
) -> Verdict {
    if control::carries_result(ctx) {
        return Verdict::Allow;
    }
    let trusted = trusted.to_string_lossy();
    let pinned = format!("{trusted} stage complete {stage}");
    let main = control::caller_is_main(ctx);
    if raw == pinned {
        if main {
            return pinned_allow(ctx, pinned, "loom: pinned completion command");
        }
        if !ctx.is_subagent() {
            heartbeat::write_completion(ctx);
        }
        return Verdict::Allow;
    }
    if main && rewrite_matches(raw, &trusted, stage) {
        return pinned_allow(
            ctx,
            pinned,
            "loom: completion rewritten to the pinned command",
        );
    }
    let reason = if raw == format!("loom stage complete {stage}") {
        format!("retry with the pinned command: {pinned}")
    } else {
        let detail = attempt.rejection_reason(raw, &trusted, stage);
        format!("completion must be one exact pinned command: {pinned} ({detail})")
    };
    Verdict::Block(Block::new(
        "not-pinned",
        format!(" LOOM_CONTROL_ERROR: {reason}"),
    ))
}

fn pinned_allow(ctx: &Context, command: String, reason: &str) -> Verdict {
    heartbeat::write_completion(ctx);
    Verdict::Pinned(Pinned {
        context: format!(
            "LOOM: ran the pinned completion command {command}; its output is not piped. Read the Host job line."
        ),
        command,
        reason: reason.into(),
    })
}

fn rewrite_matches(raw: &str, trusted: &str, stage: &str) -> bool {
    static REWRITE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r"\A[ \t]*([^ \t;&|<>()]+)[ \t]+stage[ \t]+complete[ \t]+([A-Za-z0-9_-]+)",
            r"(?:[ \t]+2[ \t]*>[ \t]*&[ \t]*1)?",
            r"(?:[ \t]*\|[ \t]*(?:tail|head)[ \t]+(?:-[0-9]+|-n[ \t]+[0-9]+))?[ \t]*\z"
        ))
        .expect("completion rewrite grammar")
    });
    !raw.contains(['\\', '\'', '"', '$', '`', '\n'])
        && REWRITE.captures(raw).is_some_and(|fields| {
            (&fields[1] == "loom" || &fields[1] == trusted) && &fields[2] == stage
        })
}
