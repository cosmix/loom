//! A merge whose every conflicted path is a regenerated output of the plan
//! (`loom.regenerated`) is resolved by running the declared commands over the
//! merged inputs in a temporary checkout, outside the merge lock. The result
//! is stored by [`super::regenerated_store`] and merged by `merge_stage`,
//! which runs no command.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, Context, Result};

use super::index_conflict::merge_resolving_index;
use super::regenerated_store::{lookup, record, tree_exists, StoreKey, StoredOutcome};
use super::tree::{rev_parse, TreeMerge};
use crate::models::dispute::strip_control;
use crate::models::stage::CommandConfinement;
use crate::plan::regenerated::{is_regenerated, matching};
use crate::plan::schema::{ProvisionEntry, RegeneratedPath};
use crate::utils::truncate_for_display;

mod checkout;
mod commands;
mod path_state;

use checkout::{Changes, Checkout, WorkTree};
use commands::{provision, refuse_leaving_dir, require_dir, run_commands};
use path_state::PathState;

/// Most characters of one command, path or runner message in a reason.
const SHOWN_CHARS: usize = 300;

/// Most characters of a whole reason: two shown texts and loom's own words.
const REASON_CHARS: usize = 2 * SHOWN_CHARS + 100;

/// The reason [`regenerate_conflict`] gives for a merge whose earlier
/// attempt failed; the daemon prints a fresh failure once and stays quiet on
/// this one.
pub const EARLIER_ATTEMPT_FAILED: &str = "an earlier attempt to regenerate this merge failed";

/// The reason for a stage whose commands run unconfined.
pub const REFUSED_UNCONFINED: &str =
    "regenerating a merge needs confined commands; this stage runs them unconfined";

/// What one regeneration attempt reads.
pub struct RegenerationInputs<'a> {
    /// The repository root; every git command uses its object store and config.
    pub repo: &'a Path,
    /// The work directory (`.loom/work`) holding the store.
    pub work_dir: &'a Path,
    /// A loom-owned directory the temporary checkout is made in.
    pub scratch_parent: &'a Path,
    /// The target revision: a full ref name or a commit id.
    pub target: &'a str,
    /// The stage branch revision: a full ref name or a commit id.
    pub branch: &'a str,
    /// The plan's `loom.regenerated` snapshot.
    pub entries: &'a [RegeneratedPath],
    /// The plan's `loom.provision` snapshot.
    pub provision: &'a [ProvisionEntry],
    /// The stage's effective command confinement.
    pub confinement: CommandConfinement,
}

/// The outcome of [`regenerate_conflict`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Regeneration {
    /// No entries, a clean merge, a conflicted path outside every glob, or a
    /// conflict git tells in a message only: nothing ran and nothing was
    /// stored.
    NotApplicable,
    /// The regenerated tree is stored for this exact merge.
    Stored { tree: String },
    /// The attempt failed or was refused; recorded when the merge could be
    /// keyed, so the same merge is not attempted again.
    Failed { reason: String },
}

/// Runs the plan's commands for a regeneration. The daemon's implementation
/// runs them confined; tests pass a plain runner.
pub trait RegenerationRunner {
    /// Whether the reasons `provision` and `run` give already name the
    /// command; a reason that does not is prefixed with it.
    fn names_command(&self) -> bool {
        false
    }
    /// Run one provision entry in the checkout at `root`; `Err` is the reason.
    fn provision(&self, entry: &ProvisionEntry, root: &Path) -> Result<(), String>;
    /// Run `command` (`sh -c`) in `working_dir` with `tree`, the checkout
    /// root, as the only writable tree. `Ok` on exit 0; `Err` is the reason
    /// (a non-zero exit, a timeout, a launch failure).
    fn run(&self, command: &str, tree: &Path, working_dir: &Path) -> Result<(), String>;
}

