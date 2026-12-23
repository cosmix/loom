//! Pin native worker commands to the trusted loom binary.

mod detect;
mod grammar;
#[cfg(test)]
mod provider_contract_tests;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use crate::hooks::guard::context::Context;
use crate::hooks::guard::control;
use crate::hooks::guard::verdict::{Block, Pinned, Unparsed, Verdict};

pub(crate) fn check(ctx: &Context) -> Result<Verdict, Unparsed> {
    check_with_resolver(ctx, |worktree| {
        control::resolve_trusted_loom(&control::default_candidates(ctx), Some(worktree))
    })
}

fn check_with_resolver(
    ctx: &Context,
    resolve: impl FnOnce(&Path) -> Option<PathBuf>,
) -> Result<Verdict, Unparsed> {
    if ctx.tool_name() != "Bash" {
        return Ok(Verdict::Allow);
    }
    let Some(worktree) = control::worktree_root(ctx) else {
        return Ok(Verdict::Allow);
    };
    let stage = ctx.var("LOOM_STAGE_ID").unwrap_or_default();
    let session = ctx.var("LOOM_SESSION_ID").unwrap_or_default();
    if let Err(block) = control::check_ids(&stage, &session) {
        return Ok(Verdict::Block(block));
    }
    // The pinned spelling refuses NUL bytes, so it reads them.
    let Some(raw) = ctx.raw_command() else {
        return Ok(Verdict::Allow);
    };
    let Some(attempt) = detect::worker_command(ctx, raw)? else {
        return Ok(Verdict::Allow);
    };
    if !control::caller_is_main(ctx) {
        return Ok(not_pinned(
            "only the stage's main agent may start, message or cancel a native worker",
        ));
    }
    let Some(binary) = resolve(&worktree) else {
        return Ok(Verdict::Block(control::control_error(
            "no trusted loom binary was found (LOOM_BIN or a fixed install location)",
        )));
    };
    Ok(pin(ctx, raw, &attempt, &binary))
}

fn pin(ctx: &Context, raw: &str, attempt: &detect::Attempt, binary: &Path) -> Verdict {
    let binary = binary.to_string_lossy();
    if !binary
        .strip_prefix('/')
        .is_some_and(|path| !path.is_empty() && path.bytes().all(grammar::word_byte))
    {
        return Verdict::Block(control::control_error(&format!(
            "the trusted loom binary path {binary} holds characters that would need shell quoting"
        )));
    }
    if control::carries_result(ctx) {
        return Verdict::Allow;
    }
    match grammar::pin(raw, &binary) {
        Ok(command) => Verdict::Pinned(Pinned {
            command,
            reason: "loom: native worker command pinned to the trusted loom binary".into(),
            context: "LOOM: ran the native worker command through the trusted loom binary. Wait for its request in your NEXT Bash call with the loom request status line it printed.".into(),
        }),
        Err(error) => {
            let reason = attempt.rejection_reason(raw, &binary).unwrap_or(error);
            not_pinned(&format!(
                "a native worker command must be one exact spelling: loom subagents start|message|cancel followed by --flag value pairs (start also takes a bare --mechanical) and at most one trailing 2>&1 ({reason})"
            ))
        }
    }
}

fn not_pinned(reason: &str) -> Verdict {
    Verdict::Block(Block::new(
        "not-pinned",
        format!(" LOOM_CONTROL_ERROR: {reason}"),
    ))
}

#[cfg(test)]
mod fix_request_contract_tests;
