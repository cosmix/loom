//! Git in a managed checkout takes its directories from the main repository.
//!
//! A stage can rewrite its own `.git` file to select a configuration that runs
//! programs outside the sandbox. Route by the filesystem and use the registered
//! administrative directory instead. Git runs in the caller's directory while
//! `GIT_WORK_TREE` names the checkout top and `GIT_COMMON_DIR` the common store.
//!
//! Stage commands use a private `GIT_DIR` to isolate writable administrative
//! files and links (see `scratch_admin`). The operator's identity is passed
//! explicitly since `includeIf "gitdir:"` cannot match that private path.
//! Routed commands in the operator checkout use its captured directory in
//! place so git holds the real index lock and honors conditional includes.

use anyhow::{ensure, Context, Result};
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::Duration;

use crate::fs::work_dir::WorkDir;
use crate::git::runner::{
    git_timeout, never_routed, refuse_planted_links, refuse_ref_path_links,
    run_git_unrouted_in_env_within, run_git_unrouted_stream_with_env, GIT_READ_TIMEOUT,
    REPO_REDIRECT_ENV,
};
use crate::git::worktree::config_worktree::worktree_config_enabled;
use crate::git::worktree::scratch_admin::{ScratchAdmin, ScratchParent};

#[path = "pinned_in_place.rs"]
mod in_place;

#[path = "pinned_settings.rs"]
mod settings;

#[path = "pinned_registry.rs"]
mod registry;

use super::{host_route, HostRoute};
pub(crate) use in_place::HeldSpawn;
use registry::registered_admin_dir;
pub(super) use registry::{common_dir, names_work_tree, registered_checkout};
use settings::{identity_args, SettingsSource};

/// Names in the common directory git's ref store writes whatever `GIT_DIR`
/// names. Capsules deny `logs` whole and `packed-refs` until a host rewrite drops
/// that single-file deny; `refs` stays writable to a session. So this look stops
/// what a session planted. A writer that flips a link between this look and
/// git's open is not stopped.
const COMMON_WRITTEN_THROUGH: [&str; 4] = ["packed-refs", "logs", "refs", "refs/heads"];

/// Subcommands that write the index only to refresh its cached data.
const REFRESHES_INDEX_ONLY: [&str; 3] = ["status", "diff", "write-tree"];

/// Keeps a command in a stage worktree from creating the branch's reflog, which
/// a session's next `git reset` could not append to (`session_denies_ref_store`).
/// A log that exists still gets its entry, `logs/HEAD` included.
const NO_NEW_BRANCH_REFLOG: [&str; 2] = ["-c", "core.logAllRefUpdates=false"];

/// How loom runs git in one worktree.
#[derive(Debug, Clone)]
pub struct WorktreeGit {
    cwd: PathBuf,
    work_tree: PathBuf,
    pin: Option<Pin>,
    routing_error: Option<String>,
}

/// The directories a pinned worktree's git runs with.
#[derive(Debug, Clone)]
struct Pin {
    repo_root: PathBuf,
    git_dir: PathBuf,
    common_dir: PathBuf,
    /// None runs in the operator's real administrative directory.
    scratch: Option<ScratchParent>,
}

impl WorktreeGit {
    /// [`NO_NEW_BRANCH_REFLOG`] for a session, as the variable `git -c` itself sets
    /// for its children. The documented `GIT_CONFIG_KEY_0` is not used: tools that
    /// scrub names holding `KEY` from their children's environment (the codex lane
    /// can) would leave `GIT_CONFIG_COUNT` behind, and git then refuses every
    /// command with `missing config key` (measured).
    pub(crate) const SESSION_GIT_PARAMETERS: (&'static str, &'static str) =
        ("GIT_CONFIG_PARAMETERS", "'core.logallrefupdates=false'");

    /// Pin the checkout reached through Loom's shared state, including stages.
    pub(crate) fn pinned_checkout(worktree: &Path) -> Result<Self> {
        let root = WorkDir::new(worktree)?
            .main_project_root()
            .context("cannot resolve main project root")?;
        if root.canonicalize()? == worktree.canonicalize()? {
            Self::pinned_main(&root)
        } else {
            Self::pinned(&root, worktree)
        }
    }

    /// Route `dir` to its registered stage or the in-place operator checkout.
    /// Only unmanaged directories use git discovery. A failed route or pin
    /// leaves an error for every command, since this constructor is infallible.
    pub fn discovered(dir: &Path) -> Self {
        let mut git = Self {
            cwd: dir.to_path_buf(),
            work_tree: dir.to_path_buf(),
            pin: None,
            routing_error: None,
        };
        let routed = match host_route(dir) {
            Ok(HostRoute::Worktree { repo_root, top }) => Self::pinned(&repo_root, &top),
            Ok(HostRoute::Main { repo_root }) => Self::pinned_main_in_place(&repo_root),
            Ok(HostRoute::Unmanaged) => return git,
            Err(error) => Err(error),
        };
        match routed {
            Ok(pinned) => Self {
                cwd: git.cwd,
                ..pinned
            },
            Err(error) => {
                git.routing_error = Some(format!("{error:#}"));
                git
            }
        }
    }

