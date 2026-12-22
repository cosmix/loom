Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# g1-commit: the commit guard

Stage `contract-guard`, worker `g1-commit`, lane opus (why: security boundary between the party that writes a test and the party that must pass it). Builds D13 and the commit half of D14. The stage depends on `compiled-skeleton` alone and runs beside `contract-freeze` and `contract-beside`: use no name those stages build. The guard reads the freeze record through functions that exist at 3d7d3271f.

## Files you own

- `loom/src/orchestrator/core/inbox_drain/commit_guard.rs` (new)
- `loom/src/orchestrator/core/inbox_drain/commit_guard_tests.rs` (new)
- `loom/src/orchestrator/core/inbox_drain/commit.rs` (one call in `prepare_stage`, and the head and tree ids handed down to it)
- `loom/src/commands/stage/contracts/restore.rs` (76 lines) and `loom/src/commands/stage/contracts/restore_tests.rs`: step 7

## Files you read only

`loom/src/verify/contracts/store.rs`, `loom/src/verify/contracts/mod.rs`, `loom/src/verify/contracts/drift.rs`, `loom/src/verify/contracts/frozen_restore.rs`, `loom/src/fs/safe_replace.rs`, `loom/src/host_verify/child_contracts.rs` (`stopped_overlay`), `loom/src/git/stage_commit.rs`, `loom/src/git/stage_commit/checks.rs`, `loom/src/git/worktree/pinned.rs`, `loom/src/orchestrator/core/inbox_drain/commit_tests.rs` and `test_support.rs`, `loom/src/verify/contracts/test_support.rs`.

## Code map (read at 3d7d3271f)

| File | Symbol | Today |
| --- | --- | --- |
| `orchestrator/core/inbox_drain/commit.rs` | `prepare_stage` | owner check (`require_owner`), `require_executing`, native-worker blocker, then returns `Prepared { git: pinned_worktree(..)?, scope: CommitScope::StageBranch, guarded_paths: Vec::new(), .. }` |
| same | `pinned_worktree(repo_root, &Stage) -> Result<WorktreeGit, String>` | git pinned to the stage's registered worktree |
| same | `CommitSite { work_dir, repo_root, stage_id, record }` | what a relayed commit runs under; `work_dir` is loom's state dir |
| `git/stage_commit/checks.rs` | `Committer::require_allowed_paths` | refuses state paths, gitlinks, knowledge scope. It reads trees, never the index: a session can change its index at any moment, and the tree id is fixed (module doc) |
| `git/stage_commit.rs` | `Committer::commit_staged` | validates `expected_head` and `expected_tree` as object ids, then commits that tree when `write-tree` still gives it |
| `git/worktree/pinned.rs` | `WorktreeGit::run(&[&str]) -> Result<Output>`, `run_checked` (UTF-8 stdout, untrimmed, fails on non-zero) | the only way to run git in the pinned worktree |
| `verify/contracts/store.rs` | `load_freeze(work_dir, stage_id) -> Result<Option<FreezeRecord>>`; `FreezeRecord { files: Vec<FrozenFile>, .. }`; `FrozenFile { path, sha256 }` | `None` before the freeze; paths relative to the stage's working directory |
| `verify/contracts/mod.rs` | `is_contract_or_harness(path, &[ContractSpec], &[String]) -> bool`, `normalize(&str) -> String` | path relative to the stage's working directory; false for a path leaving it |
| `models/stage/types.rs` | `Stage.contracts: Vec<ContractSpec>`, `Stage.harness: Vec<String>`, `Stage.working_dir: Option<String>` | the stage's contract and harness set; `working_dir` is relative to the worktree root |
| `verify/contracts/drift.rs` | `frozen_drift` | the gate-time hash comparison; it reads worktree files, the guard reads the tree to commit |
| `verify/contracts/frozen_restore.rs` | `read_frozen(work_dir, &record, rel, sha256) -> Result<Vec<u8>>`; `undo_trial_overlay` | reads loom's own copy of a frozen file and checks its hash; the second shows how the daemon writes such a copy into the worktree |
| `verify/contracts/store.rs` | `frozen_file_path_for_record(work_dir, &record, rel) -> PathBuf` | the path of that copy |
| `fs/safe_replace.rs` | `restore_no_follow(root, rel, bytes, mode)` | writes a file by rename, following no link |
| `host_verify/store.rs` | `lock_stage(work_dir, stage_id)` | the stage lock an accepted ruling and a trial's undo write frozen files under |
| `commands/stage/contracts/restore.rs` | `restore_at` | `loom stage contracts restore`, run in the session's own process: it renames over the target |
| `crate::utils::sha256_hex(&[u8]) -> String` | | the hash `FrozenFile.sha256` holds |

