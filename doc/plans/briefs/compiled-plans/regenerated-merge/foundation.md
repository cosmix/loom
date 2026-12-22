Read doc/plans/briefs/compiled-plans/common.md in full first, then this file.

# Foundation of stage regenerated-merge (the main agent, before any spawn)

These declarations let the four workers compile beside each other. Copy them as written; every body that says `replaced by w...` is filled by the worker named in it before the stage commits (an after_stage check of the stage fails while the text `replaced by w` remains). Read `loom/src/git/merge/mod.rs` again at the stage base and anchor by the sentinel phrases below, never by line number.

Conditions on stage `compiled-skeleton` (read its merged code first; report a name that differs and use the merged name):

- `crate::plan::schema::RegeneratedPath { paths: Vec<String>, command: String, working_dir: String }` (common.md, "The unit schema").
- `crate::plan::regenerated::{is_regenerated, matching, read_snapshot, write_snapshot}` (common.md U3). This brief assumes `read_snapshot(work_dir: &Path) -> anyhow::Result<Vec<RegeneratedPath>>` and `write_snapshot(work_dir: &Path, entries: &[RegeneratedPath]) -> anyhow::Result<()>`, the shapes of `read_provision_snapshot` and `write_provision_snapshot` in `loom/src/orchestrator/provision.rs`.
- `crate::orchestrator::busy::BusyOp::Regeneration` (common.md U5) with a ceiling of at least 300 s. If the skeleton named it otherwise, tell w3 the merged name.

## 1. `loom/src/git/merge/mod.rs`

In the module list, between `mod operation;` and `mod resolved;`, add:

```rust
mod regenerate;
mod regenerated_store;
mod resolve;
```

Below the line `pub use index_conflict::merge_tree_resolving_index;` add:

```rust
pub use regenerate::{
    regenerate_conflict, Regeneration, RegenerationInputs, RegenerationRunner,
    EARLIER_ATTEMPT_FAILED, REFUSED_UNCONFINED,
};
pub use resolve::resolve_conflicts;
```

Below `#[cfg(test)]\nmod landing_contract_tests;` add:

```rust
#[cfg(test)]
mod regenerated_merge_tests;
```

The line `mod regenerated_merge_contract_tests;` with its `#[cfg(test)]` is already in the file: the contract session wrote it, with `regenerated_merge_contract_tests.rs`, before you started (common.md rule 14). Leave both as they are; the contracts compile once sections 1 to 4 stand.

## 2. `loom/src/git/merge/regenerate.rs` (new; owned by w2 afterwards)

```rust
//! A merge whose every conflicted path is a regenerated output of the plan
//! (`loom.regenerated`) is resolved by running the declared commands over the
//! merged inputs in a temporary checkout, outside the merge lock. The result
//! is stored by [`super::regenerated_store`] and merged by `merge_stage`,
//! which runs no command.

use std::path::Path;

use crate::models::stage::CommandConfinement;
use crate::plan::schema::{ProvisionEntry, RegeneratedPath};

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
    /// No entries, a clean merge, or a conflicted path outside every glob:
    /// nothing ran and nothing was stored.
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
    /// Run one provision entry in the checkout at `root`; `Err` is the reason.
    fn provision(&self, entry: &ProvisionEntry, root: &Path) -> Result<(), String>;
    /// Run `command` (`sh -c`) in `working_dir` with `tree`, the checkout
    /// root, as the only writable tree. `Ok` on exit 0; `Err` is the reason
    /// (a non-zero exit, a timeout, a launch failure).
    fn run(&self, command: &str, tree: &Path, working_dir: &Path) -> Result<(), String>;
}

/// Regenerate the conflicted outputs of the merge of `inputs.branch` into
/// `inputs.target` and store the result.
pub fn regenerate_conflict(
    inputs: &RegenerationInputs<'_>,
    runner: &dyn RegenerationRunner,
) -> Regeneration {
    let _ = (inputs, runner);
    unimplemented!("replaced by w2-regenerate")
}
```

## 3. `loom/src/git/merge/regenerated_store.rs` (new; owned by w1 afterwards)

```rust
//! Regenerated trees, stored under the work directory and keyed by the merge
//! they resolve.

use std::path::Path;

use anyhow::Result;

/// The merge an outcome belongs to: the full commit ids of the target and
/// branch tips, and the conflict tree `git merge-tree` wrote for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct StoreKey<'a> {
    pub(super) target: &'a str,
    pub(super) branch: &'a str,
    pub(super) conflict: &'a str,
}

/// What the store holds for one key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum StoredOutcome {
    /// The regenerated tree id.
    Resolved { tree: String },
    /// The attempt failed; the merge goes to a resolver.
    Failed,
}

/// The outcome stored for exactly `key`; `None` for a miss or any read error.
pub(super) fn lookup(work_dir: &Path, key: StoreKey<'_>) -> Option<StoredOutcome> {
    let _ = (work_dir, key);
    unimplemented!("replaced by w1-store-seam")
}

/// Store `outcome` for `key`, replacing any earlier one.
pub(super) fn record(work_dir: &Path, key: StoreKey<'_>, outcome: &StoredOutcome) -> Result<()> {
    let _ = (work_dir, key, outcome);
    unimplemented!("replaced by w1-store-seam")
}
```

## 4. `loom/src/git/merge/resolve.rs` (new; owned by w1 afterwards)

A working delegate until w1 fills it:

```rust
//! The one function the merge's two deciding callers use to resolve a
//! conflict without a session.

use std::path::Path;

use anyhow::Result;

use super::index_conflict::merge_tree_resolving_index;
use super::tree::TreeMerge;

/// [`merge_tree_resolving_index`], then a stored regenerated tree for the
/// exact merge (w1-store-seam fills this in).
pub fn resolve_conflicts(
    repo: &Path,
    work_dir: &Path,
    target: &str,
    branch: &str,
) -> Result<TreeMerge> {
    let _ = work_dir;
    merge_tree_resolving_index(repo, target, branch)
}
```

## 5. `loom/src/git/merge/regenerated_merge_tests.rs` (new; owned by w4)

One line: `//! Merges whose conflict is confined to regenerated paths.`

## Check

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
```

Unused-item warnings for the new pub items are expected until the workers return. No allow attribute.
