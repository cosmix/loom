//! What a relayed commit of a stage session may carry.
//!
//! The party that must pass a contract may not write it. Before the freeze a
//! contract or harness file belongs to the stage's contract writer, which
//! never commits; after it, a frozen file changes only through an accepted
//! contract dispute. The guard judges the two ids the request names, the
//! parent and the tree the commit then requires, never HEAD or the index: a
//! session can move either between this check and the commit.
//!
//! A session's sandbox may deny it the frozen files while another writer in
//! the worktree changed one, so a refusal after the freeze also puts loom's
//! frozen copy back.

use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use anyhow::{Context, Result as AnyResult};

use crate::fs::safe_fs::{safe_create_dir_all_in_workdir, safe_open_dirfd};
use crate::fs::safe_replace::restore_no_follow;
use crate::git::worktree::WorktreeGit;
use crate::host_verify::store::lock_stage;
use crate::models::dispute::strip_control;
use crate::models::stage::Stage;
use crate::validation::lower_hex;
use crate::verify::contracts::frozen_restore::read_frozen;
use crate::verify::contracts::store::{load_freeze, FreezeRecord};
use crate::verify::contracts::{is_contract_or_harness, normalize};

#[path = "commit_guard_blob.rs"]
mod blob;

/// The most paths one refusal names.
const MAX_NAMED_PATHS: usize = 20;

/// The mode of a frozen file put back where none is.
const RESTORED_MODE: u32 = 0o644;

/// A path the commit changes, inside the stage's working directory.
struct Touched {
    /// Relative to the worktree root, as git prints it.
    path: String,
    /// Relative to the stage's working directory, as the plan and the freeze
    /// record name it.
    rel: String,
}

/// Refuses a stage-session commit that touches a contract or harness file
/// before the freeze, or changes a frozen file after it. `head` and `tree` are
/// the payload's `expected_head` and `expected_tree`: the parent and the tree
/// the commit will take.
pub(super) fn guard_stage_commit(
    work_dir: &Path,
    stage: &Stage,
    git: &WorktreeGit,
    head: &str,
    tree: &str,
) -> Result<(), String> {
    if stage.contracts.is_empty() && stage.harness.is_empty() {
        return Ok(());
    }
    let working_dir = stage.working_dir.as_deref();
    let touched: Vec<Touched> = changed_paths(git, head, tree)?
        .into_iter()
        .filter_map(|path| {
            let rel = stage_path(&path, working_dir)?;
            Some(Touched { path, rel })
        })
        .collect();
    let record = load_freeze(work_dir, &stage.id).map_err(|error| {
        format!(
            "the freeze record of stage {} cannot be read: {error:#}",
            stage.id
        )
    })?;
    match record {
        None => before_freeze(stage, &touched),
        Some(record) => after_freeze(work_dir, git, tree, &record, touched),
    }
}

/// Every path whose entry differs between `head` and `tree`; a rename lists
/// both its ends.
fn changed_paths(git: &WorktreeGit, head: &str, tree: &str) -> Result<Vec<String>, String> {
    for (name, id) in [("expected_head", head), ("expected_tree", tree)] {
        if !lower_hex(id, &[40, 64]) {
            return Err(format!(
                "{name} must be a full lowercase object id, got {id:?}"
            ));
        }
    }
    let args = [
        "diff-tree",
        "-r",
        "--name-only",
        "-z",
        "--no-renames",
        "--ignore-submodules=none",
        head,
        tree,
    ];
    let listing = git
        .run_checked(&args)
        .map_err(|error| format!("the paths of the commit cannot be read: {error:#}"))?;
    Ok(listing
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect())
}

/// `path`, relative to the worktree root, as a path relative to the stage's
/// working directory; `None` outside it.
fn stage_path(path: &str, working_dir: Option<&str>) -> Option<String> {
    let prefix = normalize(working_dir.unwrap_or("."));
    let rel = Path::new(path).strip_prefix(prefix).ok()?;
    rel.to_str().map(str::to_string)
}

/// Until the freeze every contract and harness path is the contract writer's.
fn before_freeze(stage: &Stage, touched: &[Touched]) -> Result<(), String> {
    // `./tests/**` names what the capsule denies for it: `tests/**`.
    let harness: Vec<String> = stage.harness.iter().map(|glob| normalize(glob)).collect();
    let offending: Vec<&str> = touched
        .iter()
        .filter(|t| is_contract_or_harness(&t.rel, &stage.contracts, &harness))
        .map(|t| t.path.as_str())
        .collect();
    if offending.is_empty() {
        return Ok(());
    }
    Err(format!(
        "commit refused: {} are contract or harness files of stage {}, written only by its \
         contract writer until the freeze",
        named(offending),
        stage.id
    ))
}

