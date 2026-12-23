//! Bind checks to committed content. Untracked output the committed `.gitignore`
//! files ignore (`generated`) and loom's own scaffolding are excluded; tracked
//! files are never exempt, and a stage declaration that names a path makes it
//! a required input.
use crate::fs::docs_root::docs_root_for;
use crate::git::worktree::{stage_worktree_path, WorktreeGit};
use crate::models::stage::{Stage, StageType};
use anyhow::{bail, ensure, Context, Result};
use std::path::Path;

pub fn committed_content(stage: &Stage, repo_root: &Path) -> Result<String> {
    let knowledge_prefix = docs_root_for(repo_root)?.knowledge_prefix();
    let git = if stage.stage_type == StageType::Knowledge {
        WorktreeGit::discovered(repo_root)
    } else {
        let root = stage_worktree_path(stage, repo_root)
            .context("completion cannot name the assigned stage worktree")?;
        ensure!(
            root.is_dir(),
            "assigned stage worktree is missing; recover it before completion"
        );
        let git = WorktreeGit::pinned(repo_root, &root)?;
        refuse_open_merge(&git)?;
        git
    };
    for cached in [true, false] {
        let mut args = vec!["diff", "--quiet", "--ignore-submodules=none"];
        if cached {
            args.push("--cached");
        }
        args.push("HEAD");
        scope(stage, &knowledge_prefix, &mut args);
        let output = git.run(&args)?;
        match output.status.code() {
            Some(0) => {},
            Some(1) => bail!("staged changes are not committed or tracked worktree differs from HEAD: run loom stage commit and wait for it with loom request status <id> --wait 90"),
            _ => bail!("completion content check failed: {}", String::from_utf8_lossy(&output.stderr)),
        }
    }
    reject_untracked(stage, &git, &knowledge_prefix)?;
    verify_checkout_branch(stage, &git)?;
    let head = crate::git::revision::require_head_commit(&git)
        .context("cannot read completion checkout HEAD")?;
    ensure!(
        head == super::identity::expected_stage_commit(stage, repo_root)?,
        "assigned checkout HEAD differs from stage branch"
    );
    Ok(head)
}

/// A merge nobody committed is no completed content, however clean the tree:
/// the landing merges from `HEAD`, which holds none of it.
fn refuse_open_merge(git: &WorktreeGit) -> Result<()> {
    if let Some(merging) = crate::git::changes::open_merge_head(git)? {
        bail!(
            "a merge is in progress (MERGE_HEAD {merging}) and completion takes committed \
             content only: discard the merge with git merge --abort, or with git merge --quit \
             to keep the files as they are"
        );
    }
    Ok(())
}

fn scope<'a>(stage: &Stage, knowledge_prefix: &'a str, args: &mut Vec<&'a str>) {
    if stage.stage_type == StageType::Knowledge {
        args.extend(["--", knowledge_prefix]);
    }
}

fn reject_untracked(stage: &Stage, git: &WorktreeGit, knowledge_prefix: &str) -> Result<()> {
    // One listing decides the inputs. Subtracting a separate ignored listing
    // from a listing of every untracked file let a file a concurrent build
    // wrote between the two runs (cargo filling target/ while completion is
    // polled) pass for an untracked input.
    let mut args = vec!["ls-files", "--others", "-z"];
    if stage.stage_type != StageType::Knowledge {
        args.extend(super::generated::COMMITTED_EXCLUDES);
    }
    scope(stage, knowledge_prefix, &mut args);
    for path in super::generated::listed_paths(git, &args)? {
        reject_untracked_input(stage, git.work_tree(), &path)?;
    }
    let outputs = super::generated::ignored_output(stage, git)?;
    super::generated::reject_declared_output(stage, git, &outputs)?;
    reject_unlisted_tool_entries(stage, git)
}

fn reject_untracked_input(stage: &Stage, root: &Path, path: &str) -> Result<()> {
    ensure!(
        completion_scaffold(path, root) && !super::content_inputs::declared_input(stage, path)?,
        "untracked completion input '{path}': commit required inputs, or commit a .gitignore \
         rule for generated output, before verification"
    );
    Ok(())
}

