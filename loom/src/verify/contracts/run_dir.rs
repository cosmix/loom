//! The directory a contract runs from, and the command that runs it there.
//!
//! A runner reads its configuration, or finds its project, in its cwd, so a
//! contract whose file sits in a sub-workspace with its own runner config
//! (`apps/web/bunfig.toml`) must run from that sub-workspace. The run
//! directory is, in order of precedence:
//!
//! 1. the contract's `cwd`, relative to the worktree root: the plan's word
//!    always decides;
//! 2. the one the freeze recorded for the contract's file
//!    (`store::recorded_cwd`), so the completion check runs a contract
//!    exactly where the freeze ran it, whatever runner config appears since;
//! 3. the nearest ancestor of the contract file, from its parent up to the
//!    worktree root, holding one of the adapter's `run_root_markers`;
//! 4. for a JavaScript runner, whose root marker is not its package manifest,
//!    the nearest such ancestor whose `package.json` project detection reads
//!    as a package this adapter runs;
//! 5. the stage's working directory.
//!
//! The freeze CLI, the freeze handler, the completion check, the dispute
//! re-freeze, the contract signal and the adjudication prompt all resolve it
//! with [`resolve_run`], so they agree on where and how a contract runs.

use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

use crate::fs::safe_read::is_regular_no_follow;

use super::collection::rust::target_scope;
use super::failed_builds::BuildKey;
use super::{normalize, store};
use crate::fs::safe_read::read_to_string_bounded;
use crate::plan::schema::ContractSpec;
use crate::skills::project::package_runner_in;
use crate::testrun::{TargetScope, TestRunnerAdapter};

/// Where and how one contract runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractRun {
    /// The run directory, canonical and inside the worktree.
    pub dir: PathBuf,
    /// The run directory relative to the worktree root; `.` for the root.
    pub cwd: String,
    /// The shell command that runs the contract from `dir`: the adapter's
    /// single-test command, or the contract's `test` itself when no adapter
    /// applies, in which case only its exit code can be judged.
    pub command: String,
    /// `command` with the test name taken out: the adapter's command for the
    /// fixed test name `BUILD_PROBE_TEST`, built by the same call as
    /// `command`, so no quoting or escaping of the real name leaks into it.
    /// Two contracts with the same `dir` and `build` compile the same code.
    /// `None` when no adapter applies, since the contract's own `test` is an
    /// arbitrary command.
    pub build: Option<String>,
}

impl ContractRun {
    /// What this run shares with another that compiles the same code.
    pub(crate) fn build_key(&self) -> Option<BuildKey> {
        let build = self.build.clone()?;
        Some((self.dir.clone(), build))
    }
}

/// The test name the build command is built with; see [`ContractRun::build`].
const BUILD_PROBE_TEST: &str = "loom_build_probe";

/// Resolve where `contract` runs and the command that runs it there.
/// `working_dir` is the stage's working directory, which the contract file is
/// relative to; `recorded` is the run directory the freeze recorded for the
/// contract's current file (`store::recorded_cwd`), if any, which the
/// contract's own `cwd` beats. The contract file must lie beneath the run
/// directory, and the run directory must exist inside `worktree_root`.
pub fn resolve_run(
    contract: &ContractSpec,
    adapter: Option<&dyn TestRunnerAdapter>,
    worktree_root: &Path,
    working_dir: &Path,
    recorded: Option<&str>,
) -> Result<ContractRun> {
    let id = &contract.id;
    let test = contract.required_test()?;
    let root = canonical(worktree_root)?;
    let working = canonical(working_dir)?;
    if !working.starts_with(&root) {
        bail!("the stage's working directory is outside its worktree");
    }
    let file_path = normalize(&contract.file);
    store::validate_relative(&file_path).with_context(|| format!("contract '{id}' file"))?;
    let file = working.join(file_path);
    let run_dir = match contract.cwd.as_deref().or(recorded) {
        Some(cwd) => root.join(plain_cwd(cwd).with_context(|| format!("contract '{id}' cwd"))?),
        None => default_run_dir(&file, &root, working, adapter),
    };
    let relative_file = beneath(&file, &run_dir)
        .with_context(|| format!("contract '{id}': its file is not beneath its run directory"))?;
    let dir = inside(&run_dir, &root).with_context(|| format!("contract '{id}'"))?;
    // The run directory lies in the worktree, so it is beneath the root
    // unless it is the root itself.
    let cwd = beneath(&run_dir, &root).unwrap_or_else(|_| ".".to_string());
    let scope = adapter
        .filter(|adapter| adapter.language() == "rust")
        .and_then(|_| rust_scope(&root, &file, test, &cwd));
    let command_for = |adapter: &dyn TestRunnerAdapter, test: &str| match &scope {
        Some(scope) => adapter.scoped_test_command(scope, &relative_file, test, &dir),
        None => adapter.single_test_command(&relative_file, test, &dir),
    };
    let command = adapter.map_or_else(|| test.to_string(), |adapter| command_for(adapter, test));
    let build = adapter.map(|adapter| command_for(adapter, BUILD_PROBE_TEST));
    Ok(ContractRun {
        dir,
        cwd,
        command,
        build,
    })
}

