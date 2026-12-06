//! The git half of `loom docs move`: the dirty-path refusal, staging the move
//! and listing files that still mention the old root. Every command runs in
//! the repo root with explicit args, never through a shell.

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

use crate::fs::docs_root::DocsRoot;
use crate::git::runner::run_git;

/// Most stale mentions the report names; the count covers the rest.
const STALE_MENTION_LIMIT: usize = 20;

/// Paths under the old root, the target or `.gitignore` that git reports as
/// changed or untracked.
pub(super) fn dirty_paths(repo_root: &Path, old: &DocsRoot, new: &DocsRoot) -> Result<Vec<String>> {
    let args = [
        "status",
        "--porcelain",
        "-z",
        "--untracked-files=all",
        "--",
        old.name(),
        new.name(),
        ".gitignore",
    ];
    let output = run_git(&args, repo_root)?;
    if !output.status.success() {
        bail!(
            "git status failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    let mut paths = Vec::new();
    let mut records = output.stdout.split(|byte| *byte == 0);
    while let Some(record) = records.next() {
        if record.len() < 4 {
            continue;
        }
        let status = &record[..2];
        paths.push(String::from_utf8_lossy(&record[3..]).into_owned());
        // A rename or copy record is followed by its source path.
        if status.contains(&b'R') || status.contains(&b'C') {
            records.next();
        }
    }
    Ok(paths)
}

/// The pathspecs `git add -A` stages: the old root while the index tracks
/// files under it, the target, and `.gitignore` when it exists.
fn staging_paths(repo_root: &Path, old: &DocsRoot, new: &DocsRoot) -> Result<Vec<String>> {
    let tracked = run_git(&["ls-files", "--", old.name()], repo_root)?;
    let mut paths = Vec::new();
    if tracked.status.success() && !tracked.stdout.is_empty() {
        paths.push(old.name().to_owned());
    }
    paths.push(new.name().to_owned());
    if std::fs::symlink_metadata(repo_root.join(".gitignore")).is_ok() {
        paths.push(".gitignore".to_owned());
    }
    Ok(paths)
}

/// Stage the move, all or nothing. When `git add` fails, or the target is
/// ignored (a `.gitignore` rule names it, so nothing under it is staged and a
/// commit would only delete the old tree), everything this step staged is
/// unstaged again and a warning names the cause and the command to run. The
/// move itself has already succeeded and is not undone.
pub(super) fn stage(repo_root: &Path, old: &DocsRoot, new: &DocsRoot) -> Option<String> {
    let paths = match staging_paths(repo_root, old, new) {
        Ok(paths) => paths,
        Err(error) => {
            return Some(format!(
                "{error:#}\nstage the move yourself: git add -A -- {} {} .gitignore",
                old.name(),
                new.name()
            ))
        }
    };
    let mut args = vec!["add", "-A", "--"];
    args.extend(paths.iter().map(String::as_str));
    let failure = match run_git(&args, repo_root) {
        Ok(output) if !output.status.success() => format!(
            "git add exited with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        ),
        Ok(_) if target_is_ignored(repo_root, new) => format!(
            "{}/ is ignored by a .gitignore rule, so git would not stage it",
            new.name()
        ),
        Ok(_) => return None,
        Err(error) => format!("{error:#}"),
    };
    let unstaged = match unstage(repo_root, &paths) {
        Ok(()) => "nothing was left staged, so a commit cannot drop the docs tree".to_owned(),
        Err(error) => format!(
            "unstaging failed too ({error:#}); run git reset -q -- {}",
            paths.join(" ")
        ),
    };
    Some(format!(
        "{failure}\n{unstaged}\nfix the .gitignore rule, then stage the move yourself: git {}",
        args.join(" ")
    ))
}

/// Whether a `.gitignore` rule ignores the target root directory.
fn target_is_ignored(repo_root: &Path, new: &DocsRoot) -> bool {
    run_git(&["check-ignore", "-q", "--", new.name()], repo_root)
        .is_ok_and(|output| output.status.code() == Some(0))
}

/// Put the index back to HEAD for `paths`: the old root, the target and `.gitignore`.
fn unstage(repo_root: &Path, paths: &[String]) -> Result<()> {
    let mut args = vec!["reset", "-q", "--"];
    args.extend(paths.iter().map(String::as_str));
    let output = run_git(&args, repo_root)?;
    if !output.status.success() {
        bail!(
            "git reset exited with {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    Ok(())
}

/// `name` escaped for a POSIX extended regular expression.
fn escape_ere(name: &str) -> String {
    let mut escaped = String::with_capacity(name.len());
    for ch in name.chars() {
        if r".[]{}()\*+?^$|".contains(ch) {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}

/// Tracked files under the new root, and `CLAUDE.md`, `AGENTS.md` and
/// `README.md`, that still mention `<old>/`: at most
/// [`STALE_MENTION_LIMIT`] names plus the full count. A failed search is
/// reported as a warning and counts as none.
pub(super) fn stale_mentions(
    repo_root: &Path,
    old: &DocsRoot,
    new: &DocsRoot,
) -> (Vec<PathBuf>, usize) {
    let pattern = format!("(^|[^[:alnum:]_.-]){}/", escape_ere(old.name()));
    let args = [
        "grep",
        "-lzE",
        &pattern,
        "--",
        new.name(),
        "CLAUDE.md",
        "AGENTS.md",
        "README.md",
    ];
    let output = match run_git(&args, repo_root) {
        Ok(output) => output,
        Err(error) => {
            tracing::warn!("searching for stale docs root mentions failed: {error:#}");
            return (Vec::new(), 0);
        }
    };
    if output.status.code() != Some(0) {
        if output.status.code() != Some(1) {
            tracing::warn!(
                "git grep for stale docs root mentions failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        return (Vec::new(), 0);
    }
    let names: Vec<PathBuf> = output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
        .map(|name| PathBuf::from(String::from_utf8_lossy(name).into_owned()))
        .collect();
    let count = names.len();
    (names.into_iter().take(STALE_MENTION_LIMIT).collect(), count)
}

#[cfg(test)]
mod tests {
    #[test]
    fn escape_ere_escapes_the_dot() {
        assert_eq!(super::escape_ere("my.docs"), r"my\.docs");
        assert_eq!(super::escape_ere("doc_s-1"), "doc_s-1");
    }
}