/// After the freeze the commit must hold the frozen bytes of each frozen file
/// it touches (see [`blob`]). A file the record does not hold is free, as it is
/// for the completion check.
fn after_freeze(
    work_dir: &Path,
    git: &WorktreeGit,
    tree: &str,
    record: &FreezeRecord,
    touched: Vec<Touched>,
) -> Result<(), String> {
    let mut unchecked = None;
    let offending: Vec<Touched> = touched
        .into_iter()
        .filter(|t| match holds_frozen(work_dir, git, tree, record, t) {
            Ok(held) => !held,
            // What cannot be read is no proof of the frozen file.
            Err(error) => {
                unchecked.get_or_insert((t.path.clone(), error));
                true
            }
        })
        .collect();
    if offending.is_empty() {
        return Ok(());
    }
    let failed = put_back(work_dir, git, &record.stage_id, &offending);
    let mut refusal = format!(
        "commit refused: {} differ from the frozen contract files of stage {}; a contract change \
         goes through a contract dispute",
        named(offending.iter().map(|t| t.path.as_str()).collect()),
        record.stage_id
    );
    if let Some((path, error)) = unchecked {
        let error = strip_control(&format!("{error:#}"), &[]);
        let path = strip_control(&path, &[]);
        refusal.push_str(&format!("; loom could not check {path}: {error}"));
    }
    if failed.len() < offending.len() {
        refusal.push_str(
            "; loom put the frozen copies back in the worktree: stage them again and commit",
        );
    }
    if let Some((_, error)) = failed.first() {
        let error = strip_control(&format!("{error:#}"), &[]);
        let paths = named(failed.iter().map(|(path, _)| *path).collect());
        refusal.push_str(&format!("; loom could not put back {paths}: {error}"));
    }
    Err(refusal)
}

/// Whether `tree` holds what the record froze for `touched`; true for a path
/// the record does not hold.
fn holds_frozen(
    work_dir: &Path,
    git: &WorktreeGit,
    tree: &str,
    record: &FreezeRecord,
    touched: &Touched,
) -> AnyResult<bool> {
    let Some(file) = record.files.iter().find(|file| file.path == touched.rel) else {
        return Ok(true);
    };
    let frozen = read_frozen(work_dir, record, &file.path, &file.sha256)?;
    blob::holds(git, tree, &touched.path, &frozen)
}

/// Put the frozen copy of each offending file back in the worktree; returns
/// the paths that could not be, each with its error. The stage lock is the one
/// an accepted ruling and a trial's undo write frozen files under, and the
/// record is read again beneath it, so a replacement accepted since the
/// refusal was decided is not undone.
fn put_back<'t>(
    work_dir: &Path,
    git: &WorktreeGit,
    stage_id: &str,
    offending: &'t [Touched],
) -> Vec<(&'t str, anyhow::Error)> {
    let locked = lock_stage(work_dir, stage_id).and_then(|lock| {
        let record = load_freeze(work_dir, stage_id)?.context("the freeze record is gone")?;
        Ok((lock, record))
    });
    let (_lock, record) = match locked {
        Ok(locked) => locked,
        Err(error) => {
            let error = format!("{error:#}");
            return offending
                .iter()
                .map(|t| (t.path.as_str(), anyhow::Error::msg(error.clone())))
                .collect();
        }
    };
    offending
        .iter()
        .filter_map(|t| {
            let error = put_back_one(work_dir, git.work_tree(), &record, t).err()?;
            Some((t.path.as_str(), error))
        })
        .collect()
}

fn put_back_one(
    work_dir: &Path,
    worktree: &Path,
    record: &FreezeRecord,
    touched: &Touched,
) -> AnyResult<()> {
    let frozen = record
        .files
        .iter()
        .find(|file| file.path == touched.rel)
        .context("it is no longer frozen")?;
    let content = read_frozen(work_dir, record, &frozen.path, &frozen.sha256)?;
    let target = Path::new(&touched.path);
    // Setuid, setgid and sticky bits are dropped.
    let mode = std::fs::symlink_metadata(worktree.join(target))
        .map_or(RESTORED_MODE, |meta| meta.permissions().mode() & 0o777);
    if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty()) {
        let root = safe_open_dirfd(worktree)?;
        safe_create_dir_all_in_workdir(root.as_raw_fd(), parent, 0o755)?;
    }
    restore_no_follow(worktree, target, &content, mode)
}

/// `paths` for a refusal: sorted, without control characters, at most
/// [`MAX_NAMED_PATHS`] of them and then a count.
fn named(mut paths: Vec<&str>) -> String {
    paths.sort_unstable();
    let shown: Vec<String> = paths
        .iter()
        .take(MAX_NAMED_PATHS)
        .map(|path| strip_control(path, &[]))
        .collect();
    let shown = shown.join(", ");
    match paths.len().saturating_sub(MAX_NAMED_PATHS) {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}
