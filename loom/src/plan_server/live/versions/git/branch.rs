use std::path::Path;

use anyhow::{ensure, Context, Result};

use super::super::{CommitInfo, VersionId};
use super::{oid, path_in_tree, read, success};
use crate::git::runner::run_git_with_env;

fn has_head(root: &Path) -> Result<bool> {
    let out = run_git_with_env(&["rev-parse", "--verify", "--quiet", "HEAD"], &[], root)?;
    if out.status.code() == Some(1) {
        return Ok(false);
    }
    success(out)?;
    Ok(true)
}

pub(in super::super) fn branch_commits(
    root: &Path,
    rel: &Path,
    skip: usize,
    limit: usize,
) -> Result<Vec<(VersionId, u64, CommitInfo)>> {
    ensure!(limit <= 1024, "branch history page exceeds 1024 commits");
    let path = format!("./{}", path_in_tree(root, rel)?);
    if !has_head(root)? {
        return Ok(Vec::new());
    }
    let raw = read(
        root,
        &[
            "--literal-pathspecs",
            "log",
            "-z",
            "--no-notes",
            "--no-show-signature",
            "--no-patch",
            "--format=%H%x00%ct%x00%an%x00%h%x00%s",
            "-n",
            &limit.to_string(),
            &format!("--skip={skip}"),
            "HEAD",
            "--",
            &path,
        ],
    )?;
    let mut fields = raw.split_terminator('\0');
    let mut commits = Vec::new();
    while let Some(raw_id) = fields.next() {
        let id = VersionId(oid(raw_id)?.to_owned());
        let mut field = || fields.next().context("incomplete branch commit");
        let made_at = field()?
            .parse::<u64>()?
            .checked_mul(1000)
            .context("invalid commit time")?;
        let info = CommitInfo {
            author: field()?.to_owned(),
            short_id: field()?.to_owned(),
            message: field()?.to_owned(),
        };
        commits.push((id, made_at, info));
    }
    Ok(commits)
}

impl VersionId {
    pub(in super::super) fn on_checked_out_branch(&self, root: &Path) -> Result<bool> {
        let Ok(id) = oid(&self.0) else {
            return Ok(false);
        };
        let kind = run_git_with_env(&["cat-file", "-t", id], &[], root)?;
        if !kind.status.success() || kind.stdout != b"commit\n" || !has_head(root)? {
            return Ok(false);
        }
        let ancestry = run_git_with_env(&["merge-base", "--is-ancestor", id, "HEAD"], &[], root)?;
        if ancestry.status.code() == Some(1) {
            return Ok(false);
        }
        success(ancestry)?;
        Ok(true)
    }
}

pub(in super::super) fn owns_branch_commit(
    root: &Path,
    rel: &Path,
    commit: &VersionId,
) -> Result<bool> {
    if !commit.on_checked_out_branch(root)? {
        return Ok(false);
    }
    let path = path_in_tree(root, rel)?;
    let touched = run_git_with_env(
        &[
            "--literal-pathspecs",
            "diff-tree",
            "-m",
            "--root",
            "-r",
            "--no-renames",
            "--no-commit-id",
            "--name-only",
            "-z",
            &commit.0,
            "--",
            &format!("./{path}"),
        ],
        &[],
        root,
    )?;
    ensure!(
        touched.status.success(),
        "diff-tree failed: {}",
        String::from_utf8_lossy(&touched.stderr)
    );
    Ok(touched
        .stdout
        .split(|&b| b == 0)
        .any(|p| p == path.as_bytes()))
}
