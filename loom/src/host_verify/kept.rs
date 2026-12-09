//! The kept-pass ledger: which acceptance passes of a stage's earlier jobs a
//! completion may hold or accept without running the criterion again.
//!
//! A pass names the stage change set it ran on (`KeptPasses::trees`) and the
//! criterion's digests: its contract and the execution identity the pass cache
//! binds. While another criterion fails, a completion holds every pass whose
//! contract still matches ([`kept_indices`]). Before the job may pass, every
//! held criterion runs ([`must_run`]), except a test-runner criterion whose
//! execution identity is unchanged and whose every file changed since its pass
//! is vouched for by a conclusive run of the impact-selected tests gate.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{CriterionOutcome, JobKind, RunOrigin};
use crate::git::worktree::WorktreeGit;
use crate::models::stage::{Stage, StageType};
use crate::verify::criteria::CachePolicy;
use crate::verify::review::fingerprint::compute_local;

/// The value `ChangeFingerprint::files` gives a deleted path.
const DELETED: &str = "deleted";

/// A stage change set: checkout-relative path to content hash, or "deleted".
/// The shape of `verify::review::fingerprint::ChangeFingerprint::files`.
pub type TreeFiles = BTreeMap<String, String>;

/// What a set of kept passes is valid for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptBinding {
    pub session_id: String,
    pub policy: String,
    pub base: String,
}

/// What identifies a criterion's run apart from the tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CriterionDigest {
    /// The criterion's contract digest (`contract_digests`).
    pub contract: String,
    /// Its execution identity (`execution_digests`); `None` when it cannot be bound.
    pub execution: Option<String>,
}

/// One criterion's pass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptPass {
    /// The criterion's digests when it passed.
    pub digest: CriterionDigest,
    /// Key into `KeptPasses::trees`: the change set the criterion ran on.
    pub tree: String,
}

/// The acceptance passes of a stage's latest jobs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptPasses {
    pub binding: KeptBinding,
    pub passes: BTreeMap<usize, KeptPass>,
    pub trees: BTreeMap<String, TreeFiles>,
}

/// The change set a job ran on: its id and its files.
#[derive(Debug, Clone, Copy)]
pub struct StageTree<'a> {
    pub id: &'a str,
    pub files: &'a TreeFiles,
}

/// The change set a job runs on, as the ledger keys it.
pub(super) struct ChangeSet {
    /// Its [`tree_id`].
    pub(super) id: String,
    pub(super) files: TreeFiles,
}

impl ChangeSet {
    pub(super) fn tree(&self) -> StageTree<'_> {
        StageTree {
            id: &self.id,
            files: &self.files,
        }
    }
}

/// What a job knows when it decides which kept criteria must still run.
#[derive(Debug, Clone, Copy)]
pub struct Evidence<'a> {
    /// Per criterion: whether it is a test-runner criterion.
    pub test_runner: &'a [bool],
    /// Per criterion: its digests now.
    pub digests: &'a [Option<CriterionDigest>],
    /// The job's change set.
    pub now: &'a TreeFiles,
    /// What the impact gate vouches for; `None` when it gave no conclusive answer.
    pub vouched: Option<&'a BTreeSet<String>>,
}

/// Whether `stage` is of the kind whose jobs keep passes at all: a version 2
/// standard stage, which has the review gate and the impact-selected tests
/// behind it.
pub(super) fn keeps_passes(stage: &Stage) -> bool {
    stage.stage_type == StageType::Standard && stage.plan_version == 2
}

/// Whether a job may keep passes: a completion or a check of a stage that
/// `keeps_passes`, under the cache policy `Use`.
pub fn eligible(stage: &Stage, kind: JobKind, cache: CachePolicy) -> bool {
    let kind_keeps = kind == JobKind::Complete || kind == JobKind::Check;
    keeps_passes(stage) && cache == CachePolicy::Use && kind_keeps
}

