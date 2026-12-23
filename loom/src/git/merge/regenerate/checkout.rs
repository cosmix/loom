//! The temporary checkout a regeneration's commands run in, and the git that
//! judges it.
//!
//! The commands may write everything in the checkout, its `.git` included,
//! where a planted configuration or attribute would name a program git runs
//! unconfined. So once a command may have run, loom's git never discovers that
//! `.git`: a [`WorkTree`] names the repository's common git directory, the
//! checkout as the work tree and an index in a directory no command can write
//! (the model is `stage_cache::base_checkout`). Everything that touches the
//! repository itself is object plumbing over a private index.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs::{File, Metadata};
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::process::Output;
use std::time::{Duration, SystemTime};

use anyhow::{bail, ensure, Context, Result};
use tempfile::TempDir;

use super::super::index_conflict::index_git;
use super::path_state::{find, is_executable, state_of, Found, PathState};
use super::shown;
use crate::fs::no_follow_tree::remove_entry;
use crate::git::runner::{run_git_checked, run_git_checked_bytes, run_git_with_env};
use crate::plan::regenerated::is_regenerated;
use crate::plan::schema::RegeneratedPath;

/// Name prefix of every directory an attempt makes in its scratch parent.
pub(super) const CHECKOUT_PREFIX: &str = "loom-regen-";

/// Name prefix of the directory holding an attempt's private indexes; it
/// starts with [`CHECKOUT_PREFIX`], so the sweep finds it too.
pub(super) const INDEX_PREFIX: &str = "loom-regen-index-";

/// Attempts run one at a time and end long before this, so an older directory
/// was left by a daemon that died.
const STALE_CHECKOUT_AGE: Duration = Duration::from_secs(2 * 60 * 60);

/// A detached checkout of one commit, removed on drop with everything beside
/// it in its directory.
pub(super) struct Checkout {
    dir: TempDir,
    root: PathBuf,
}

impl Checkout {
    /// Check out `commit` of the repository whose common git directory is
    /// `common` at `<new directory in parent>/checkout`.
    pub(super) fn create(parent: &Path, common: &str, commit: &str) -> Result<Self> {
        let dir = tempfile::Builder::new()
            .prefix(CHECKOUT_PREFIX)
            .tempdir_in(parent)
            .with_context(|| format!("cannot create a checkout under {}", parent.display()))?;
        let root = dir.path().join("checkout");
        let target = root
            .to_str()
            .context("the scratch directory is not UTF-8")?;
        let clone = [
            "clone",
            "--quiet",
            "--shared",
            "--no-checkout",
            "--",
            common,
            target,
        ];
        run_git_checked(&clone, dir.path())?;
        run_git_checked(&["checkout", "--quiet", "--detach", commit], &root)?;
        Ok(Self { dir, root })
    }

    pub(super) fn root(&self) -> &Path {
        &self.root
    }
}

impl Drop for Checkout {
    fn drop(&mut self) {
        remove_or_warn(self.dir.path());
    }
}

/// Remove the directory `path`, also one holding directories closed to writes
/// (go's module cache), which `TempDir` cannot empty.
fn remove_or_warn(path: &Path) {
    let removed = || -> Result<()> {
        let parent = path.parent().context("no parent directory")?;
        let name = path.file_name().context("no directory name")?;
        remove_entry(File::open(parent)?.as_fd(), name, 0)?;
        Ok(())
    };
    if let Err(error) = removed() {
        tracing::warn!(
            path = %path.display(),
            error = %format!("{error:#}"),
            "failed to remove a temporary regeneration directory"
        );
    }
}

/// The repository's common git directory, absolute.
pub(super) fn common_dir(repo: &Path) -> Result<String> {
    let args = ["rev-parse", "--path-format=absolute", "--git-common-dir"];
    run_git_checked(&args, repo)
}

/// Remove what an attempt of a daemon that died left in `parent`.
pub(super) fn remove_stale_checkouts(parent: &Path) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    let now = SystemTime::now();
    for entry in entries.flatten() {
        let ours = entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(CHECKOUT_PREFIX));
        let stale = |meta: Metadata| {
            let age = meta
                .modified()
                .ok()
                .and_then(|at| now.duration_since(at).ok());
            meta.is_dir() && age.is_some_and(|age| age > STALE_CHECKOUT_AGE)
        };
        if ours && entry.metadata().is_ok_and(stale) {
            remove_or_warn(&entry.path());
        }
    }
}

