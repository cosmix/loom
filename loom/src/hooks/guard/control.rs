//! Shared checks of the guards that pin a `loom` command: identity, the
//! trusted binary and the caller.

use std::fs;
use std::path::{Path, PathBuf};

use nix::unistd::{access, AccessFlags};

use super::context::{AgentVerdict, Context};
use super::stage_file::is_stage_id;
use super::verdict::Block;

/// Directories any process can write: a binary there is never trusted.
const SHARED_TMP: &[&str] = &["/tmp", "/private/tmp", "/var/tmp"];

/// The fail-closed refusal of a control guard.
pub(crate) fn control_error(reason: &str) -> Block {
    Block::new("control-error", format!(" LOOM_CONTROL_ERROR: {reason}"))
}

/// `LOOM_WORKTREE_PATH` when it is a loom worktree root,
/// `<repo>/.worktrees/<id>` (one trailing `/` allowed), anchored at the end:
/// a repository that itself lives under an outer `.worktrees/<id>/` does not
/// count.
pub(crate) fn worktree_root(ctx: &Context) -> Option<PathBuf> {
    let path = ctx.var("LOOM_WORKTREE_PATH")?;
    let trimmed = path.strip_suffix('/').unwrap_or(&path);
    let (head, id) = trimmed.rsplit_once('/')?;
    (!id.is_empty() && head.ends_with("/.worktrees")).then(|| PathBuf::from(&path))
}

/// The wrapper's stage and session ids, each `[A-Za-z0-9_-]+`.
pub(crate) fn check_ids(stage_id: &str, session_id: &str) -> Result<(), Block> {
    if !is_stage_id(stage_id) {
        return Err(control_error("invalid wrapper stage identity"));
    }
    if !is_stage_id(session_id) {
        return Err(control_error("invalid wrapper session identity"));
    }
    Ok(())
}

/// `candidate` resolved physically when it is an absolute, executable,
/// regular non-symlink file outside the shared temporary directories and
/// outside `checkout_root`, the checkout this session can write.
pub(crate) fn trusted_loom_candidate(
    candidate: &Path,
    checkout_root: Option<&Path>,
) -> Option<PathBuf> {
    if !candidate.is_absolute() {
        return None;
    }
    let meta = fs::symlink_metadata(candidate).ok()?;
    if !meta.file_type().is_file() || access(candidate, AccessFlags::X_OK).is_err() {
        return None;
    }
    let resolved = fs::canonicalize(candidate.parent()?)
        .ok()?
        .join(candidate.file_name()?);
    let mut forbidden: Vec<PathBuf> = SHARED_TMP.iter().map(PathBuf::from).collect();
    if let Some(root) = checkout_root {
        forbidden.push(root.to_path_buf());
        forbidden.extend(fs::canonicalize(root).ok());
    }
    if forbidden.iter().any(|dir| resolved.starts_with(dir)) {
        return None;
    }
    Some(resolved)
}

/// The binaries a control guard may trust, in order: `LOOM_BIN`, then the
/// fixed install locations. Unset variables are skipped.
pub(crate) fn default_candidates(ctx: &Context) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = ctx.var("LOOM_BIN").map(PathBuf::from).into_iter().collect();
    if let Some(home) = ctx.var("HOME") {
        candidates.push(Path::new(&home).join(".local/bin/loom"));
        candidates.push(Path::new(&home).join(".cargo/bin/loom"));
    }
    candidates.push(PathBuf::from("/usr/local/bin/loom"));
    candidates.push(PathBuf::from("/opt/homebrew/bin/loom"));
    candidates
}

/// The first of `candidates` that `trusted_loom_candidate` accepts.
pub(crate) fn resolve_trusted_loom(
    candidates: &[PathBuf],
    checkout_root: Option<&Path>,
) -> Option<PathBuf> {
    candidates
        .iter()
        .find_map(|candidate| trusted_loom_candidate(candidate, checkout_root))
}

/// The payload positively names the main agent, or names no transcript at
/// all and the process walk finds no subagent. Main is never granted by
/// elimination.
pub(crate) fn caller_is_main(ctx: &Context) -> bool {
    match ctx.agent_verdict() {
        AgentVerdict::Main => true,
        AgentVerdict::Subagent => false,
        AgentVerdict::Unknown => {
            let no_transcript = ctx.payload()["transcript_path"]
                .as_str()
                .is_none_or(str::is_empty);
            no_transcript && !ctx.is_subagent()
        }
    }
}

/// The payload carries a tool result: a stale PostToolUse registration,
/// which no PreToolUse guard serves.
pub(crate) fn carries_result(ctx: &Context) -> bool {
    let payload = ctx.payload();
    payload.get("tool_result").is_some() || payload.get("tool_response").is_some()
}