/// The criterion indexes whose stored pass still holds: the binding equals
/// `binding`, the contract digest is unchanged and the pass's change set is
/// on record. Empty when `stored` is `None`.
pub fn kept_indices(
    stored: Option<&KeptPasses>,
    binding: &KeptBinding,
    digests: &[Option<CriterionDigest>],
) -> BTreeSet<usize> {
    let Some(stored) = stored.filter(|stored| stored.binding == *binding) else {
        return BTreeSet::new();
    };
    stored
        .passes
        .iter()
        .filter(|(index, pass)| {
            same_contract(digests, **index, pass) && stored.trees.contains_key(&pass.tree)
        })
        .map(|(index, _)| *index)
        .collect()
}

/// The ledger after a job's acceptance `outcomes` on `tree`: a failed
/// criterion loses its pass, a kept one keeps its pass and change set, any
/// other pass is stored with its digests and `tree`. A criterion with no
/// outcome keeps its stored pass while its contract is unchanged.
pub fn record_passes(
    stored: Option<KeptPasses>,
    binding: KeptBinding,
    digests: &[Option<CriterionDigest>],
    outcomes: &[CriterionOutcome],
    tree: StageTree<'_>,
) -> KeptPasses {
    let mut record = match stored {
        Some(stored) if stored.binding == binding => stored,
        _ => KeptPasses {
            binding,
            passes: BTreeMap::new(),
            trees: BTreeMap::new(),
        },
    };
    for outcome in outcomes {
        let Some(index) = acceptance_index(&outcome.label) else {
            continue;
        };
        if outcome.passed && outcome.origin == Some(RunOrigin::Kept) {
            continue;
        }
        let digest = digests.get(index).cloned().flatten();
        match digest.filter(|_| outcome.passed) {
            Some(digest) => {
                let tree = tree.id.to_string();
                record.passes.insert(index, KeptPass { digest, tree });
            }
            None => {
                record.passes.remove(&index);
            }
        }
    }
    record
        .passes
        .retain(|index, pass| same_contract(digests, *index, pass));
    if record.passes.values().any(|pass| pass.tree == tree.id) {
        record.trees.insert(tree.id.to_string(), tree.files.clone());
    }
    prune(&mut record);
    record
}

/// Drop every pass whose change set is not on record, then every change set
/// no pass references.
fn prune(record: &mut KeptPasses) {
    let trees = &record.trees;
    record
        .passes
        .retain(|_, pass| trees.contains_key(&pass.tree));
    let referenced: BTreeSet<&str> = record.passes.values().map(|p| p.tree.as_str()).collect();
    record
        .trees
        .retain(|id, _| referenced.contains(id.as_str()));
}

/// The indexes in `kept` that must run before the job may pass: every one
/// but a test-runner criterion whose stored pass, change set and execution
/// digest are on record, whose execution digest is unchanged, and whose every
/// path changed since that pass is in `evidence.vouched`.
pub fn must_run(
    stored: &KeptPasses,
    kept: &BTreeSet<usize>,
    evidence: Evidence<'_>,
) -> BTreeSet<usize> {
    kept.iter()
        .copied()
        .filter(|index| !vouched_for(stored, *index, &evidence))
        .collect()
}

/// Whether the pass of `index` stands for a run on `evidence.now`.
fn vouched_for(stored: &KeptPasses, index: usize, evidence: &Evidence<'_>) -> bool {
    if evidence.test_runner.get(index) != Some(&true) {
        return false;
    }
    let Some(pass) = stored.passes.get(&index) else {
        return false;
    };
    let Some(then) = stored.trees.get(&pass.tree) else {
        return false;
    };
    // An inconclusive gate is no evidence, whatever the drift.
    let Some(vouched) = evidence.vouched else {
        return false;
    };
    let Some(execution) = pass.digest.execution.as_ref() else {
        return false;
    };
    let Some(Some(now)) = evidence.digests.get(index) else {
        return false;
    };
    if now.execution.as_ref() != Some(execution) {
        return false;
    }
    drift(then, evidence.now).all(|path| vouched.contains(path))
}

/// Every path whose value differs between `then` and `now`, a path present
/// in only one of them included.
fn drift<'a>(then: &'a TreeFiles, now: &'a TreeFiles) -> impl Iterator<Item = &'a String> {
    let paths: BTreeSet<&String> = then.keys().chain(now.keys()).collect();
    paths
        .into_iter()
        .filter(move |path| then.get(*path) != now.get(*path))
}