/// The conflict tree `tree` with each of `paths` set to what `target` holds,
/// and a commit of it with no parent. Writes objects of `repo` and the private
/// `index`, never its work tree.
pub(super) fn input_tree(
    repo: &Path,
    index: &Path,
    target: &str,
    tree: &str,
    paths: &[String],
) -> Result<(String, String)> {
    let env = [("GIT_INDEX_FILE", index.as_os_str())];
    index_git(repo, &["read-tree", tree], &env)?;
    for path in paths {
        match target_entry(repo, target, path)? {
            Some(entry) => {
                let cacheinfo = format!("{entry},{path}");
                let add = ["update-index", "--add", "--cacheinfo", &cacheinfo];
                index_git(repo, &add, &env)?;
            }
            None => {
                let remove = ["update-index", "--force-remove", "--", path];
                index_git(repo, &remove, &env)?;
            }
        }
    }
    let input = index_git(repo, &["write-tree"], &env)?;
    let identity = [
        ("GIT_AUTHOR_NAME", OsStr::new("loom")),
        ("GIT_AUTHOR_EMAIL", OsStr::new("loom@localhost")),
        ("GIT_COMMITTER_NAME", OsStr::new("loom")),
        ("GIT_COMMITTER_EMAIL", OsStr::new("loom@localhost")),
    ];
    let commit = [
        "-c",
        "commit.gpgsign=false",
        "commit-tree",
        &input,
        "-m",
        "regenerate",
    ];
    let commit = index_git(repo, &commit, &identity)?;
    Ok((input, commit))
}

/// `<mode>,<oid>` of `path` in `target`; `None` when it holds nothing there.
fn target_entry(repo: &Path, target: &str, path: &str) -> Result<Option<String>> {
    let args = ["ls-tree", "--full-tree", "-z", target, "--", path];
    let listing = nul_paths(&run_git_checked_bytes(&args, repo)?)?;
    let Some(entry) = listing.first() else {
        return Ok(None);
    };
    let (meta, _) = entry.split_once('\t').context("malformed ls-tree entry")?;
    let fields: Vec<&str> = meta.split(' ').collect();
    let [mode, kind, oid] = fields.as_slice() else {
        bail!("malformed ls-tree entry for {}", shown(path));
    };
    ensure!(
        *kind != "tree",
        "{} is a directory on the target",
        shown(path)
    );
    Ok(Some(format!("{mode},{oid}")))
}

/// The paths that differ between two trees of `repo`.
pub(super) fn changed_between(repo: &Path, from: &str, to: &str) -> Result<Vec<String>> {
    let args = ["diff-tree", "-r", "--name-only", "-z", from, to];
    nul_paths(&run_git_checked_bytes(&args, repo)?)
}

/// Every path `target`, `branch` or the conflict tree tracks that the input
/// tree `input` does not: git would take a file the commands put there for a
/// new one, and hide it under an ignore rule.
pub(super) fn tracked_only_elsewhere(
    repo: &Path,
    [target, branch, conflict]: [&str; 3],
    input: &str,
) -> Result<BTreeSet<String>> {
    let tracked = |tree: &str| -> Result<Vec<String>> {
        let args = ["ls-tree", "-r", "--full-tree", "--name-only", "-z", tree];
        nul_paths(&run_git_checked_bytes(&args, repo)?)
    };
    let mut paths = BTreeSet::new();
    for tree in [target, branch, conflict] {
        paths.extend(tracked(tree)?);
    }
    for path in tracked(input)? {
        paths.remove(&path);
    }
    Ok(paths)
}

/// The NUL-terminated records of `listing`. A name that is not UTF-8 fails:
/// dropped, it could hide a write outside the declared paths.
fn nul_paths(listing: &[u8]) -> Result<Vec<String>> {
    listing
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
        .map(|record| {
            let path = std::str::from_utf8(record).context("a path is not UTF-8")?;
            Ok(path.to_string())
        })
        .collect()
}

/// What a listing of the checkout found, each path with its state.
pub(super) struct Changes {
    /// Tracked paths that differ from the input tree, untracked paths that are
    /// not ignored, and files at paths another tree tracks.
    pub(super) seen: BTreeMap<String, PathState>,
    /// Ignored files under a declared glob that no tree tracks.
    pub(super) ignored: BTreeMap<String, PathState>,
}

/// The checkout seen through the repository's git directory and a private
/// index filled with the input tree (see the module docs).
pub(super) struct WorkTree<'a> {
    common: &'a str,
    root: &'a Path,
    index: PathBuf,
}

impl<'a> WorkTree<'a> {
    pub(super) fn new(common: &'a str, root: &'a Path, index: &Path, input: &str) -> Result<Self> {
        let tree = Self {
            common,
            root,
            index: index.to_path_buf(),
        };
        tree.checked(&["read-tree", input])?;
        Ok(tree)
    }

