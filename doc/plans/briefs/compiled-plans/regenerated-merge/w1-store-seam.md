Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief. Also read `doc/plans/briefs/compiled-plans/regenerated-merge/foundation.md` (the main agent's declarations, final).

Stage `regenerated-merge`, worker `w1-store-seam`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you. Builds D1, D2, D3, D15.

## Files you own

- `loom/src/git/merge/regenerated_store.rs` (exists from the foundation with `unimplemented!` bodies; fill it)
- `loom/src/git/merge/regenerated_store/tests.rs` (new; add `#[cfg(test)] mod tests;` at the end of `regenerated_store.rs`)
- `loom/src/git/merge/resolve.rs` (exists from the foundation; replace the delegate body)
- `loom/src/git/merge/resolve/tests.rs` (new, when the tests of `resolve.rs` go into a file of their own; declare it at the end of `resolve.rs`)
- `loom/src/git/merge/mod.rs` (the foundation wrote the module lines; you edit only the call in `merge_and_advance`)

Read only: `loom/src/git/merge/index_conflict.rs`, `tree.rs`, `test_support.rs`, `loom/src/orchestrator/core/merge_handler/resolver_spawn.rs` (owned by w3).

## Code map (read at 3d7d3271f)

| file | symbol | today |
|---|---|---|
| `git/merge/tree.rs` | `enum TreeMerge { Clean { tree }, Conflict { tree, paths } }` | result of `git merge-tree --write-tree`; `Conflict.tree` is the tree git wrote with conflicted paths as left |
| `git/merge/tree.rs` | `pub(crate) fn rev_parse(repo, rev) -> Result<String>` | resolves a revision to its object id |
| `git/merge/index_conflict.rs` | `pub fn merge_tree_resolving_index(repo, target, branch) -> Result<TreeMerge>` | merge-tree, plus the INDEX.md-only conflict resolved; every other outcome as `merge_tree` returns it |
| `git/merge/mod.rs` | `fn merge_and_advance((repo_root, work_dir), stage_id, target_branch, (old, branch_tip), gate)` | first statement: `let merged_tree = match merge_tree_resolving_index(repo_root, old, branch_tip)? { Clean { tree } => tree, Conflict { paths, .. } => return Ok(MergeResult::Conflict { conflicting_files: paths }) }`. `old` and `branch_tip` are commit ids here |
| `git/merge/test_support.rs` | `init_repo()`, `stage_branch`, `rev`, `commit_file`, `git_ok`, `git_out`, `lock_dir()` | test fixtures (`pub(super)`, visible from `git::merge::*` child modules) |
| `orchestrator/core/merge_handler/resolver_spawn.rs` | `fn clean_merge_settled(&mut self, stage_id, branch, target) -> bool` | calls `merge_tree_resolving_index(&self.config.repo_root, "refs/heads/<target>", "refs/heads/<branch>")`; w3 owns this file |

Read this map again at the stage base before the first edit, anchor by symbol or sentinel phrase and never by line number, and report any name that moved.

## Pinned signatures

Copied from foundation.md sections 3 and 4; do not change them.

```rust
pub(super) struct StoreKey<'a> { pub(super) target: &'a str, pub(super) branch: &'a str, pub(super) conflict: &'a str }
pub(super) enum StoredOutcome { Resolved { tree: String }, Failed }
pub(super) fn lookup(work_dir: &Path, key: StoreKey<'_>) -> Option<StoredOutcome>;
pub(super) fn record(work_dir: &Path, key: StoreKey<'_>, outcome: &StoredOutcome) -> Result<()>;
pub fn resolve_conflicts(repo: &Path, work_dir: &Path, target: &str, branch: &str) -> Result<TreeMerge>;
```

`StoreKey` holds full object ids (40 or 64 hex digits). `record` and `lookup` never receive a ref name.

## Steps

1. `regenerated_store.rs`, `lookup` and `record`.
   - Directory: `work_dir.join("regenerated-merges")`; file: `<target>-<branch>-<conflict>` (the three ids joined by `-`). One file per key.
   - Refuse a key part that is empty or holds a character outside `[0-9a-f]`: `lookup` returns `None`, `record` returns `Err` (the parts name a path; no path separator may reach it).
   - Format: one line, `resolved <tree id>\n` or `failed\n`. `lookup` reads the file and returns `Some` only for exactly that shape (the tree id must be hex, 40 or 64 digits); any other content, a missing file or a read error is `None`.
   - `record`: create the directory (`create_dir_all`), write `<name>.tmp`, then `std::fs::rename` onto `<name>`. Replace any earlier outcome.
   - Sweep (D3): at the end of `record`, before returning `Ok`, remove every regular file in the directory whose modified time is older than 7 days (`const SWEEP_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60)`). Ignore every error; never remove the file just written. A `.tmp` file counts as an entry for the sweep.
   - Split into functions under 50 lines: `entry_path`, `parse`, `render`, `sweep`.
2. `resolve.rs`, `resolve_conflicts` (D15). First resolve both revisions: `target_id = rev_parse(repo, target)`, `branch_id = rev_parse(repo, branch)`; on an `Err` of either return `merge_tree_resolving_index(repo, target, branch)`. Then call `merge_tree_resolving_index(repo, &target_id, &branch_id)?`: git writes the names it is given into the conflict markers, so the conflict tree id of `refs/heads/main` differs from the one of its commit id, and only ids may reach merge-tree here. Return the result unchanged unless it is `Conflict { tree, .. }`. For a conflict build the `StoreKey` from the two ids and that tree, and `lookup`. On `Some(Resolved { tree: r })` and `git cat-file -e <r>^{tree}` succeeding in `repo` (use `crate::git::runner::run_git_bool`), return `Ok(TreeMerge::Clean { tree: r })`. Everything else (miss, `Failed`, missing tree object): the index result unchanged. Add one `tracing::debug!` line when a stored tree is used.
3. `mod.rs`, `merge_and_advance`: replace `merge_tree_resolving_index(repo_root, old, branch_tip)?` with `resolve::resolve_conflicts(repo_root, work_dir, old, branch_tip)?`. Leave the `use` of `merge_tree_resolving_index` if another symbol in the file still needs it; remove it only when it becomes unused.
4. Do not edit `resolver_spawn.rs`. Hand w3 this change in your report: in `clean_merge_settled`, call `crate::git::merge::resolve_conflicts(&self.config.repo_root, &self.config.work_dir, &format!("refs/heads/{target}"), &format!("refs/heads/{branch}"))` in place of `merge_tree_resolving_index(...)` (confirm the work-directory field name at the stage base).

## Tests

`loom/src/git/merge/regenerated_store/tests.rs`; use a `TempDir` for `work_dir`; keys are fixed 40-digit hex strings.

- `a_recorded_tree_is_found_for_its_exact_key`: record `Resolved`, `lookup` returns it. Rejects a store that returns nothing.
- `another_target_tip_misses`: record for target `aaa…`, look up with another target id, same branch and conflict: `None`. Same for another branch id and another conflict id. Rejects a key made from the branch alone.
- `a_failed_outcome_round_trips`: record `Failed`, lookup gives `Failed`; recording `Resolved` for the same key then replaces it.
- `garbage_in_an_entry_reads_as_a_miss`: write the entry file by hand with `"resolved not-hex\n"`, with `"banana\n"`, empty, and with two lines: each `None`.
- `a_key_part_that_is_not_hex_is_refused`: key with `../x` in a part: `record` is `Err`, `lookup` is `None`, nothing is created outside the directory.
- `record_sweeps_entries_older_than_seven_days`: write two files in the directory, set one's mtime eight days back (`File::set_modified`), `record` another key: the old one is gone, the fresh one stays, the new entry exists.

`loom/src/git/merge/resolve.rs`, `#[cfg(test)] mod tests` inside the file or `resolve/tests.rs` (new; then you own it), over a repo built with `init_repo` and `stage_branch`. Fixtures: a text conflict in `a.txt` (main and stage edit it differently), plus a JSON conflict in `api/spec.json` (the same shape; the code never reads the content).

Compute every stored conflict with `merge_tree` over the two commit ids (`rev(root, "main")`, `rev(root, "loom/<id>")`), and call `resolve_conflicts` with those ids except where a test says otherwise.

- `a_stored_tree_resolves_the_exact_conflict`: compute the conflict, store `Resolved` with the conflict tree id itself as the tree (a tree that exists), `resolve_conflicts` returns `Clean { tree }` with that id. Rejects ignoring the store.
- `a_ref_name_finds_the_entry_stored_for_its_commit_id`: the same store entry, `resolve_conflicts` called with `refs/heads/main` and `refs/heads/loom/<id>` as the daemon calls it: `Clean` with that id. Rejects a key whose conflict tree was computed from ref names.
- `a_stored_failure_leaves_the_conflict`: store `Failed`: `Conflict` as `merge_tree` gives it.
- `a_stored_tree_missing_from_the_repository_is_ignored`: store `Resolved` with 40 digits that name no object: `Conflict`.
- `a_moved_target_misses`: store for the current tips, commit on `main`, `resolve_conflicts` on the new tip gives `Conflict`. Rejects a key without the target tip.
- `a_clean_merge_is_returned_without_a_lookup`: a merge without conflict gives `Clean` whatever the store holds.

## Checks to run

```bash
rustfmt --edition 2021 loom/src/git/merge/regenerated_store.rs loom/src/git/merge/resolve.rs loom/src/git/merge/mod.rs
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo test --manifest-path loom/Cargo.toml --lib git::merge::regenerated_store
cargo test --manifest-path loom/Cargo.toml --lib git::merge::resolve
cargo test --manifest-path loom/Cargo.toml --lib git::merge::index_conflict
```

Other workers' `unimplemented!` bodies stay until they return; the checks above call none of them.

## Traps

- A conflict's `tree` is a function of the two commits and of the revision strings given to merge-tree (they stand in the conflict markers). `resolve_conflicts` and w2's `regenerate_conflict` both pass full commit ids. The key is exact on purpose: do not widen it to the branch name (design D1; a moved target must miss).
- `merge_and_advance` passes commit ids and `clean_merge_settled` passes ref names; both reach the same key only because `resolve_conflicts` resolves both to ids before it calls merge-tree.
- `rg -F 'replaced by w1' loom/src` must find nothing when you return.
- Files under 400 lines, functions under 50. The merge directory's other tests (`landing_contract_tests`, `stage_tests`) must pass unchanged.

## Report back

Files changed; the one-line change for w3; any name that moved from the code map; anything unresolved.
