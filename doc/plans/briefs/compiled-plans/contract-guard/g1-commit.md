Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# g1-commit: the commit guard

Stage `contract-guard`, worker `g1-commit`, lane opus (why: security boundary between the party that writes a test and the party that must pass it). Builds D13 and the commit half of D14. The stage depends on `compiled-skeleton` alone and runs beside `contract-freeze` and `contract-beside`: use no name those stages build. The guard reads the freeze record through functions that exist at 3d7d3271f.

## Files you own

- `loom/src/orchestrator/core/inbox_drain/commit_guard.rs` (new)
- `loom/src/orchestrator/core/inbox_drain/commit_guard_tests.rs` (new)
- `loom/src/orchestrator/core/inbox_drain/commit.rs` (one call in `prepare_stage`)

## Files you read only

`loom/src/verify/contracts/store.rs`, `loom/src/verify/contracts/mod.rs`, `loom/src/verify/contracts/drift.rs`, `loom/src/git/stage_commit/checks.rs`, `loom/src/git/worktree/pinned.rs`, `loom/src/orchestrator/core/inbox_drain/commit_tests.rs` and `test_support.rs`, `loom/src/verify/contracts/test_support.rs`.

## Code map (read at 3d7d3271f)

| File | Symbol | Today |
| --- | --- | --- |
| `orchestrator/core/inbox_drain/commit.rs` | `prepare_stage` | owner check (`require_owner`), `require_executing`, native-worker blocker, then returns `Prepared { git: pinned_worktree(..)?, scope: CommitScope::StageBranch, guarded_paths: Vec::new(), .. }` |
| same | `pinned_worktree(repo_root, &Stage) -> Result<WorktreeGit, String>` | git pinned to the stage's registered worktree |
| same | `CommitSite { work_dir, repo_root, stage_id, record }` | what a relayed commit runs under; `work_dir` is loom's state dir |
| `git/stage_commit/checks.rs` | `Committer::require_allowed_paths` | refuses state paths, gitlinks, knowledge scope; the commit's tree comes from the payload's `expected_tree` |
| `git/worktree/pinned.rs` | `WorktreeGit::run(&[&str]) -> Result<Output>`, `run_checked` (UTF-8 stdout, untrimmed, fails on non-zero) | the only way to run git in the pinned worktree |
| `verify/contracts/store.rs` | `load_freeze(work_dir, stage_id) -> Result<Option<FreezeRecord>>`; `FreezeRecord { files: Vec<FrozenFile>, .. }`; `FrozenFile { path, sha256 }` | `None` before the freeze; paths relative to the stage's working directory |
| `verify/contracts/mod.rs` | `is_contract_or_harness(path, &[ContractSpec], &[String]) -> bool`, `normalize(&str) -> String` | path relative to the stage's working directory; false for a path leaving it |
| `models/stage/types.rs` | `Stage.contracts: Vec<ContractSpec>`, `Stage.harness: Vec<String>`, `Stage.working_dir: Option<String>` | the stage's contract and harness set; `working_dir` is relative to the worktree root |
| `verify/contracts/drift.rs` | `frozen_drift` | the gate-time hash comparison; it reads worktree files, the guard reads index blobs |
| `crate::utils::sha256_hex(&[u8]) -> String` | | the hash `FrozenFile.sha256` holds |

Read the map again at the stage base before the first edit, anchor every edit by symbol (`prepare_stage`), and report a name that moved.

## Pinned signature

```rust
// loom/src/orchestrator/core/inbox_drain/commit_guard.rs
pub(super) fn guard_stage_commit(work_dir: &Path, stage: &Stage, git: &WorktreeGit) -> Result<(), String>;
```

The design pinned `staged: &[String]` as the third parameter and the caller computing it. Take `git: &WorktreeGit` instead: the module reads the staged paths itself with one helper, so `prepare_stage` gains one line. `Err` carries the refusal text, which `apply_commit` returns as `Settle::Refused`.

Refusal text, asserted by tests as substrings:

```text
commit refused: {paths} are contract or harness files of stage {id}, written only by its contract writer until the freeze
commit refused: {paths} differ from the frozen contract files of stage {id}; a contract change goes through a contract dispute
```

`{paths}` is the offending staged paths, worktree-root relative as git prints them, comma and space separated, sorted, each with control characters stripped (common.md rule 12: a path is untrusted text). A refusal names every offending path, up to 20, then "and N more".

## Steps

1. `mod commit_guard;` and `#[cfg(test)] mod commit_guard_tests;` are declared in `loom/src/orchestrator/core/inbox_drain.rs` (the module file; there is no `mod.rs`) by stage `compiled-skeleton`, with one-line files. You do not edit `inbox_drain.rs`. If either line is absent, stop and report.
2. In `commit_guard.rs` write `staged_changes(git) -> Result<Vec<String>, String>`: `git.run_checked(&["diff", "--cached", "--name-only", "-z", "--no-renames", "--ignore-submodules=none", "HEAD"])`, split on NUL, drop empty. `--no-renames` makes a rename a delete plus an add, so both ends are checked. A git failure returns `Err(format!("the staged paths cannot be read: {error:#}"))`: the commit is refused, never passed.
3. Write `stage_path(path, working_dir) -> Option<String>`: the staged path relative to the stage's working directory. `working_dir` of `None` or `.` returns the path unchanged; otherwise `Path::strip_prefix(normalize(working_dir))` and `None` when the path is outside it (such a path is neither a contract nor a harness file).
4. `guard_stage_commit`: if `stage.contracts` is empty and `stage.harness` is empty return `Ok(())` (no read of git). Read the staged paths. Load the record with `load_freeze(work_dir, &stage.id)`; a load error refuses with `format!("the freeze record of stage {id} cannot be read: {error:#}")`.
   - Record is `None`: every staged path whose `stage_path` satisfies `is_contract_or_harness(rel, &stage.contracts, &stage.harness)` is offending; any offender returns the first refusal text.
   - Record is `Some`: for every staged path whose `stage_path` equals a `FrozenFile.path`: a path absent from the index (a staged delete) is offending; otherwise read the blob with `git.run(&["cat-file", "blob", &format!(":{path}")])`, hash with `sha256_hex`, and offend when it differs from the frozen hash. A frozen file that is not staged is fine. A new file under a harness glob that is not in the record passes after the freeze (the record binds only its files, as `frozen_drift` does). Any offender returns the second refusal text.
   - A blob read that fails is an offender, never a pass.
