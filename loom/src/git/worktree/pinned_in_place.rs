//! The operator checkout and the runner's shared spawn paths.

use anyhow::{ensure, Context, Result};
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Output;
use std::time::Duration;

use super::{owned_vars, Pin, WorktreeGit, COMMON_WRITTEN_THROUGH, REFRESHES_INDEX_ONLY};
use crate::git::runner::{refuse_planted_links, run_git_unrouted_with_env_within, subcommand};
use crate::git::worktree::main_identity::identity_for;
use crate::git::worktree::routing::entry_exists;
use crate::git::worktree::scratch_admin::{NoPrivateDirectory, ScratchAdmin, ScratchParent};

/// Keep the private directory alive for a long-running reader. Dropping
/// ScratchAdmin removes it without publishing any changes.
pub(crate) struct HeldSpawn {
    pub(crate) argv: Vec<String>,
    pub(crate) env: Vec<(OsString, OsString)>,
    _scratch: Option<ScratchAdmin>,
}

impl WorktreeGit {
    /// Keep the operator's index lock and gitdir-conditional configuration.
    pub(crate) fn pinned_main_in_place(repo_root: &Path) -> Result<Self> {
        Self::main_checkout(repo_root, None)
    }

    pub(super) fn main_checkout(repo_root: &Path, scratch: Option<ScratchParent>) -> Result<Self> {
        let work_tree = repo_root
            .canonicalize()
            .with_context(|| format!("cannot resolve checkout {}", repo_root.display()))?;
        let (git_dir, common_dir) = identity_for(&work_tree)?;
        Ok(Self {
            cwd: work_tree.clone(),
            work_tree: work_tree.clone(),
            pin: Some(Pin {
                repo_root: work_tree,
                common_dir,
                git_dir,
                scratch,
            }),
            routing_error: None,
        })
    }

    /// The pin variables of an in-place git, for a command spawned outside the
    /// runner, behind the refusals the runner's in-place commands make.
    pub(crate) fn in_place_env(&self) -> Result<[(&'static str, &OsStr); 3]> {
        let pin = self.pin.as_ref().context("missing pinned git directory")?;
        pin.check_in_place()?;
        refuse_planted_links(&pin.common_dir, &COMMON_WRITTEN_THROUGH)?;
        Ok(self.pin_env(pin, &pin.git_dir))
    }

    pub(crate) fn run_with_env_within(
        &self,
        args: &[&str],
        env: &[(&str, &OsStr)],
        timeout: Duration,
    ) -> Result<Output> {
        self.with_pin(args, None, |argv, pin_env| {
            let mut vars = env.to_vec();
            vars.extend_from_slice(pin_env);
            run_git_unrouted_with_env_within(&self.cwd, argv, &vars, timeout)
        })
    }

    pub(crate) fn with_spawn_env<T>(
        &self,
        args: &[&str],
        run: impl FnOnce(&[&str], &[(OsString, OsString)]) -> Result<T>,
    ) -> Result<T> {
        self.with_pin(args, None, |argv, pin_env| run(argv, &owned_vars(pin_env)))
    }

    pub(crate) fn spawn_held(&self, args: &[&str]) -> Result<HeldSpawn> {
        ensure!(
            subcommand(args) == Some("cat-file"),
            "only git cat-file may hold a read-only pin"
        );
        self.with_prepared(args, None, |argv, pin_env, scratch| {
            Ok(HeldSpawn {
                argv: argv.iter().map(|arg| (*arg).to_owned()).collect(),
                env: owned_vars(pin_env),
                _scratch: scratch,
            })
        })
    }
}

impl Pin {
    fn refuse_main_commondir(&self) -> Result<()> {
        if self.git_dir == self.common_dir {
            // The ref store consults commondir even with GIT_COMMON_DIR set.
            let path = self.git_dir.join("commondir");
            ensure!(
                !entry_exists(&path)?,
                "loom will not run git: unexpected {}",
                path.display()
            );
        }
        Ok(())
    }

    pub(super) fn check_in_place(&self) -> Result<()> {
        self.refuse_main_commondir()?;
        // Exporting GIT_DIR bypasses the runner's discovered-directory check.
        // Cover the remaining write targets outside COMMON_WRITTEN_THROUGH.
        refuse_planted_links(
            &self.git_dir,
            &[
                "index",
                "HEAD",
                "ORIG_HEAD",
                "MERGE_HEAD",
                "MERGE_MODE",
                "MERGE_MSG",
                "MERGE_RR",
                "AUTO_MERGE",
                "SQUASH_MSG",
                "COMMIT_EDITMSG",
                "FETCH_HEAD",
                "shallow",
                "gc.pid",
            ],
        )
    }

    pub(super) fn prepare_scratch(
        &self,
        args: &[&str],
        worktree_config: bool,
    ) -> Result<Option<ScratchAdmin>> {
        let Some(parent) = self.scratch else {
            return Ok(None);
        };
        let prepared = ScratchAdmin::prepare(
            &self.repo_root,
            &self.git_dir,
            &self.common_dir,
            worktree_config,
            parent,
        );
        match prepared {
            // A confined process follows no link past what its own sandbox allows.
            // With the extension on, the real directory would expose config.worktree.
            Err(error) if !worktree_config && error.is::<NoPrivateDirectory>() => Ok(None),
            prepared => {
                let refreshes =
                    subcommand(args).is_some_and(|name| REFRESHES_INDEX_ONLY.contains(&name));
                Ok(Some(prepared?.with_optional_index_write(refreshes)))
            }
        }
    }
}