/// Regenerate the conflicted outputs of the merge of `inputs.branch` into
/// `inputs.target` and store the result. Runs commands for minutes, so no
/// caller may hold the merge lock.
pub fn regenerate_conflict(
    inputs: &RegenerationInputs<'_>,
    runner: &dyn RegenerationRunner,
) -> Regeneration {
    let Some(merge) = conflicted_merge(inputs) else {
        return Regeneration::NotApplicable;
    };
    match lookup(inputs.work_dir, merge.key()) {
        Some(StoredOutcome::Resolved { tree }) if tree_exists(inputs.repo, &tree) => {
            return Regeneration::Stored { tree };
        }
        Some(StoredOutcome::Failed) => {
            return Regeneration::Failed {
                reason: EARLIER_ATTEMPT_FAILED.to_string(),
            };
        }
        _ => {}
    }
    let result = match inputs.confinement {
        CommandConfinement::Confined => attempt(inputs, runner, &merge),
        CommandConfinement::Inherit => Err(anyhow!(REFUSED_UNCONFINED)),
    };
    settle(inputs.work_dir, &merge, result)
}

/// A merge every conflicted path of which some entry regenerates.
struct ConflictedMerge {
    /// Full commit ids: git writes the names it is given into the conflict
    /// markers, so only ids give the conflict tree the store is keyed by.
    target: String,
    branch: String,
    /// The conflict tree `git merge-tree` wrote.
    tree: String,
    paths: Vec<String>,
}

impl ConflictedMerge {
    fn key(&self) -> StoreKey<'_> {
        StoreKey {
            target: &self.target,
            branch: &self.branch,
            conflict: &self.tree,
        }
    }
}

/// The merge to regenerate; `None` when regeneration does not apply. A git
/// failure is `None` too: the caller's own merge meets and reports it.
fn conflicted_merge(inputs: &RegenerationInputs<'_>) -> Option<ConflictedMerge> {
    if inputs.entries.is_empty() {
        return None;
    }
    let merged = || -> Result<_> {
        let target = rev_parse(inputs.repo, inputs.target)?;
        let branch = rev_parse(inputs.repo, inputs.branch)?;
        let merged = merge_resolving_index(inputs.repo, &target, &branch)?;
        Ok((target, branch, merged))
    };
    let (target, branch, (merged, unlisted)) = match merged() {
        Ok(merged) => merged,
        Err(error) => {
            tracing::debug!(
                error = %format!("{error:#}"),
                "cannot tell whether a merge can be regenerated"
            );
            return None;
        }
    };
    let TreeMerge::Conflict { tree, paths } = merged else {
        return None;
    };
    if unlisted {
        return None;
    }
    let covered = paths
        .iter()
        .all(|path| is_regenerated(path, inputs.entries));
    (!paths.is_empty() && covered).then_some(ConflictedMerge {
        target,
        branch,
        tree,
        paths,
    })
}

/// Record how the attempt ended. A tree that cannot be stored is a failure:
/// the merge reads the store and would find nothing.
fn settle(work_dir: &Path, merge: &ConflictedMerge, result: Result<String>) -> Regeneration {
    let result = result.and_then(|tree| {
        let outcome = StoredOutcome::Resolved { tree: tree.clone() };
        record(work_dir, merge.key(), &outcome).context("cannot store the regenerated tree")?;
        Ok(tree)
    });
    match result {
        Ok(tree) => Regeneration::Stored { tree },
        Err(error) => {
            if let Err(error) = record(work_dir, merge.key(), &StoredOutcome::Failed) {
                tracing::warn!(
                    error = %format!("{error:#}"),
                    "cannot record a failed regeneration; it will be attempted again"
                );
            }
            Regeneration::Failed {
                reason: cut(&format!("{error:#}"), REASON_CHARS),
            }
        }
    }
}