Read the map again at the stage base before the first edit, anchor every edit by symbol (`prepare_stage`), and report a name that moved.

## Pinned signature

```rust
// loom/src/orchestrator/core/inbox_drain/commit_guard.rs
/// `head` and `tree` are the payload's `expected_head` and `expected_tree`: the parent and the tree the commit will take.
pub(super) fn guard_stage_commit(work_dir: &Path, stage: &Stage, git: &WorktreeGit, head: &str, tree: &str) -> Result<(), String>;
```
 `Err` carries the refusal text, which `apply_commit` returns as `Settle::Refused`.

Refusal text, asserted by tests as substrings:

```text
commit refused: {paths} are contract or harness files of stage {id}, written only by its contract writer until the freeze
commit refused: {paths} differ from the frozen contract files of stage {id}; a contract change goes through a contract dispute; loom put the frozen copies back in the worktree: stage them again and commit
```

When a copy could not be put back, the last clause is `loom could not put back {paths}: {error}` for those files.

`{paths}` is the offending paths of the commit, worktree-root relative as git prints them, comma and space separated, sorted, each with control characters stripped (common.md rule 12: a path is untrusted text). A refusal names every offending path, up to 20, then "and N more".

## Steps

1. `mod commit_guard;` and `#[cfg(test)] mod commit_guard_tests;` are declared in `loom/src/orchestrator/core/inbox_drain.rs` (the module file; there is no `mod.rs`) by stage `compiled-skeleton`, with one-line files. You do not edit `inbox_drain.rs`. If either line is absent, stop and report.
2. In `commit_guard.rs` write `changed_paths(git, head, tree) -> Result<Vec<String>, String>`: refuse a `head` or `tree` that is not a full lowercase object id (`crate::validation::lower_hex(id, &[40, 64])`: both come from the session and reach git's argv), then `git.run_checked(&["diff-tree", "-r", "--name-only", "-z", "--no-renames", "--ignore-submodules=none", head, tree])`, split on NUL, drop empty. `--no-renames` makes a rename a delete plus an add, so both ends are checked. A git failure returns `Err(format!("the paths of the commit cannot be read: {error:#}"))`: the commit is refused, never passed. The guard never reads the index or HEAD: either could be moved between the guard and the commit. `commit_staged` refuses when HEAD is not `expected_head` or the index does not write `expected_tree`, so the pair judged here is the pair committed.
3. Write `stage_path(path, working_dir) -> Option<String>`: the staged path relative to the stage's working directory. `working_dir` of `None` or `.` returns the path unchanged; otherwise `Path::strip_prefix(normalize(working_dir))` and `None` when the path is outside it (such a path is neither a contract nor a harness file).
4. `guard_stage_commit`: if `stage.contracts` is empty and `stage.harness` is empty return `Ok(())` (no read of git). Read the changed paths. Load the record with `load_freeze(work_dir, &stage.id)`; a load error refuses with `format!("the freeze record of stage {id} cannot be read: {error:#}")`.
   - Record is `None`: every changed path whose `stage_path` satisfies `is_contract_or_harness(rel, &stage.contracts, &stage.harness)` is offending; any offender returns the first refusal text.
   - Record is `Some`: for every changed path whose `stage_path` equals a `FrozenFile.path`: the blob id in the tree (`git rev-parse --verify --quiet <tree>:<path>`) must equal the id git gives the frozen bytes at that path (`git hash-object --path=<path> -- <loom's frozen copy>`, after `read_frozen` has checked the copy's hash). A path absent from the tree (a delete) is an offender. So is a path whose copy or ids cannot be read: never a pass. A frozen file the commit does not change is fine. A new file under a harness glob that is not in the record passes after the freeze (the record binds only its files, as `frozen_drift` does). Any offender returns the second refusal text.
   - Compare ids, never the sha256 of the blob: git stores a file after its clean filters, so under `text eol=crlf`, `ident` or Git LFS the blob of an unchanged file has other bytes than the frozen file, and the stage could never commit it. `--path` applies the filters `git add` applied.
   - Before the second refusal returns, put each offending frozen file back in the worktree: take `host_verify::store::lock_stage(work_dir, &stage.id)`, load the record again under it, and write `read_frozen(..)` with `restore_no_follow(worktree root, path, bytes, mode)`, the mode of the file there without its setuid, setgid and sticky bits, or 0644 when it is gone (create its parent with `safe_create_dir_all_in_workdir`, as `restore_at` does). Reason: the stage session's sandbox denies it these paths, a codex or agy unit's does not, so a frozen file can drift and the session cannot repair it; completion, a full check and a contract dispute all refuse while it has drifted. A failed write changes the text of the refusal and never the refusal. Before the freeze nothing is written: those files are the writer's.
5. `apply_commit` hands `&payload.expected_head` and `&payload.expected_tree` to `prepare`, and `prepare` to `prepare_stage` alone. In `prepare_stage`, after `pinned_worktree(..)?` has been bound to a local (`let git = pinned_worktree(site.repo_root, &stage)?;`), call `commit_guard::guard_stage_commit(site.work_dir, &stage, &git, head, tree)?;` before `Ok(Prepared { git, .. })`. The `?` fits: `prepare_stage` returns `Result<_, String>`. The test `daemon_commit_refuses_active_worker` in the same file gains the arguments.
6. Keep `commit.rs` under 400 lines (340 at 3d7d3271f). Keep every function under 50 lines: split `guard_stage_commit` into `before_freeze`, `after_freeze` and `put_back`.
7. `commands/stage/contracts/restore.rs`: a stage session's sandbox can refuse the rename (`EROFS`, `EACCES`, or `EBUSY` for a file bound read-only). When the error of `restore_no_follow` or of the directory it needs carries one of these, the message goes on: ``this session may not write frozen files: run `git add <path>` and `loom stage commit <stage-id> -m ".."`; loom refuses that commit and puts the frozen copy back, then stage the file again``. The command stays as it is for a session or an operator that can write.

## Tests (`commit_guard_tests.rs`)

Drive through the drain as `commit_tests.rs` does (`fixture()`, `repository(&fx)`, `relay_commit`, `staged_payload`, `reason_of`); reuse its helpers by declaring the file as a child module the way `commit_tests.rs` declares `guarded` (`#[path]`), or call `guard_stage_commit` directly on a pinned worktree built with `contract_worktree`. Set the stage's `contracts`, `harness` and `working_dir` with `update_stage`. Write a freeze record with `crate::verify::contracts::store::write_freeze` (read its signature at the stage base) or by writing the record JSON at the path `store` reads.

- `a_stage_commit_touching_a_contract_before_the_freeze_is_refused`: contract file `tests/test_orders.py` (a pytest fixture) staged, no record. Asserts `Refused`, the reason names the path, and the branch tip is unmoved. Rejects: no guard.
- `a_stage_commit_touching_a_rust_contract_before_the_freeze_is_refused`: same with `tests/orders_contract.rs`.
- `a_commit_touching_a_harness_glob_path_before_the_freeze_is_refused`: harness `tests/fixtures/**`, staged `tests/fixtures/data.json`. Rejects: a guard that checks contract files only.
- `a_commit_elsewhere_passes`: staged `src/orders.py`. Applied. Rejects: a guard that refuses every commit of a stage with contracts.
- `a_contract_path_under_a_working_dir_is_matched_relative_to_it`: stage `working_dir` `pkg`, contract `file` `tests/test_a.py`, staged `pkg/tests/test_a.py` refused; staged `tests/test_a.py` (outside the working directory) passes. Rejects: matching git paths without the prefix strip.
- `after_the_freeze_a_changed_frozen_file_is_refused`: record holds the sha256 of the original; staged bytes differ. Refused with the dispute text. Rejects: a guard before the freeze only.
- `after_the_freeze_an_unchanged_frozen_file_passes`: staged bytes equal the frozen hash (for example a mode-only restage of identical content, or a re-add of identical bytes alongside `src/x`). Applied.
- `after_the_freeze_an_unchanged_file_under_an_eol_attribute_passes`: `.gitattributes` holds `*.csv text eol=crlf`, the frozen harness file `tests/fixtures/orders.csv` has CRLF lines, and the first commit adds it. Applied. The same file with one more line is refused. Rejects comparing the sha256 of the blob.
- `after_the_freeze_a_staged_delete_of_a_frozen_file_is_refused`.
- `a_changed_frozen_file_is_put_back_when_its_commit_is_refused`: after the refusal the worktree file holds the frozen bytes and the reason holds `stage them again`; staging it again with `src/orders.py` and relaying the commit is applied. A deleted file comes back too. Rejects a refusal that leaves the session with a file it cannot write.
- `a_tree_that_is_no_object_id_is_refused`: a payload tree of `--output=x`, and a payload head of the same text, are refused and git never sees them.
- `the_guard_judges_the_ids_of_the_request`: `guard_stage_commit` is called with a forbidden tree while the index holds the innocuous one: refused. Then a commit holding the forbidden tree is made the worktree's HEAD and the call names the earlier commit as `head`: refused again. Rejects a guard that reads the index, and one that diffs against HEAD.
- `a_stage_without_contracts_is_unaffected`: empty `contracts` and `harness`; a commit of any path passes without reading the freeze record.
- `the_refusal_strips_control_characters_from_a_path`: a staged path holding an escape byte appears without it.

`restore_tests.rs`: `a_restore_the_session_cannot_write_names_the_commit_route`: the target's directory is mode 0555 (skip as root): the error holds `loom stage commit`. Rejects a bare "Read-only file system".

Every test that reads a stage's paths has a pytest-shaped and a cargo-shaped fixture (the two tests above) because the guard reads a project's file names.

## Checks to run

```bash
cd loom && cargo test --lib orchestrator::core::inbox_drain::commit_guard_tests
cd loom && cargo test --lib orchestrator::core::inbox_drain::commit_tests
cd loom && cargo test --lib commands::stage::contracts::restore
cd loom && cargo fmt -- --check
```

(run `cargo fmt` on the two new files if the check reports a difference.)

## Traps

- The commit takes the tree named by the payload's `expected_tree` on the parent `expected_head`, and refuses when the index no longer writes that tree or HEAD has moved (`commit_staged`, `require_tree`, `require_head`; read them at the stage base). The guard judges the same two ids. If the commit takes another tree or parent at your base, stop and report.
- `hash-object` without `-w` writes nothing. Its last argument is a path under loom's state directory, which no session can write.
- A contract session never commits (`relay/matrix.rs`, a `Contract` session may not relay `commit`): the guard runs for `SessionType::Stage` only, through `prepare_stage`. `prepare_merge` and `prepare_knowledge` stay unguarded.
- `load_freeze` returns `None` before the freeze and `Some` after. An accepted contract dispute rewrites the record; the guard always reads the current one.
- Paths in `FrozenFile` and `ContractSpec.file` are relative to `working_dir`; git paths are relative to the worktree root (`verify/contracts/drift.rs`, `frozen_drift`).
- `frozen_files_gate` (`verify/completion/static_gates.rs`) stays as the gate-time check. Do not edit it.
- Plan text is untrusted (common.md rule 12): strip control characters from every path in the refusal; compile no glob from plan text beyond `harness_matches`.

## Report back

Files changed; a name that moved; whether `commit_staged` commits the tree you judged; anything for plan 5; anything unresolved.
