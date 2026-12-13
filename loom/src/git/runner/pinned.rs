//! Git calls that inspect one checkout whatever the caller's environment
//! exports.

use crate::git::worktree::WorktreeGit;
use anyhow::Result;
use std::ffi::OsString;
use std::fs::File;
use std::path::Path;
use std::process::{Command, Output};
use std::time::Duration;

use super::{
    git_command, git_label, git_timeout, global_args, never_routed, run_bounded_git,
    stdout_of_success,
};

/// Variables that point git at a repository, work tree or index other than the
/// ones under its working directory.
pub(crate) const REPO_REDIRECT_ENV: [&str; 10] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_NAMESPACE",
    "GIT_SHALLOW_FILE",
    "GIT_CEILING_DIRECTORIES",
    "GIT_DISCOVERY_ACROSS_FILESYSTEM",
];

/// [`super::run_git`] for inspecting the checkout at `repo_root` whatever the
/// caller's environment exports: repository-selection variables are dropped,
/// so they cannot point git at another repository. `stdin` is the file git
/// reads as standard input, requiring no writer thread beside the deadline.
pub fn run_git_pinned(args: &[&str], stdin: Option<File>, repo_root: &Path) -> Result<Output> {
    run_git_pinned_within(args, stdin, repo_root, git_timeout(args))
}

/// [`run_git_pinned`] with an explicit `timeout`.
pub(crate) fn run_git_pinned_within(
    args: &[&str],
    stdin: Option<File>,
    repo_root: &Path,
    timeout: Duration,
) -> Result<Output> {
    let run = |argv: &[&str], env: &[(OsString, OsString)]| {
        let exec_args = global_args(argv);
        let mut command = pinned_command("git", &exec_args, stdin, repo_root);
        command.envs(env.iter().map(|(key, value)| (key, value)));
        run_bounded_git(command, &exec_args, &git_label(args), timeout)
    };
    if never_routed(args) {
        return run(args, &[]);
    }
    WorktreeGit::discovered(repo_root).with_spawn_env(args, run)
}

/// [`super::run_git_checked`] through [`run_git_pinned`].
pub fn run_git_pinned_checked(args: &[&str], repo_root: &Path) -> Result<String> {
    stdout_of_success(args, run_git_pinned(args, None, repo_root)?, repo_root)
}

fn pinned_command(
    program: &str,
    exec_args: &[&str],
    stdin: Option<File>,
    repo_root: &Path,
) -> Command {
    // `git_command` already removes every `REPO_REDIRECT_ENV` variable.
    let mut command = git_command(program, exec_args, &[], repo_root);
    if let Some(input) = stdin {
        command.stdin(input);
    }
    command
}

#[cfg(test)]
mod tests;