fn reject_unlisted_tool_entries(stage: &Stage, git: &WorktreeGit) -> Result<()> {
    if stage.stage_type == StageType::Knowledge {
        return Ok(());
    }
    let mut args = vec!["ls-files", "--cached", "-z", "--"];
    args.extend(crate::git::tool_artifacts::NAMES);
    let output = git.run(&args)?;
    ensure!(
        output.status.success(),
        "cannot enumerate tracked sandbox paths"
    );
    for name in crate::git::tool_artifacts::NAMES {
        let prefix = format!("{name}/");
        let tracked = output
            .stdout
            .split(|byte| *byte == 0)
            .any(|path| path == name.as_bytes() || path.starts_with(prefix.as_bytes()));
        if tracked
            || matches!(std::fs::symlink_metadata(git.work_tree().join(name)),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound)
        {
            continue;
        }
        // Git omits special files and empty directories. Inspect known mount
        // names explicitly so their shape and declared-input status still count.
        reject_untracked_input(stage, git.work_tree(), name)?;
    }
    Ok(())
}

fn verify_checkout_branch(stage: &Stage, git: &WorktreeGit) -> Result<()> {
    if stage.stage_type == StageType::Knowledge {
        return Ok(());
    }
    let branch = crate::git::branch::checked_out_branch_with(git)?;
    ensure!(
        branch == Some(crate::git::branch::branch_name_for_stage(&stage.id)),
        "assigned checkout does not belong to the stage branch"
    );
    Ok(())
}

// Loom's own state in the checkout, whatever the project ignores. Keep this
// list narrower than cleanup's directory-level scaffold exemptions.
pub(crate) fn completion_scaffold(path: &str, root: &Path) -> bool {
    if crate::git::tool_artifacts::is_tool_artifact(root, path) {
        return true;
    }
    if path
        .strip_prefix(crate::git::worktree::TEST_REQUEST_DIR)
        .and_then(|rest| rest.strip_prefix('/'))
        .is_some_and(crate::git::worktree::is_test_request_name)
    {
        return true;
    }
    match path {
        "CLAUDE.md" | ".claude/CLAUDE.md" | ".loom/work" => root.join(path).is_symlink(),
        ".claude/settings.json" | ".claude/settings.local.json" => true,
        crate::fs::memory::SPOOL_RELPATH
        | crate::fs::stage_request::SPOOL_RELPATH
        | crate::telemetry::TELEMETRY_SPOOL_RELPATH => true,
        _ => path.starts_with(".loom/cache/"),
    }
}

/// Snapshot taken before any acceptance command, checked again before evidence
/// emission/landing. A command that commits changes cannot move this identity.
#[derive(Debug)]
pub struct VerificationSnapshot {
    pub commit: String,
    pub policy: String,
}

impl VerificationSnapshot {
    pub fn capture(stage: &Stage, work_dir: &Path) -> Result<Self> {
        let root = crate::fs::work_dir::WorkDir::new(work_dir)?
            .main_project_root()
            .context("completion repository is unavailable")?;
        Ok(Self {
            commit: committed_content(stage, &root)?,
            policy: super::policy::effective_policy_hash(stage, work_dir)?,
        })
    }

    pub fn validate(&self, stage: &Stage, work_dir: &Path) -> Result<()> {
        let fresh = crate::fs::stage_store::load_stage(&stage.id, work_dir)?;
        self.validate_locked(&fresh, work_dir)
    }

    /// Use the authoritative stage supplied by `update_stage` without acquiring
    /// its directory lock a second time.
    pub fn validate_locked(&self, stage: &Stage, work_dir: &Path) -> Result<()> {
        let current = Self::capture(stage, work_dir)?;
        ensure!(
            self.commit == current.commit,
            "completion content changed during verification"
        );
        ensure!(
            self.policy == current.policy,
            "completion policy changed during verification"
        );
        Ok(())
    }
}

#[cfg(test)]
#[path = "content_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "content_ignore_tests.rs"]
mod ignore_tests;

#[cfg(test)]
mod branch_collision_tests {
    use super::*;

    #[test]
    fn stage_branch_with_same_named_tag_is_accepted() {
        let (repo, stage, checkout) = super::tests::fixture();
        super::tests::git(repo.path(), &["tag", "loom/api"]);
        let git = WorktreeGit::pinned(repo.path(), &checkout).unwrap();
        verify_checkout_branch(&stage, &git).unwrap();
    }
}