/// The cargo target compiling `file` as `test` when run from `cwd`, both
/// resolved against the worktree `root`.
fn rust_scope(root: &Path, file: &Path, test: &str, cwd: &str) -> Option<TargetScope> {
    let source = |path: &str| {
        read_to_string_bounded(root, Path::new(path), store::MAX_FROZEN_FILE_BYTES).ok()
    };
    let relative = beneath(file, root).ok()?;
    target_scope(&source, &relative, test, cwd)
}

/// `run_dir` canonicalized, refused unless it exists inside `root`.
fn inside(run_dir: &Path, root: &Path) -> Result<PathBuf> {
    let dir = run_dir
        .canonicalize()
        .with_context(|| format!("run directory {} does not exist", run_dir.display()))?;
    if !dir.starts_with(root) {
        bail!(
            "run directory {} is outside the worktree",
            run_dir.display()
        );
    }
    Ok(dir)
}

/// `path` relative to `dir`, `/`-joined; refused unless `path` lies strictly
/// beneath `dir`.
fn beneath(path: &Path, dir: &Path) -> Result<String> {
    match path.strip_prefix(dir) {
        Ok(relative) if !relative.as_os_str().is_empty() => {
            Ok(normalize(&relative.to_string_lossy()))
        }
        _ => bail!("{} is not beneath {}", path.display(), dir.display()),
    }
}

/// `path` with every symlink resolved; the error names it.
pub(crate) fn canonical(path: &Path) -> Result<PathBuf> {
    path.canonicalize()
        .with_context(|| format!("failed to resolve {}", path.display()))
}

/// `cwd` with `.` components dropped, empty for the worktree root; refused
/// unless it is a plain relative path.
fn plain_cwd(cwd: &str) -> Result<String> {
    let plain = normalize(cwd);
    if !plain.is_empty() {
        store::validate_relative(&plain)?;
    }
    Ok(plain)
}

/// Where `file` runs when neither the contract nor the freeze names a
/// directory: its nearest runner config, else its nearest package of this
/// runner, else `working`, the stage's canonical working directory.
fn default_run_dir(
    file: &Path,
    root: &Path,
    working: PathBuf,
    adapter: Option<&dyn TestRunnerAdapter>,
) -> PathBuf {
    adapter
        .and_then(|adapter| {
            marker_dir(file, root, adapter.run_root_markers())
                .or_else(|| package_dir(file, root, adapter))
        })
        .unwrap_or(working)
}

/// The nearest ancestor of `file`, from its parent up to `root` inclusive,
/// whose `package.json` is a regular file and whose detected runner is
/// `adapter`; a package of another runner is passed over. `None` for an
/// adapter that is not a JavaScript runner.
fn package_dir(file: &Path, root: &Path, adapter: &dyn TestRunnerAdapter) -> Option<PathBuf> {
    if adapter.language() != "javascript" {
        return None;
    }
    file.ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(root))
        .find(|dir| {
            is_regular_no_follow(&dir.join("package.json"))
                && package_runner_in(dir, root) == Some(adapter.name())
        })
        .map(Path::to_path_buf)
}

/// The nearest ancestor of `file`, from its parent up to `root` inclusive,
/// holding one of `markers`. `file` need not exist yet.
fn marker_dir(file: &Path, root: &Path, markers: &[&str]) -> Option<PathBuf> {
    file.ancestors()
        .skip(1)
        .take_while(|dir| dir.starts_with(root))
        .find(|dir| has_marker(dir, markers))
        .map(Path::to_path_buf)
}

/// Whether `dir` holds a regular file named by one of `markers`; a `*.ext`
/// marker matches any file with that extension. A symlink never counts, so a
/// link planted in the worktree cannot pull a contract's run directory.
fn has_marker(dir: &Path, markers: &[&str]) -> bool {
    markers
        .iter()
        .any(|marker| match marker.strip_prefix("*.") {
            Some(extension) => {
                std::fs::read_dir(dir)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|entry| {
                        let path = entry.path();
                        path.extension().is_some_and(|ext| ext == extension)
                            && is_regular_no_follow(&path)
                    })
            }
            None => is_regular_no_follow(&dir.join(marker)),
        })
}

#[cfg(test)]
#[path = "run_dir_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "run_dir_build_tests.rs"]
mod build_tests;