/// Whether `pass` has the contract `digests[index]` has now.
fn same_contract(digests: &[Option<CriterionDigest>], index: usize, pass: &KeptPass) -> bool {
    digests
        .get(index)
        .and_then(Option::as_ref)
        .is_some_and(|digest| digest.contract == pass.digest.contract)
}

/// A change set's id: the SHA-256 of its merge `base` and its `files` in key
/// order, each field length-prefixed. Never `ChangeFingerprint::value`, which
/// hashes content alone: two trees that differ only in a mode differ here.
pub fn tree_id(base: &str, files: &TreeFiles) -> String {
    let mut hasher = Sha256::new();
    let mut field = |value: &str| {
        hasher.update(u64::try_from(value.len()).unwrap_or(u64::MAX).to_le_bytes());
        hasher.update(value.as_bytes());
    };
    field("kept-tree-v1");
    field(base);
    for (path, value) in files {
        field(path);
        field(value);
    }
    hex::encode(hasher.finalize())
}

/// The change set of `git`'s checkout against the stage's target branch,
/// which must be measured from the stage base `base`.
pub(super) fn change_set(git: &WorktreeGit, work_dir: &Path, base: &str) -> Result<ChangeSet> {
    let workspace = crate::fs::work_dir::WorkDir::new(work_dir)?;
    let project = workspace
        .repo_root()
        .context("cannot resolve the repository root of the state directory")?;
    let target = crate::fs::resolve_target_branch_from_config(work_dir, project)?;
    let fingerprint = compute_local(git, &target)?;
    ensure!(
        fingerprint.base == base,
        "the change set is measured from {}, the stage base is {base}",
        fingerprint.base
    );
    let files = change_set_files(git.work_tree(), &fingerprint.files)?;
    Ok(ChangeSet {
        id: tree_id(base, &files),
        files,
    })
}

/// The ledger's value of every changed path: `"<mode>:<hash>"` for a present
/// file, mode `100755` with an executable bit and `100644` otherwise, or
/// `"deleted"`. A changed path that is not a regular file fails it: the pass
/// cache records a mode the content hash does not.
pub fn change_set_files(worktree: &Path, files: &TreeFiles) -> Result<TreeFiles> {
    files
        .iter()
        .map(|(path, hash)| {
            if hash == DELETED {
                return Ok((path.clone(), hash.clone()));
            }
            let metadata = std::fs::symlink_metadata(worktree.join(path))
                .with_context(|| format!("reading the mode of changed file {path}"))?;
            ensure!(
                metadata.file_type().is_file(),
                "changed path {path} is not a regular file"
            );
            Ok((path.clone(), format!("{}:{hash}", file_mode(&metadata))))
        })
        .collect()
}

#[cfg(unix)]
fn file_mode(metadata: &std::fs::Metadata) -> &'static str {
    use std::os::unix::fs::PermissionsExt;
    if metadata.permissions().mode() & 0o111 != 0 {
        "100755"
    } else {
        "100644"
    }
}

#[cfg(not(unix))]
fn file_mode(_metadata: &std::fs::Metadata) -> &'static str {
    "100644"
}

/// Remove the passes of `selected` (every pass for `None`) and prune.
pub(super) fn forget_selected(record: &mut KeptPasses, selected: Option<&[usize]>) {
    match selected {
        Some(selected) => selected.iter().for_each(|index| {
            record.passes.remove(index);
        }),
        None => record.passes.clear(),
    }
    prune(record);
}

/// Whether the kept criteria must run now: every `acceptance-<n>` outcome in
/// `outcomes` passed, or there is none. Other labels are ignored.
pub fn confirm_kept(outcomes: &[CriterionOutcome]) -> bool {
    outcomes
        .iter()
        .filter(|outcome| acceptance_index(&outcome.label).is_some())
        .all(|outcome| outcome.passed)
}

/// The inverse of `child_progress::acceptance_label`.
fn acceptance_index(label: &str) -> Option<usize> {
    label.strip_prefix("acceptance-")?.parse().ok()
}

#[cfg(test)]
mod tests;