    /// Pin the trusted operator checkout. A linked checkout's pointer must
    /// name an administrative directory registered for that same checkout.
    /// The caller must establish that the operator checkout itself is trusted.
    pub fn pinned_main(repo_root: &Path) -> Result<Self> {
        Self::main_checkout(repo_root, Some(ScratchParent::StateRoot))
    }

    /// Git in `worktree` pinned to its administrative directory in the
    /// repository at `repo_root` (see the module docs). Fails, running
    /// nothing in the worktree, unless exactly one entry of
    /// `<common dir>/worktrees/` is a directory (not a symlink) whose
    /// `gitdir` file names `<worktree>/.git` and whose `commondir` file
    /// resolves to that common directory.
    pub fn pinned(repo_root: &Path, worktree: &Path) -> Result<Self> {
        let work_tree = worktree
            .canonicalize()
            .with_context(|| format!("cannot resolve the worktree {}", worktree.display()))?;
        let common_dir = common_dir(repo_root)?;
        let git_dir = registered_admin_dir(&common_dir, &work_tree)?;
        Ok(Self {
            cwd: work_tree.clone(),
            work_tree,
            routing_error: None,
            pin: Some(Pin {
                repo_root: repo_root.to_path_buf(),
                git_dir,
                common_dir,
                scratch: Some(ScratchParent::StateRoot),
            }),
        })
    }

    /// [`Self::pinned`] in the repository that holds the loom state
    /// directory `work_dir`.
    pub fn pinned_in_project_of(work_dir: &Path, worktree: &Path) -> Result<Self> {
        let workspace = WorkDir::new(work_dir)?;
        let repo_root = workspace
            .repo_root()
            .context("cannot resolve the repository root of the state directory")?;
        Self::pinned(repo_root, worktree)
    }

    /// This git with each command's private git directory in the system's
    /// temporary directory instead of under the state root, for a read-only
    /// caller that writes nothing under `.loom` (`map::quick`). The pin itself
    /// is unchanged: repository configuration still comes from the main
    /// repository's records alone.
    pub(crate) fn with_scratch_in_system_temp(mut self) -> Self {
        if let Some(parent) = self.pin.as_mut().and_then(|pin| pin.scratch.as_mut()) {
            *parent = ScratchParent::SystemTemp;
        }
        self
    }

    /// The checkout top a pin names as `GIT_WORK_TREE`, which is above the
    /// directory git runs in when [`Self::discovered`] was given a
    /// subdirectory. Unmanaged: the caller's directory.
    pub fn work_tree(&self) -> &Path {
        &self.work_tree
    }

    /// Common directory of a pinned identity, if this git is pinned.
    pub(crate) fn common_dir_path(&self) -> Option<&Path> {
        self.pin.as_ref().map(|pin| pin.common_dir.as_path())
    }

    pub(crate) fn git_dir_path(&self) -> Option<&Path> {
        self.pin.as_ref().map(|pin| pin.git_dir.as_path())
    }

    /// Whether the pinned operator checkout has a separate worktree git directory.
    pub(crate) fn is_linked_checkout(&self) -> bool {
        self.pin
            .as_ref()
            .is_some_and(|pin| pin.git_dir != pin.common_dir)
    }

    /// Run git in the caller's directory with the subcommand's deadline.
    pub fn run(&self, args: &[&str]) -> Result<Output> {
        self.run_with_env_within(args, &[], git_timeout(args))
    }

    /// [`Self::run`] that must succeed: git's stdout as UTF-8 text, untrimmed
    /// (NUL-separated records stay intact). Fails naming the command, the
    /// worktree and git's stderr when git exits non-zero, and when its output
    /// is not UTF-8, which for a listing means a path that cannot be matched.
    pub fn run_checked(&self, args: &[&str]) -> Result<String> {
        let output = self.run(args)?;
        ensure!(
            output.status.success(),
            "git {} failed in {}: {}",
            args.join(" "),
            self.cwd.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        );
        String::from_utf8(output.stdout).context("git records contain a non-UTF-8 path")
    }

    /// `git <args>`, a command that only reads, within the runner's read
    /// deadline, from this process's environment without `REPO_REDIRECT_ENV`
    /// and with `env` added: git finds the repository from the worktree, or
    /// the pin names it, as [`Self::run`] does.
    pub fn read_isolated(&self, args: &[&str], env: &[(&str, &OsStr)]) -> Result<Output> {
        let mut vars: Vec<(OsString, OsString)> = std::env::vars_os()
            .filter(|(key, _)| !REPO_REDIRECT_ENV.iter().any(|name| key == name))
            .collect();
        vars.extend(owned_vars(env));
        self.run_with_exact_env(args, &vars, GIT_READ_TIMEOUT)
    }

