Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief. Also read `doc/plans/briefs/compiled-plans/regenerated-merge/foundation.md` (the main agent's declarations, final).

Stage `regenerated-merge`, worker `w2-regenerate`, lane opus (the confinement boundary and the declared-paths check span git and the runner). Builds D4, D5, D6, D7, D8, D9, D10, D11, D12.

## Files you own

- `loom/src/git/merge/regenerate.rs` (exists from the foundation with the pinned declarations and an `unimplemented!` body; fill it)
- `loom/src/git/merge/regenerate/checkout.rs` (new; `mod checkout;` and `#[cfg(test)] mod tests;` in `regenerate.rs`)
- `loom/src/git/merge/regenerate/tests.rs` (new)
- `loom/src/git/merge/index_conflict.rs`: one edit, `fn index_git` becomes `pub(super) fn index_git`. Nothing else in that file.

Read only: `loom/src/git/merge/{tree.rs,regenerated_store.rs,resolve.rs,test_support.rs}`, `loom/src/verify/impact_tests/base.rs`, `loom/src/git/runner.rs`, `loom/src/plan/regenerated.rs` (written by stage compiled-skeleton; see its brief `doc/plans/briefs/compiled-plans/compiled-skeleton/w2-regenerated.md`).

## Code map (read at 3d7d3271f)

| file | symbol | today |
|---|---|---|
| `git/merge/index_conflict.rs` | `pub fn merge_tree_resolving_index(repo, target, branch) -> Result<TreeMerge>` | merge-tree with the INDEX.md-only conflict resolved. The index case comes first: a merge it resolves is `Clean` here and needs no regeneration |
| `git/merge/index_conflict.rs` | `fn index_git(repo: &Path, args: &[&str], env: &[(&str, &OsStr)]) -> Result<String>` | runs `git -c core.splitIndex=false <args>` in `repo` with `env`; trimmed stdout; `Err` on a non-zero exit. Used there with `GIT_INDEX_FILE` in a scratch directory |
| `git/merge/tree.rs` | `TreeMerge::{Clean{tree}, Conflict{tree, paths}}`; `pub(crate) fn rev_parse(repo, rev) -> Result<String>` | as named |
| `git/runner.rs` | `run_git(args, repo) -> Result<Output>`, `run_git_checked(args, repo) -> Result<String>`, `run_git_checked_bytes(args, repo) -> Result<Vec<u8>>`, `run_git_with_env(args, env, repo)`, `run_git_bool(args, repo) -> bool` | the only way to run git in this crate |
| `verify/impact_tests/base.rs` | `pub(crate) struct BaseCheckout`; `pub(crate) fn create_in(parent: &Path, worktree: &Path, commit: &str) -> Result<Self>`; `pub(crate) fn root(&self) -> &Path`; `pub(crate) const DRY_RUN_PREFIX: &str = "loom-dry-run-"` | `create_in` makes `tempfile` directory `<parent>/loom-dry-run-XXXX/`, runs `git clone --shared --no-checkout` of the common git directory of the repository holding `worktree` into `<dir>/checkout`, then `git checkout --detach <commit>`. `worktree` is any path of the repository (pass `inputs.repo`). `commit` must be an object the repository holds. `Drop` removes the directory and logs a warning when it cannot. The module path is `crate::verify::impact_tests::base` (`pub(crate) mod base`) |
| `commands/plan/verify/dry_run_cleanup.rs` | `begin(parent) -> Result<RunLock>`, `register(dir) -> Registered`, `retire_on_signal()` (all `pub(super)`), private `sweep_stale(parent)` | the dry run's cleanup: under `.loom/dry-run` it takes an advisory lock, removes every `loom-dry-run-*` directory when it holds the lock exclusively, and removes the registered checkout on SIGINT, SIGTERM and SIGHUP. The module is a private `mod cleanup` of `commands::plan::verify::dry_run`: **it cannot be called from `git::merge`** and must stay private |
| `models/dispute.rs` | `pub(crate) fn strip_control(s: &str, kept: &[char]) -> String` | removes control characters |
| `plan/regenerated.rs` (compiled-skeleton) | `is_regenerated(path, entries) -> bool`, `matching(path, entries) -> Vec<&RegeneratedPath>`, `read_snapshot` | glob matching of a path against the entries' `paths`; plan order |
| `git/merge/regenerated_store.rs` (w1) | `StoreKey`, `StoredOutcome`, `lookup`, `record` | pinned in foundation.md section 3 |

Read this map again at the stage base before the first edit, anchor by symbol or sentinel phrase and never by line number, and report any name that moved (in particular a changed `BaseCheckout::create_in` signature or a `read_snapshot`/`matching` shape that differs from foundation.md).

## Decision on the dry run's cleanup (settled here)

The dry run's cleanup API is unreachable and its lock is for `.loom/dry-run`. Do not change its visibility. Instead `checkout.rs` has `fn remove_stale_checkouts(parent: &Path)`, called before `create_in`: remove every directory directly under `parent` whose name starts with `DRY_RUN_PREFIX` and whose modified time is older than 2 hours (`const STALE_CHECKOUT_AGE: Duration = Duration::from_secs(2 * 60 * 60)`; the busy ceiling is 1,200 s and the stall bound 1,800 s, so no live attempt is that old); ignore errors, log one `tracing::warn!` per directory that cannot be removed. This is the sweep after a daemon restart. A signal handler is not installed (the daemon owns its signals). Report that the parent of `inputs.scratch_parent` must hold nothing else with that prefix.

## Pinned signatures

Copy foundation.md section 2 (`RegenerationInputs`, `Regeneration`, `RegenerationRunner`, `regenerate_conflict`, `EARLIER_ATTEMPT_FAILED`, `REFUSED_UNCONFINED`) unchanged. Message texts the tests assert:

- `EARLIER_ATTEMPT_FAILED`, `REFUSED_UNCONFINED` (constants).
- A declared-paths failure reason contains `outside the declared paths: <path>`.
- A missing working directory reason contains `working_dir <dir> is absent from the merged tree`.

Every reason built from plan text (a command, a glob, a working directory, a path) goes through `strip_control(text, &[])` and is cut to 300 characters (`crate::utils::truncate_for_display(text, 300)`) (common.md rule 12).

## Steps

`regenerate_conflict` is a short sequence over helpers in `checkout.rs`; keep every function under 50 lines and both files under 400.

1. If `inputs.entries` is empty return `NotApplicable`. Resolve `inputs.target` and `inputs.branch` with `git rev-parse --verify <rev>^{commit}` (`run_git_checked`, in `inputs.repo`) to full ids; on `Err` return `NotApplicable` and log `tracing::debug!` (the caller's merge code reports it).
2. `merge_tree_resolving_index(inputs.repo, &target_id, &branch_id)`: `Err` or `Clean` gives `NotApplicable`. For `Conflict { tree, paths }`: `NotApplicable` when `paths` is empty or any path fails `is_regenerated(path, inputs.entries)` (D4). Nothing is stored.
3. Key: `StoreKey { target: &target_id, branch: &branch_id, conflict: &tree }`. `lookup`: `Some(Resolved { tree })` gives `Stored { tree }` (D6; confirm `git cat-file -e <tree>^{tree}` with `run_git_bool`, else continue as a miss); `Some(Failed)` gives `Failed { reason: EARLIER_ATTEMPT_FAILED.into() }`.
4. `inputs.confinement == CommandConfinement::Inherit`: `record` `Failed`, return `Failed { reason: REFUSED_UNCONFINED.into() }` (D7). No git object is created before this point except by `merge_tree_resolving_index`.
5. Entries that run (D5): for each conflicted path, `matching(path, inputs.entries)`; the union in snapshot order, deduplicated by index in `inputs.entries` (clone the entries into a `Vec<RegeneratedPath>` named `ran`). The declared set is `ran`.
6. Working directories (D10), before anything runs and before the checkout exists: reject (as a failure, step 12) a `working_dir` that is absolute or has a `..` component. After the checkout exists and before provision: `root.join(working_dir)` must be a directory whose canonical path starts with the canonical `root`, else the failure `working_dir <dir> is absent from the merged tree`.
7. Input tree (D8), `checkout.rs::input_tree(repo, target_id, tree, paths) -> Result<String>`: a private index file in a `tempfile::TempDir` (prefix `loom-regen-index-`, inside `inputs.scratch_parent`, removed on drop), `GIT_INDEX_FILE` env, every call through `index_git` (now `pub(super)`; import it with `super::super::index_conflict::index_git` or the path your module nesting needs). `read-tree <tree>`; for each conflicted path `ls-tree --full-tree -z <target_id> -- <path>` (parse `<mode> <type> <oid>\t<path>`): when the target has it, `update-index --add --cacheinfo <mode>,<oid>,<path>`, else `update-index --force-remove -- <path>`. `write-tree` gives the input tree id; `commit-tree <input tree> -m regenerate` with no parent, run with the environment `GIT_AUTHOR_NAME=loom GIT_AUTHOR_EMAIL=loom@localhost GIT_COMMITTER_NAME=loom GIT_COMMITTER_EMAIL=loom@localhost` and `commit.gpgsign` off (`-c commit.gpgsign=false`), gives the input commit id. All of it runs in `inputs.repo` on the object store only; nothing is checked out or written to the working tree of `inputs.repo`.
8. Checkout: `remove_stale_checkouts(inputs.scratch_parent)`, `create_dir_all(scratch_parent)`, `BaseCheckout::create_in(inputs.scratch_parent, inputs.repo, &input_commit)`; `root = checkout.root()`. It is dropped at the end of `regenerate_conflict` on every path.
9. Provision (D9): each of `inputs.provision` in order through `runner.provision(entry, root)`; the first `Err(reason)` fails the attempt.
10. Declared paths before, D11: `checkout.rs::status(root) -> Result<BTreeSet<String>>` runs `git status --porcelain=v1 -z --untracked-files=all --no-renames` in `root` through `run_git_checked_bytes`; each `-z` record is `XY<space>path`; the set holds the whole record (status code and path). Take it once after provision (`before`).
11. Commands (D10): each entry of `ran` in order: `runner.run(&entry.command, root, &root.join(&entry.working_dir))`; the first `Err` fails the attempt. After the last, take `after`. Every record in the symmetric difference of `before` and `after` names a path; each path must satisfy `is_regenerated(path, &ran)` else the failure `outside the declared paths: <path>` (the first offender in sorted order). Deletions under a glob are allowed; deletions outside fail by the same rule.
12. Result tree (D12), `checkout.rs::result_tree(repo, root, input_tree, changed) -> Result<String>`: a second private index, `read-tree <input tree>`; for each changed path: file absent in `root` gives `update-index --force-remove -- <path>`; `symlink_metadata` says symlink gives an error (`a symlink at <path>`); otherwise `git hash-object -w --path <path> -- <absolute file in root>` run in `inputs.repo` (objects go to the repository's store; the checkout is a shared clone, its new objects would stay in it), mode `100755` when the file's permission bits include `0o111` (`std::os::unix::fs::PermissionsExt`), else `100644`, then `update-index --add --cacheinfo <mode>,<oid>,<path>`. `write-tree` gives R. Then `git diff-tree -r --name-only -z <input tree> <R>` in `inputs.repo`: every path must satisfy `is_regenerated(path, &ran)` else the same `outside the declared paths` failure. Both checks run (the status guards writes, the diff guards the store).
13. Success: `record` `Resolved { tree: R }`, return `Stored { tree: R }`. Any failure in steps 5 to 12 (and 4): `record` `Failed` when the key exists (log a `tracing::warn!` if `record` errs), return `Failed { reason }`. A reason that comes from a runner `Err` is prefixed by the entry's command text, stripped and cut as above.

## Tests

`loom/src/git/merge/regenerate/tests.rs`. A plain runner (`struct ShellRunner { calls: Cell<usize>, ... }`) implements `RegenerationRunner`: `run` executes `sh -c <command>` with the working directory set, `Err(stderr or status)` on non-zero; `provision` returns `Ok(())` and counts. Repos from `test_support::init_repo`; `scratch_parent` and `work_dir` are separate `TempDir`s; `confinement` is `CommandConfinement::Strict` or the project's confined variant (read `models::stage::CommandConfinement` for the name; any value but `Inherit`).

Fixture A (text): inputs `a.txt`, `b.txt`, output `gen/out.txt` = `cat a.txt b.txt`; entry `{ paths: ["gen/**"], command: "cat a.txt b.txt > gen/out.txt", working_dir: "." }`. Fixture B (not Rust, JSON): inputs `api/one.json`, `api/two.json`, output `client/gen.json`; entry `{ paths: ["client/gen.json"], command: "cat api/*.json > client/gen.json", working_dir: "." }`. Both sides edit an input and regenerate the output, so the merge conflicts in the output only.

- `a_conflict_confined_to_regenerated_paths_is_stored` (both fixtures): `Stored { tree }`; the tree's `gen/out.txt` (`git show <tree>:gen/out.txt`) equals new `a.txt` + new `b.txt`; `resolve_conflicts` (w1) then gives `Clean { tree }`. Rejects taking either side of the output.
- `a_path_outside_the_globs_is_not_applicable`: both sides also edit `c.txt` incompatibly: `NotApplicable`, `calls == 0`, the store directory empty. Rejects regenerating a partial conflict.
- `a_write_outside_the_declared_paths_fails`: command also does `echo x >> a.txt`: `Failed` whose reason contains `outside the declared paths: a.txt`; the store holds `Failed`. Rejects storing whatever the command left.
- `a_deleted_tracked_file_outside_the_globs_fails`: command also does `rm b.txt`: `Failed`, reason names `b.txt`.
- `a_failing_command_fails_and_is_recorded`: command `exit 3`: `Failed`; `lookup` on the key gives `Failed`. Rejects storing the input tree.
- `an_earlier_failure_is_not_retried`: run twice with a failing runner; the second returns `Failed { reason: EARLIER_ATTEMPT_FAILED }` and `calls` did not move.
- `inherit_confinement_is_refused`: `Failed { reason: REFUSED_UNCONFINED }`, `calls == 0`.
- `a_missing_working_dir_fails`: `working_dir: "nope"`: `Failed`, reason contains `working_dir nope is absent from the merged tree`; also `..` and an absolute path fail with no command run.
- `two_matching_entries_both_run_in_snapshot_order`: two entries both matching `gen/out.txt`, commands appending `1` then `2` to a log file under `gen/`: the log reads `12`.
- `a_glob_matching_nothing_never_runs`: a third entry whose glob matches no conflicted path runs no command (the runner records commands).
- `a_clean_merge_is_not_applicable`: no conflict: `NotApplicable`, `calls == 0`.
- `a_symlink_in_the_output_fails`: command `ln -s a.txt gen/out.txt`: `Failed`.
- `stale_checkouts_are_swept`: a `loom-dry-run-old` directory in `scratch_parent` with mtime 3 hours back is gone after an attempt; a fresh one and a differently named one stay.

## Checks to run

```bash
cargo fmt --manifest-path loom/Cargo.toml -- loom/src/git/merge/regenerate.rs loom/src/git/merge/regenerate/checkout.rs loom/src/git/merge/regenerate/tests.rs loom/src/git/merge/index_conflict.rs
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo test --manifest-path loom/Cargo.toml --lib git::merge::regenerate
cargo test --manifest-path loom/Cargo.toml --lib git::merge::index_conflict
```

The tests that call `resolve_conflicts` need w1's body; if w1 has not returned, assert through `regenerated_store::lookup` instead and say so.

## Traps

- Never run a command or a git write in `inputs.repo`'s working tree: every git call there is object plumbing or a private index (`mistakes/merge-in-operator-checkout.md`; `git/merge/tree.rs` header).
- A `--shared` clone writes new objects into itself: build R from the repository (`hash-object -w` in `inputs.repo`), never `write-tree` in the checkout.
- `git status` hides ignored files; a command that writes an ignored file passes the status check and is never stored (R is built from status-visible paths only). That is intended.
- No command may run while a merge lock is held: this function takes no `MergeLock`, and the caller holds the resolver lock only (D14).
- Provision uses the stage's confinement and a cold cache; do not read the stage cache (`verify/impact_tests/base/prepare.rs`).
- `rg -F 'replaced by w2' loom/src` must find nothing when you return.

## Report back

Files changed; names that moved; the dry-run cleanup decision above (and the 2-hour sweep and prefix sharing); anything for plan 5 (cold provision per attempt, unverified kill of a confined child on daemon crash); anything unresolved.
