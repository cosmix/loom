use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::hooks::guard::context::Context;

pub(crate) fn current_worktree(ctx: &Context<'_>) -> Option<PathBuf> {
    // The logical directory counts first: a symlink inside the worktree that
    // leads outside it must not switch containment off.
    let located = logical_dir(ctx)
        .and_then(|dir| enclosing_worktree(&dir))
        .or_else(|| ctx.process_dir().and_then(enclosing_worktree));
    if located.is_some() {
        return located;
    }

    let inherited = ctx.var("LOOM_WORKTREE_PATH")?;
    let root = Path::new(inherited.strip_suffix('/').unwrap_or(&inherited));
    let (_, _, is_root) = split_worktree(root)?;
    (is_root && root.is_dir() && ctx.in_live_session()).then(|| root.to_path_buf())
}

/// `PWD`, when it is absolute and names the process directory: an inherited
/// value that points anywhere else is stale.
fn logical_dir(ctx: &Context<'_>) -> Option<PathBuf> {
    let logical = PathBuf::from(ctx.var("PWD")?);
    let physical = fs::canonicalize(&logical).ok()?;
    (logical.is_absolute() && ctx.process_dir() == Some(physical.as_path())).then_some(logical)
}

fn enclosing_worktree(dir: &Path) -> Option<PathBuf> {
    if !dir.is_absolute() {
        return None;
    }
    let (repo, id, _) = split_worktree(dir)?;
    Some(repo.join(".worktrees").join(id))
}

pub(super) fn split_worktree(path: &Path) -> Option<(&Path, &OsStr, bool)> {
    let path = path.as_os_str().as_bytes();
    let marker = b"/.worktrees/";
    let (index, id, tail) = path
        .windows(marker.len())
        .enumerate()
        .rev()
        .filter(|&(_, bytes)| bytes == marker)
        .find_map(|(index, _)| {
            let suffix = &path[index + marker.len()..];
            let end = suffix
                .iter()
                .position(|&b| b == b'/')
                .unwrap_or(suffix.len());
            (end != 0).then(|| (index, &suffix[..end], &suffix[end..]))
        })?;
    let repo = Path::new(OsStr::from_bytes(&path[..index.max(1)]));
    Some((repo, OsStr::from_bytes(id), tail.is_empty()))
}