    /// What differs from the input tree. `elsewhere` is
    /// [`tracked_only_elsewhere`], which no ignore rule hides; `declared` are
    /// the plan's entries, the only place an ignored file matters.
    pub(super) fn changes(
        &self,
        elsewhere: &BTreeSet<String>,
        declared: &[RegeneratedPath],
    ) -> Result<Changes> {
        // Refreshes the entries it can; its exit code says that others differ.
        self.plumbing(&["update-index", "-q", "--refresh"])?;
        let mut seen = self.listed(&["diff-files", "--name-only", "-z"])?;
        let others = ["ls-files", "--others", "--exclude-standard", "-z"];
        seen.extend(self.listed(&others)?);
        for path in elsewhere {
            if matches!(find(self.root, path)?, Found::File(_) | Found::Link) {
                seen.insert(path.clone());
            }
        }
        let ignored = [
            "ls-files",
            "--others",
            "--ignored",
            "--exclude-standard",
            "-z",
        ];
        let mut ignored = self.listed(&ignored)?;
        ignored.retain(|path| !elsewhere.contains(path) && is_regenerated(path, declared));
        Ok(Changes {
            seen: self.states(seen),
            ignored: self.states(ignored),
        })
    }

    fn listed(&self, args: &[&str]) -> Result<BTreeSet<String>> {
        Ok(nul_paths(&self.checked(args)?)?.into_iter().collect())
    }

    fn states(&self, paths: BTreeSet<String>) -> BTreeMap<String, PathState> {
        paths
            .into_iter()
            .map(|path| {
                let state = state_of(self.root, &path);
                (path, state)
            })
            .collect()
    }

    /// The input tree with each of `paths` as it stands in the checkout,
    /// written to the repository's object store.
    pub(super) fn store(&self, paths: &[&str]) -> Result<String> {
        for path in paths {
            match find(self.root, path)? {
                Found::Absent => {
                    self.checked(&["update-index", "--force-remove", "--", path])?;
                }
                Found::File(meta) => self.store_file(path, &meta)?,
                Found::Link | Found::LinkedParent => bail!("a symlink at {}", shown(path)),
                // A directory where the input tree holds a file: the files
                // below are listed, and stored, as paths of their own. A
                // listed name ending in `/` is a nested repository.
                Found::Other if !path.ends_with('/') && self.root.join(path).is_dir() => {
                    self.remove_replaced(path)?;
                }
                Found::Other => bail!("not a regular file: {}", shown(path)),
            }
        }
        text(self.checked(&["write-tree"])?)
    }

    /// Drop `path`, now a directory, from the index. A submodule stays a
    /// failure: nothing below it is listed, so it would be lost.
    fn remove_replaced(&self, path: &str) -> Result<()> {
        let entries = self.checked(&["ls-files", "--stage", "-z", "--", path])?;
        let submodule = entries
            .split(|byte| *byte == 0)
            .any(|entry| entry.starts_with(b"160000 "));
        ensure!(!submodule, "not a regular file: {}", shown(path));
        self.checked(&["update-index", "--force-remove", "--", path])?;
        Ok(())
    }

    fn store_file(&self, path: &str, meta: &Metadata) -> Result<()> {
        let file = self.root.join(path);
        let file = file.to_str().context("the checkout path is not UTF-8")?;
        let oid = text(self.checked(&["hash-object", "-w", "--path", path, "--", file])?)?;
        let mode = if is_executable(meta) {
            "100755"
        } else {
            "100644"
        };
        let cacheinfo = format!("{mode},{oid},{path}");
        // `--replace`: a file may stand where the input tree holds a directory,
        // and a directory where it holds a file.
        let add = [
            "update-index",
            "--add",
            "--replace",
            "--cacheinfo",
            &cacheinfo,
        ];
        self.checked(&add)?;
        Ok(())
    }

    /// The one way loom's git looks at the checkout. `core.splitIndex=false`
    /// keeps git from writing a shared index file into the repository.
    fn plumbing(&self, args: &[&str]) -> Result<Output> {
        let env = [
            ("GIT_DIR", OsStr::new(self.common)),
            ("GIT_WORK_TREE", self.root.as_os_str()),
            ("GIT_INDEX_FILE", self.index.as_os_str()),
        ];
        let argv = [&["-c", "core.splitIndex=false"], args].concat();
        run_git_with_env(&argv, &env, self.root)
    }

    fn checked(&self, args: &[&str]) -> Result<Vec<u8>> {
        let output = self.plumbing(args)?;
        ensure!(
            output.status.success(),
            "git {} failed in the regeneration checkout: {}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&output.stderr).trim()
        );
        Ok(output.stdout)
    }
}

fn text(stdout: Vec<u8>) -> Result<String> {
    let stdout = String::from_utf8(stdout).context("git printed no text")?;
    Ok(stdout.trim().to_string())
}
