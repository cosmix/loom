//! Proof that an in-process `loom stage commit` runs in the operator's shell.

use std::path::Path;

use anyhow::{bail, Context, Result};

use crate::fs::work_dir::WorkDir;
use crate::git::runner::run_git_checked;

/// Refuse unless the operator's `user.token` is readable and non-empty from
/// this shell. Every session capsule denies reading it, so a readable file is
/// the whole proof: the token is never compared, parsed, logged or sent.
///
/// The state root is resolved through the main project root. In a stage
/// worktree `.loom/work` is a link, and `read_user_token` opens the state root
/// without following one, so reading through the worktree would refuse the
/// operator too.
///
/// That root must also be the main checkout of the repository git resolves for
/// `cwd`. A session can write below its worktree, so a walk up from `cwd`
/// alone accepts a planted state root. This check does not defend against a
/// session that also forges the git directory or replaces git: such a session
/// could write the stage ref directly anyway.
pub(super) fn require_operator_token(cwd: &Path) -> Result<()> {
    let main_root = WorkDir::new(cwd)?.main_project_root().with_context(|| {
        format!(
            "could not resolve the main project root from {}",
            cwd.display()
        )
    })?;
    let state_root = WorkDir::new(&main_root)?.root().to_path_buf();
    let token = is_main_checkout(&main_root, cwd)
        .then(|| crate::daemon::read_user_token(&state_root))
        .flatten();
    match token {
        Some(token) if !token.is_empty() => Ok(()),
        _ => bail!(
            "loom stage commit without a session needs the operator's credential: \
             {state_root}/user.token is not readable from this shell, so the commit was not \
             made. A session that unset LOOM_SESSION_ID cannot read it. Run the command in the \
             operator shell. Nothing was committed.",
            state_root = state_root.display()
        ),
    }
}

/// Whether `root` holds the common git directory of the repository at `cwd`.
/// A git or path failure answers no.
fn is_main_checkout(root: &Path, cwd: &Path) -> bool {
    let args = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    let Ok(common_dir) = run_git_checked(&args, cwd) else {
        return false;
    };
    let Some(holder) = Path::new(&common_dir).parent() else {
        return false;
    };
    matches!(
        (root.canonicalize(), holder.canonicalize()),
        (Ok(root), Ok(holder)) if root == holder
    )
}