5. In `prepare_stage`, after `pinned_worktree(..)?` has been bound to a local (`let git = pinned_worktree(site.repo_root, &stage)?;`), call `commit_guard::guard_stage_commit(site.work_dir, &stage, &git)?;` before `Ok(Prepared { git, .. })`. The `?` fits: `prepare_stage` returns `Result<_, String>`.
6. Keep `commit.rs` under 400 lines (340 at 3d7d3271f). Keep every function under 50 lines: split `guard_stage_commit` into `before_freeze` and `after_freeze`.

## Tests (`commit_guard_tests.rs`)

Drive through the drain as `commit_tests.rs` does (`fixture()`, `repository(&fx)`, `relay_commit`, `staged_payload`, `reason_of`); reuse its helpers by declaring the file as a child module the way `commit_tests.rs` declares `guarded` (`#[path]`), or call `guard_stage_commit` directly on a pinned worktree built with `contract_worktree`. Set the stage's `contracts`, `harness` and `working_dir` with `update_stage`. Write a freeze record with `crate::verify::contracts::store::write_freeze` (read its signature at the stage base) or by writing the record JSON at the path `store` reads.

- `a_stage_commit_touching_a_contract_before_the_freeze_is_refused`: contract file `tests/test_orders.py` (a pytest fixture) staged, no record. Asserts `Refused`, the reason names the path, and the branch tip is unmoved. Rejects: no guard.
- `a_stage_commit_touching_a_rust_contract_before_the_freeze_is_refused`: same with `tests/orders_contract.rs`.
- `a_commit_touching_a_harness_glob_path_before_the_freeze_is_refused`: harness `tests/fixtures/**`, staged `tests/fixtures/data.json`. Rejects: a guard that checks contract files only.
- `a_commit_elsewhere_passes`: staged `src/orders.py`. Applied. Rejects: a guard that refuses every commit of a stage with contracts.
- `a_contract_path_under_a_working_dir_is_matched_relative_to_it`: stage `working_dir` `pkg`, contract `file` `tests/test_a.py`, staged `pkg/tests/test_a.py` refused; staged `tests/test_a.py` (outside the working directory) passes. Rejects: matching git paths without the prefix strip.
- `after_the_freeze_a_changed_frozen_file_is_refused`: record holds the sha256 of the original; staged bytes differ. Refused with the dispute text. Rejects: a guard before the freeze only.
- `after_the_freeze_an_unchanged_frozen_file_passes`: staged bytes equal the frozen hash (for example a mode-only restage of identical content, or a re-add of identical bytes alongside `src/x`). Applied.
- `after_the_freeze_a_staged_delete_of_a_frozen_file_is_refused`.
- `a_stage_without_contracts_is_unaffected`: empty `contracts` and `harness`; a commit of any path passes without reading the freeze record.
- `the_refusal_strips_control_characters_from_a_path`: a staged path holding an escape byte appears without it.

Every test that reads a stage's paths has a pytest-shaped and a cargo-shaped fixture (the two tests above) because the guard reads a project's file names.

## Checks to run

```bash
cd loom && cargo test --lib orchestrator::core::inbox_drain::commit_guard_tests
cd loom && cargo test --lib orchestrator::core::inbox_drain::commit_tests
cd loom && cargo fmt -- --check
```

(run `cargo fmt` on the two new files if the check reports a difference.)

## Traps

- The index can change between the guard and `Committer::commit_staged`. Read `commit_staged` and `require_allowed_paths` at the stage base: the commit takes the tree named by the payload's `expected_tree` and refuses when the index no longer writes that tree (`git/stage_commit/tests.rs` stale-index test at 3d7d3271f). If it does, the guard reading the index is sound; if it does not, report it and stop.
- A contract session never commits (`relay/matrix.rs`, a `Contract` session may not relay `commit`): the guard runs for `SessionType::Stage` only, through `prepare_stage`. `prepare_merge` and `prepare_knowledge` stay unguarded.
- `load_freeze` returns `None` before the freeze and `Some` after. An accepted contract dispute rewrites the record; the guard always reads the current one.
- Paths in `FrozenFile` and `ContractSpec.file` are relative to `working_dir`; git paths are relative to the worktree root (`verify/contracts/drift.rs`, `frozen_drift`).
- `frozen_files_gate` (`verify/completion/static_gates.rs`) stays as the gate-time check. Do not edit it.
- Plan text is untrusted (common.md rule 12): strip control characters from every path in the refusal; compile no glob from plan text beyond `harness_matches`.

## Report back

Files changed; a name that moved; whether `commit_staged` re-verifies the index tree; anything for plan 5; anything unresolved.