    /// Run under exactly the supplied environment, with repository selectors
    /// replaced by the pinned identity and the caller's deadline preserved.
    pub(crate) fn run_in_env_within(
        &self,
        args: &[&str],
        env: &[(OsString, OsString)],
        timeout: Duration,
    ) -> Result<Output> {
        let vars: Vec<_> = env
            .iter()
            .filter(|(key, _)| !REPO_REDIRECT_ENV.iter().any(|name| key == name))
            .cloned()
            .collect();
        self.run_with_exact_env(args, &vars, timeout)
    }

    fn run_with_exact_env(
        &self,
        args: &[&str],
        env: &[(OsString, OsString)],
        timeout: Duration,
    ) -> Result<Output> {
        self.with_pin(args, Some(env), |args, pin_env| {
            let mut vars = env.to_vec();
            vars.extend(owned_vars(pin_env));
            run_git_unrouted_in_env_within(&self.cwd, args, &vars, timeout)
        })
    }

    /// Stream checked output without retaining the complete blob in memory.
    pub(crate) fn run_stream<T: Send + 'static>(
        &self,
        args: &[&str],
        consume: impl FnOnce(Box<dyn Read + Send>) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        self.with_pin(args, None, |args, pin_env| {
            run_git_unrouted_stream_with_env(args, &self.cwd, pin_env, consume)
        })
    }

    /// Publish even on failure, since a conflicted merge has state to keep.
    fn with_pin<T>(
        &self,
        args: &[&str],
        env: Option<&[(OsString, OsString)]>,
        command: impl FnOnce(&[&str], &[(&str, &OsStr)]) -> Result<T>,
    ) -> Result<T> {
        self.with_prepared(args, env, |argv, vars, scratch| {
            let outcome = command(argv, vars);
            let published = scratch.map(ScratchAdmin::publish).transpose();
            let value = outcome?;
            published?;
            Ok(value)
        })
    }

    /// A held reader takes ownership of the scratch directory. Synchronous
    /// commands return through `with_pin` and publish after git exits.
    fn with_prepared<T>(
        &self,
        args: &[&str],
        env: Option<&[(OsString, OsString)]>,
        command: impl FnOnce(&[&str], &[(&str, &OsStr)], Option<ScratchAdmin>) -> Result<T>,
    ) -> Result<T> {
        if let Some(error) = &self.routing_error {
            anyhow::bail!("{error}");
        }
        let Some(pin) = self.pin.as_ref().filter(|_| !never_routed(args)) else {
            return command(args, &[], None);
        };
        self.verify_pin(pin)?;
        refuse_planted_links(&pin.common_dir, &COMMON_WRITTEN_THROUGH)?;
        refuse_ref_path_links(&pin.common_dir, args)?;
        let worktree_config = if pin.scratch.is_some() {
            worktree_config_enabled(&pin.repo_root, &pin.common_dir)?
        } else {
            pin.check_in_place()?;
            false
        };
        let identity = identity_args(
            args,
            &SettingsSource {
                pin_env: &self.pin_env(pin, &pin.git_dir),
                work_tree: &self.cwd,
                env,
            },
        )?;
        let mut argv: Vec<&str> = Vec::new();
        if self.work_tree != pin.repo_root {
            argv.extend_from_slice(&NO_NEW_BRANCH_REFLOG);
        }
        argv.extend(identity.iter().map(String::as_str));
        argv.extend_from_slice(args);
        let scratch = pin.prepare_scratch(args, worktree_config)?;
        let private = scratch.as_ref().map(|admin| admin.path().to_path_buf());
        let git_dir = private.as_deref().unwrap_or(&pin.git_dir);
        command(&argv, &self.pin_env(pin, git_dir), scratch)
    }

    fn verify_pin(&self, pin: &Pin) -> Result<()> {
        let root = pin.repo_root.canonicalize()?;
        let (main_git, common) = super::main_identity::identity_for(&root)?;
        ensure!(common == pin.common_dir, "pinned common directory changed");
        if self.work_tree == root {
            ensure!(
                main_git == pin.git_dir,
                "pinned checkout git directory changed"
            );
        }
        Ok(())
    }

    /// The variables that pin git to `git_dir`, the worktree and `pin`'s
    /// common directory.
    fn pin_env<'a>(&'a self, pin: &'a Pin, git_dir: &'a Path) -> [(&'static str, &'a OsStr); 3] {
        [
            ("GIT_DIR", git_dir.as_os_str()),
            ("GIT_WORK_TREE", self.work_tree.as_os_str()),
            ("GIT_COMMON_DIR", pin.common_dir.as_os_str()),
        ]
    }
}

fn owned_vars(env: &[(&str, &OsStr)]) -> Vec<(OsString, OsString)> {
    env.iter()
        .map(|&(key, value)| (OsString::from(key), value.to_os_string()))
        .collect()
}

#[cfg(test)]
#[path = "pinned_tests.rs"]
mod tests;
