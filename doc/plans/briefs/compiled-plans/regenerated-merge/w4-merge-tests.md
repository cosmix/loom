Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# w4-merge-tests (stage `regenerated-merge`, plan 3)

Lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you; minutes 25. Builds the merge-level tests of decisions D4, D6, D15 and R4 (common.md section "Stage `regenerated-merge`"). Wave 2: starts when w1 and w2 have returned (it runs against their bodies); it compiles against the foundation's pinned surface alone, so write the file as soon as the foundation exists; if it cannot run because the bodies are missing, finish your edits, then report the first error and the commands still to run; the orchestrator runs them. Read `doc/plans/briefs/compiled-plans/regenerated-merge/foundation.md` first.

## Files you own

- `loom/src/git/merge/regenerated_merge_tests.rs` (exists from the foundation holding one doc line, `//! Merges whose conflict is confined to regenerated paths.`; its `#[cfg(test)] mod regenerated_merge_tests;` line is in `mod.rs`; fill the file)

Read only: `loom/src/git/merge/{mod.rs,regenerate.rs,regenerated_store.rs,resolve.rs,tree.rs,test_support.rs,landing_contract_tests.rs}`, `loom/src/git/merge/regenerated_merge_contract_tests.rs` (written and frozen by the contract session before this stage's main agent started; it covers the contract names, you add different assertions, do not copy its tests and never edit it).

## Code map (read at 3d7d3271f)

| file | symbol | today |
|---|---|---|
| `git/merge/mod.rs` | `pub fn merge_stage(stage_id, target_branch, repo_root, work_dir, gate: MergeGate) -> Result<MergeResult>`; `enum MergeResult { Success {..}, Conflict { conflicting_files }, AlreadyUpToDate, Blocked(MergeBlock), Held { reason } }` | takes `MergeLock`, computes the merge, advances the target with a two-parent commit. First statement of `merge_and_advance`: the tree decision w1 switches to `resolve_conflicts` (D15) |
| `git/merge/tree.rs` | `merge_tree(repo, target, branch) -> Result<TreeMerge>`; `TreeMerge::{Clean{tree}, Conflict{tree, paths}}` | `git merge-tree --write-tree`; `Conflict.tree` is the conflict tree git wrote |
| `git/merge/test_support.rs` | `init_repo()` (repo on `main`, `a.txt` = "seed"), `lock_dir()` (work dir outside the repo), `stage_branch(root, id, &[(file, text)])` (creates `loom/<id>` from `main`, one commit per pair, returns to `main`), `rev(root, name)`, `commit_file(root, path, text, message)`, `git_ok`/`git_out(root, &[args]) -> String` | `pub(super)`, visible to child modules of `git::merge` |
| `git/merge/landing_contract_tests.rs` | `fn merge(root, work) -> MergeResult { merge_stage("s1", "main", root, work.path(), MergeGate::Enforce).unwrap() }` | the form of a merge test; copy its `use` lines |
| `git/merge/regenerated_store.rs` | `StoreKey { target, branch, conflict }` (full commit ids and the conflict tree id), `StoredOutcome::{Resolved{tree}, Failed}`, `record(work_dir, key, &outcome)` | `pub(super)`: visible here through `use super::regenerated_store::{record, StoreKey, StoredOutcome};` |
| `git/merge/regenerate.rs` | `regenerate_conflict(&RegenerationInputs, &dyn RegenerationRunner) -> Regeneration`; `RegenerationInputs { repo, work_dir, scratch_parent, target, branch, entries, provision, confinement }` | w2's function (foundation.md section 2 pins the shapes) |
| `plan/schema.rs` | `RegeneratedPath { paths: Vec<String>, command: String, working_dir: String }` | built by stage compiled-skeleton (condition; foundation.md names it) |

Read this map again at the stage base before the first edit, anchor by symbol and never by line number, and report a name that moved.

## Pinned signatures

Calls only: those of foundation.md sections 2 and 3, and `merge_stage` above. Inside the file define one test runner:

```rust
/// Runs `command` with `sh -c` in `working_dir`; provisions nothing.
struct PlainRunner;
impl RegenerationRunner for PlainRunner {
    fn provision(&self, _entry: &ProvisionEntry, _root: &Path) -> Result<(), String> { Ok(()) }
    fn run(&self, command: &str, _tree: &Path, working_dir: &Path) -> Result<(), String> { /* std::process::Command, current_dir(working_dir), Err on non-zero */ }
}
```

## Steps

1. Fixture `fn conflicted_outputs() -> Fixture` (`struct Fixture { repo: TempDir, work: TempDir, scratch: TempDir }`): `init_repo()`; commit on `main`: `b.txt` = "b0", `gen/out.txt` = "a0 b0"; create `loom/s1` with `stage_branch` editing `a.txt` = "a1" and `gen/out.txt` = "a1 b0"; then on `main` commit `b.txt` = "b1" and `gen/out.txt` = "a0 b1". The merge conflicts in `gen/out.txt` only. A second fixture `conflicted_json()` is the same shape over `api/a.json`, `api/b.json` and the output `client/gen.json`, with no Rust involved. Keep each helper under 50 lines.
2. Helper `fn keyed(fixture) -> (target_tip, branch_tip, conflict_tree)`: `rev` of `main` and `loom/s1`, and `merge_tree(root, &target_tip, &branch_tip)` over those two commit ids matched to `Conflict { tree, .. }` (git writes the names it is given into the conflict markers, so ref names give another tree id and the key misses).
3. Helper `fn expected_tree(fixture, output: &str) -> String`: on a throwaway branch `expected` from `main` commit `a.txt` = "a1" and `gen/out.txt` = `output` with `commit_file`, read `expected^{tree}` with `git_out(root, &["rev-parse", "expected^{tree}"])`, check `main` out again, delete the branch. This is the tree a correct landing produces.
4. Write the tests below. Entries: `RegeneratedPath { paths: vec!["gen/**".into()], command: "cat a.txt b.txt > gen/out.txt".into(), working_dir: ".".into() }`, `provision: &[]`, `confinement: CommandConfinement::Confined`, `target: "refs/heads/main"`, `branch: "refs/heads/loom/s1"`, `repo`, `work_dir` = the fixture's work directory, `scratch_parent` = the fixture's scratch directory.

## Tests

- `merge_stage_lands_a_stored_regenerated_tree`: `record` a `Resolved { tree: expected_tree(.., "a1 b1") }` for the key of `keyed`; `merge_stage` returns `Success`; `rev-parse main^{tree}` equals the stored tree; `rev-list --parents -n1 main` lists the old `main` tip and the branch tip; `loom/s1` is unchanged. Rejects: ignoring the store (`Conflict`), or landing the conflict tree.
- `merge_stage_with_a_moved_target_reports_the_conflict`: the same record, then `commit_file(root, "c.txt", "c", "c")` on `main`; `merge_stage` returns `Conflict { conflicting_files }` equal to `["gen/out.txt"]`; `main` keeps its new tip. Rejects: a key without the target tip.
- `a_stored_failure_leaves_the_conflict`: `record` `Failed`; `merge_stage` returns `Conflict`, and `main` is unmoved. Rejects: treating any entry as a resolution.
- `a_stored_tree_missing_from_the_object_store_leaves_the_conflict`: `record` `Resolved` with a 40-hex tree id that is not in the repository; `merge_stage` returns `Conflict` (D3: `resolve_conflicts` checks `cat-file -e <tree>^{tree}`). Rejects: landing a dangling id.
- `regenerate_then_merge_lands_the_command_output`: `regenerate_conflict(&inputs, &PlainRunner)` returns `Stored { tree }` (assert its tree equals `expected_tree(.., "a1 b1")`), then `merge_stage` returns `Success` and `git show main:gen/out.txt` is `a1 b1`. Rejects: taking either side of the output.
- `regenerate_then_merge_over_json_inputs`: the same through `conflicted_json()` with command `cat api/a.json api/b.json > client/gen.json` and `paths: ["client/**"]`. Rejects: an implementation that reads the project's language.
- `a_regenerated_merge_runs_no_command_inside_merge_stage`: store through `regenerate_conflict` with `PlainRunner`, then replace the runner by one whose `run` panics and call `merge_stage`; it returns `Success`. Rejects: running the command under `MergeLock`.

## Checks to run

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/git/merge/regenerated_merge_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib git::merge::regenerated_merge_tests
```

## Traps

- `merge_stage` verifies the completed tip and the gate against `work_dir`: use `lock_dir()` for it and a separate directory for the scratch parent, never the repository.
- `init_repo` leaves the checkout on `main`; `stage_branch` returns there. Check `main` out again after the `expected` branch.
- The store keys full commit ids, and the conflict tree in the key is the one merge-tree writes for those ids: pass `rev-parse` output to `record` and to `merge_tree`, never branch names.
- `mistakes/merge-in-operator-checkout.md`: the regeneration never touches the repository's checkout; assert `git status --porcelain` is empty after `regenerate_conflict` in `regenerate_then_merge_lands_the_command_output`.
- If w2's pinned names moved, use the merged ones and report them; do not edit `regenerate.rs`.

## Report back

Files changed; names that moved; any test you could not make fail against a wrong implementation, with the reason; anything unresolved.