/// Run the commands over the merged inputs and return the tree they made.
fn attempt(
    inputs: &RegenerationInputs<'_>,
    runner: &dyn RegenerationRunner,
    merge: &ConflictedMerge,
) -> Result<String> {
    let ran = entries_to_run(&merge.paths, inputs.entries);
    for entry in &ran {
        refuse_leaving_dir(&entry.working_dir)?;
    }
    let parent = scratch_parent(inputs.scratch_parent)?;
    // Beside the checkout, where no command can write.
    let indexes = tempfile::Builder::new()
        .prefix(checkout::INDEX_PREFIX)
        .tempdir_in(&parent)
        .context("cannot create a directory for the private indexes")?;
    let index = |name: &str| indexes.path().join(name);
    let (input, commit) = checkout::input_tree(
        inputs.repo,
        &index("input"),
        &merge.target,
        &merge.tree,
        &merge.paths,
    )?;
    checkout::remove_stale_checkouts(&parent);
    let common = checkout::common_dir(inputs.repo)?;
    let checkout = Checkout::create(&parent, &common, &commit)?;
    let root = checkout.root();
    for entry in &ran {
        require_dir(root, &entry.working_dir)?;
    }

    let tips = [&merge.target, &merge.branch, &merge.tree].map(String::as_str);
    let elsewhere = checkout::tracked_only_elsewhere(inputs.repo, tips, &input)?;
    let tree = WorkTree::new(&common, root, &index("changes"), &input)?;
    provision(inputs.provision, runner, root)?;
    let before = tree.changes(&elsewhere, inputs.entries)?;
    run_commands(&ran, runner, root)?;
    let after = tree.changes(&elsewhere, inputs.entries)?;

    let changed = outputs_to_store(&before, &after, &ran)?;
    let result = WorkTree::new(&common, root, &index("result"), &input)?.store(&changed)?;
    // After the store, which names the link that stands at a tracked path.
    require_no_new_ignored(&before.ignored, &after.ignored)?;
    let landed = checkout::changed_between(inputs.repo, &input, &result)?;
    require_declared(landed.iter().map(String::as_str), &ran)?;
    Ok(result)
}

/// The declared outputs to store, once the commands wrote nothing they may
/// not: every one that differs from the input tree, also one the provision
/// already rewrote, since the input tree holds the target's stale copy.
fn outputs_to_store<'a>(
    before: &Changes,
    after: &'a Changes,
    ran: &[RegeneratedPath],
) -> Result<Vec<&'a str>> {
    require_declared(differing(&before.seen, &after.seen), ran)?;
    let declared = after.seen.keys().map(String::as_str);
    Ok(declared.filter(|path| is_regenerated(path, ran)).collect())
}

/// A file the commands made or changed that git ignores and no tree tracks
/// cannot be committed, and a tree without it may refer to it.
fn require_no_new_ignored(
    before: &BTreeMap<String, PathState>,
    after: &BTreeMap<String, PathState>,
) -> Result<()> {
    let made = after
        .iter()
        .find(|(path, state)| before.get(*path) != Some(*state));
    if let Some((path, _)) = made {
        bail!(
            "written under a declared path but ignored by git: {}",
            shown(path)
        );
    }
    Ok(())
}

/// The entries that regenerate a conflicted path, once each, in plan order.
fn entries_to_run(paths: &[String], entries: &[RegeneratedPath]) -> Vec<RegeneratedPath> {
    let matched: Vec<&RegeneratedPath> = paths
        .iter()
        .flat_map(|path| matching(path, entries))
        .collect();
    entries
        .iter()
        .filter(|entry| matched.iter().any(|found| std::ptr::eq(*found, *entry)))
        .cloned()
        .collect()
}

/// The scratch parent, made and canonical: git reads the private index paths
/// from other directories, so they must be absolute.
fn scratch_parent(path: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(path)
        .and_then(|()| path.canonicalize())
        .with_context(|| format!("cannot create {}", path.display()))
}

/// The paths whose state differs between the two listings, sorted. A path in
/// one listing alone differs: the commands made or restored it.
fn differing<'a>(
    before: &'a BTreeMap<String, PathState>,
    after: &'a BTreeMap<String, PathState>,
) -> impl Iterator<Item = &'a str> {
    let mut paths: Vec<&str> = before
        .keys()
        .chain(after.keys())
        .filter(|path| before.get(*path) != after.get(*path))
        .map(String::as_str)
        .collect();
    paths.sort_unstable();
    paths.into_iter()
}

fn require_declared<'a>(
    mut paths: impl Iterator<Item = &'a str>,
    ran: &[RegeneratedPath],
) -> Result<()> {
    if let Some(path) = paths.find(|path| !is_regenerated(path, ran)) {
        bail!("outside the declared paths: {}", shown(path));
    }
    Ok(())
}

/// Plan, repository or command text as one short line of a reason.
fn shown(text: &str) -> String {
    cut(text, SHOWN_CHARS)
}

/// Whitespace is collapsed first, so a line break becomes a space and does not
/// join two words when the control characters go.
fn cut(text: &str, chars: usize) -> String {
    strip_control(&truncate_for_display(text, chars), &[])
}

#[cfg(test)]
mod tests;
