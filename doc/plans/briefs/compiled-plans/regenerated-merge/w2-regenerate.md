Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief. Also read `doc/plans/briefs/compiled-plans/regenerated-merge/foundation.md` (the main agent's declarations, final).

Stage `regenerated-merge`, worker `w2-regenerate`, lane opus (the confinement boundary and the declared-paths check span git and the runner). Builds D4, D5, D6, D7, D8, D9, D10, D11, D12.

## Files you own

- `loom/src/git/merge/regenerate.rs` (exists from the foundation with the pinned declarations and an `unimplemented!` body; fill it)
- `loom/src/git/merge/regenerate/checkout.rs` (new; `mod checkout;` and `#[cfg(test)] mod tests;` in `regenerate.rs`)
- `loom/src/git/merge/regenerate/tests.rs` (new)
- `loom/src/git/merge/index_conflict.rs`: one edit, `fn index_git` becomes `pub(super) fn index_git`. Nothing else in that file.

Read only: `loom/src/git/merge/{tree.rs,regenerated_store.rs,resolve.rs,test_support.rs}`, `loom/src/verify/impact_tests/base.rs` and `loom/src/stage_cache/base_checkout.rs` (models to read, never to import), `loom/src/git/runner.rs`, `loom/src/plan/regenerated.rs` (written by stage compiled-skeleton; see its brief `doc/plans/briefs/compiled-plans/compiled-skeleton/w2-regenerated.md`).

## Code map (read at 3d7d3271f)

| file | symbol | today |
|---|---|---|
| `git/merge/index_conflict.rs` | `pub fn merge_tree_resolving_index(repo, target, branch) -> Result<TreeMerge>` | merge-tree with the INDEX.md-only conflict resolved. The index case comes first: a merge it resolves is `Clean` here and needs no regeneration |
| `git/merge/index_conflict.rs` | `fn index_git(repo: &Path, args: &[&str], env: &[(&str, &OsStr)]) -> Result<String>` | runs `git -c core.splitIndex=false <args>` in `repo` with `env`; trimmed stdout; `Err` on a non-zero exit. Used there with `GIT_INDEX_FILE` in a scratch directory |
| `git/merge/tree.rs` | `TreeMerge::{Clean{tree}, Conflict{tree, paths}}`; `pub(crate) fn rev_parse(repo, rev) -> Result<String>` | as named. git writes the revision strings it is given into the conflict markers, so `Conflict.tree` differs between a ref name and its commit id: pass full commit ids only |
| `git/runner.rs` | `run_git(args, repo) -> Result<Output>`, `run_git_checked(args, repo) -> Result<String>`, `run_git_checked_bytes(args, repo) -> Result<Vec<u8>>`, `run_git_with_env(args, env, repo)`, `run_git_bool(args, repo) -> bool` | the only way to run git in this crate |
| `verify/impact_tests/base.rs` | `BaseCheckout::check_out`, `common_dir` | the model of the checkout: `git rev-parse --path-format=absolute --git-common-dir` gives the common git directory; `git clone --quiet --shared --no-checkout -- <common> <dir>/checkout` run in `<dir>`; `git checkout --quiet --detach <commit>` in the checkout; `Drop` removes the directory. Read it, do not import it: `loom/tests/layering_contracts.rs::models_fs_git_do_not_import_verify` fails any production file under `loom/src/git` that names `crate::verify`, and it is an acceptance command of this stage |
| `stage_cache/base_checkout.rs` | `plumbing`, `is_clean_at` (both private) | the model of git over a checkout that confined code writes: `GIT_DIR` the repository's common git directory, `GIT_WORK_TREE` the checkout, `GIT_INDEX_FILE` a private index, through `run_git_with_env`; its module docs say why. An `env` that names `GIT_DIR` is never routed (`git/runner.rs`, `run_git_with_env_within`) |
| `models/dispute.rs` | `pub(crate) fn strip_control(s: &str, kept: &[char]) -> String` | removes control characters |
| `plan/regenerated.rs` (compiled-skeleton) | `is_regenerated(path, entries) -> bool`, `matching(path, entries) -> Vec<&RegeneratedPath>`, `read_snapshot` | glob matching of a path against the entries' `paths`; plan order |
| `git/merge/regenerated_store.rs` (w1) | `StoreKey`, `StoredOutcome`, `lookup`, `record` | pinned in foundation.md section 3 |

Read this map again at the stage base before the first edit, anchor by symbol or sentinel phrase and never by line number, and report any name that moved (in particular a `read_snapshot`/`matching` shape that differs from foundation.md).

## The checkout and its sweep (settled here)

`checkout.rs` holds, all `pub(super)`:

```rust
/// Name prefix of every directory an attempt makes in its scratch parent.
pub(super) const CHECKOUT_PREFIX: &str = "loom-regen-";
const STALE_CHECKOUT_AGE: Duration = Duration::from_secs(2 * 60 * 60);

/// A detached checkout of one commit, removed on drop.
pub(super) struct Checkout { dir: TempDir, root: PathBuf }   // root is <dir>/checkout
impl Checkout {
    pub(super) fn create(parent: &Path, repo: &Path, commit: &str) -> Result<Self>;
    pub(super) fn root(&self) -> &Path;
}
/// The repository's common git directory, absolute.
pub(super) fn common_dir(repo: &Path) -> Result<String>;
pub(super) fn remove_stale_checkouts(parent: &Path);
```

`create` makes a `tempfile` directory with the prefix in `parent` and runs the three git commands of the code map's model through `run_git_checked`. The layout `<dir>/checkout` is fixed: w3 puts the build cache at `root.parent()/cache`, so it goes away with the checkout.

`remove_stale_checkouts` runs before `create`: it removes every directory directly under `parent` whose name starts with `CHECKOUT_PREFIX` and whose modified time is older than `STALE_CHECKOUT_AGE`. Attempts run one at a time on the daemon's tick thread, so what it finds is left from a daemon that died. It ignores errors and logs one `tracing::warn!` per directory it cannot remove. No signal handler is installed (the daemon owns its signals).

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
6. Working directories (D10), before anything runs and before the checkout exists: reject (as a failure, step 13) a `working_dir` that is absolute or has a `..` component. After the checkout exists and before provision: `root.join(working_dir)` must be a directory whose canonical path starts with the canonical `root`, else the failure `working_dir <dir> is absent from the merged tree`.
7. Input tree (D8). `create_dir_all(inputs.scratch_parent)`, then one private index directory for the whole attempt, a `tempfile::TempDir` (prefix `loom-regen-index-`, inside `inputs.scratch_parent`, removed on drop); it holds the three index files of steps 7, 10 and 12. `checkout.rs::input_tree(repo, index, target_id, tree, paths) -> Result<(String, String)>` returns the input tree id and the input commit id: `GIT_INDEX_FILE` env naming `index`, every call through `index_git` (now `pub(super)`; import it with `super::super::index_conflict::index_git` or the path your module nesting needs). `read-tree <tree>`; for each conflicted path `ls-tree --full-tree -z <target_id> -- <path>` (parse `<mode> <type> <oid>\t<path>`): when the target has it, `update-index --add --cacheinfo <mode>,<oid>,<path>`, else `update-index --force-remove -- <path>`. `write-tree` gives the input tree id; `commit-tree <input tree> -m regenerate` with no parent, run with the environment `GIT_AUTHOR_NAME=loom GIT_AUTHOR_EMAIL=loom@localhost GIT_COMMITTER_NAME=loom GIT_COMMITTER_EMAIL=loom@localhost` and `commit.gpgsign` off (`-c commit.gpgsign=false`), gives the input commit id. All of it runs in `inputs.repo` on the object store only; nothing is checked out or written to the working tree of `inputs.repo`.
8. Checkout: `remove_stale_checkouts(inputs.scratch_parent)`, `Checkout::create(inputs.scratch_parent, inputs.repo, &input_commit)`; `root = checkout.root()`. It is dropped at the end of `regenerate_conflict` on every path.
9. Provision (D9): each of `inputs.provision` in order through `runner.provision(entry, root)`; the first `Err(reason)` fails the attempt.
10. Declared paths before, D11: `checkout.rs::changes(common: &str, root: &Path, index: &Path) -> Result<BTreeMap<String, PathState>>`. The checkout's own `.git` lies in the tree the commands write, and a filter planted in its config or attributes would make git run a program on the host; so from the first provision entry on, no git command of loom's discovers it. Every git call that looks at the checkout goes through one helper `plumbing(common, root, index, args)`: `run_git_with_env` in `root` with `GIT_DIR=<common>`, `GIT_WORK_TREE=<root>`, `GIT_INDEX_FILE=<index>` and `-c core.splitIndex=false` first in the arguments. `index` is a second file in the private index directory. Fill it once with `read-tree <input tree>` before the provision. Each `changes` call then runs `update-index -q --refresh` (its exit code says nothing), `diff-files --name-only -z` (tracked files changed or deleted) and `ls-files --others --exclude-standard -z` (untracked, not ignored); the keys are the union of the last two. `PathState` is a private enum with `PartialEq`: `Absent`; `File { executable, sha256 }` for a regular file, hashed in chunks from a handle opened without following a link; `Link(target)`; `Other` for anything else, a path beneath a linked directory included, which never equals another state (write `PartialEq` by hand, `Other` unequal to itself). Names alone would miss a file the provision changed and a command then changed again. Take it once after provision (`before`).
11. Commands (D10): each entry of `ran` in order: `runner.run(&entry.command, root, &root.join(&entry.working_dir))`; the first `Err` fails the attempt. After the last, take `after`. Every path whose state differs between `before` and `after`, a path that stands in one of them only included, must satisfy `is_regenerated(path, &ran)`, else the failure `outside the declared paths: <path>` (the first offender in sorted order). Deletions under a glob are allowed; deletions outside fail by the same rule.
12. Result tree (D12), `checkout.rs::result_tree(common, root, index, input_tree, changed) -> Result<String>`. `changed` is every key of `after` that satisfies `is_regenerated(path, &ran)`, whether or not it stands in `before`: a provision may already have rewritten a declared output (`uv sync` rewrites `uv.lock`, `bun install` rewrites `bun.lock`), the command then changes nothing, and the input tree still holds the target's copy. `index` is a third file: `read-tree <input tree>`; for each path of `changed`: file absent in `root` gives `update-index --force-remove -- <path>`; anything `symlink_metadata` does not call a regular file gives an error (`a symlink at <path>`, or `not a regular file: <path>`); a parent directory whose canonical path is not `<canonical root>/<parent of path>` gives `a symlink at <path>` too, so no file outside the checkout is read; otherwise `hash-object -w --path <path> -- <absolute file in root>` through `plumbing` (the object goes to the repository's store, which `GIT_DIR` names), mode `100755` when the file's permission bits include `0o111` (`std::os::unix::fs::PermissionsExt`), else `100644`, then `update-index --add --cacheinfo <mode>,<oid>,<path>`. `write-tree` gives R. Then `git diff-tree -r --name-only -z <input tree> <R>` in `inputs.repo`: every path must satisfy `is_regenerated(path, &ran)` else the same `outside the declared paths` failure. Both checks run (the first guards writes, the diff guards the store).
13. Success: `record` `Resolved { tree: R }`, return `Stored { tree: R }`. Any failure in steps 5 to 12 (and 4): `record` `Failed` when the key exists (log a `tracing::warn!` if `record` errs), return `Failed { reason }`. A reason that comes from a runner `Err` is prefixed by the entry's command text, stripped and cut as above.

## Tests

`loom/src/git/merge/regenerate/tests.rs`. A plain runner (`struct ShellRunner { calls: Cell<usize>, ... }`) implements `RegenerationRunner`: `run` executes `sh -c <command>` with the working directory set, `Err(stderr or status)` on non-zero; `provision` returns `Ok(())` and counts. Repos from `test_support::init_repo`; `scratch_parent` and `work_dir` are separate `TempDir`s; `confinement` is `CommandConfinement::Confined` (the enum has two variants, `Confined` and `Inherit`).

Fixture A (text): inputs `a.txt`, `b.txt`, output `gen/out.txt` = `cat a.txt b.txt`; entry `{ paths: ["gen/**"], command: "cat a.txt b.txt > gen/out.txt", working_dir: "." }`. Fixture B (not Rust, JSON): inputs `api/one.json`, `api/two.json`, output `client/gen.json`; entry `{ paths: ["client/gen.json"], command: "cat api/*.json > client/gen.json", working_dir: "." }`. Both sides edit an input and regenerate the output, so the merge conflicts in the output only.

- `a_conflict_confined_to_regenerated_paths_is_stored` (both fixtures): `Stored { tree }`; the tree's `gen/out.txt` (`git show <tree>:gen/out.txt`) equals new `a.txt` + new `b.txt`; `resolve_conflicts` (w1) then gives `Clean { tree }`. Rejects taking either side of the output.
- `a_path_outside_the_globs_is_not_applicable`: both sides also edit `c.txt` incompatibly: `NotApplicable`, `calls == 0`, the store directory empty. Rejects regenerating a partial conflict.
- `a_write_outside_the_declared_paths_fails`: command also does `echo x >> a.txt`: `Failed` whose reason contains `outside the declared paths: a.txt`; the store holds `Failed`. Rejects storing whatever the command left.
- `a_deleted_tracked_file_outside_the_globs_fails`: command also does `rm b.txt`: `Failed`, reason names `b.txt`.
- `a_second_write_to_a_file_the_provision_changed_fails` (both fixtures): `provision` appends a line to the tracked `a.txt` (`api/one.json`) and creates the untracked `notes.txt`; the command writes its output and appends another line to one of the two: `Failed`, reason `outside the declared paths: <path>`, the store holds `Failed`. With a command that leaves both as the provision left them: `Stored`, and the tree holds neither change. A mode change of `a.txt` by the command alone fails as well. Rejects a comparison of path names.
- `a_failing_command_fails_and_is_recorded`: command `exit 3`: `Failed`; `lookup` on the key gives `Failed`. Rejects storing the input tree.
- `an_earlier_failure_is_not_retried`: run twice with a failing runner; the second returns `Failed { reason: EARLIER_ATTEMPT_FAILED }` and `calls` did not move.
- `inherit_confinement_is_refused`: `Failed { reason: REFUSED_UNCONFINED }`, `calls == 0`.
- `a_missing_working_dir_fails`: `working_dir: "nope"`: `Failed`, reason contains `working_dir nope is absent from the merged tree`; also `..` and an absolute path fail with no command run.
- `two_matching_entries_both_run_in_snapshot_order`: two entries both matching `gen/out.txt`, commands appending `1` then `2` to a log file under `gen/`: the log reads `12`.
- `a_glob_matching_nothing_never_runs`: a third entry whose glob matches no conflicted path runs no command (the runner records commands).
- `a_clean_merge_is_not_applicable`: no conflict: `NotApplicable`, `calls == 0`.
- `a_symlink_in_the_output_fails`: command `ln -s a.txt gen/out.txt`: `Failed`.
- `stale_checkouts_are_swept`: a `loom-regen-old` directory in `scratch_parent` with mtime 3 hours back is gone after an attempt; a fresh one and a differently named one stay.
- `an_output_the_provision_already_rewrote_is_stored`: one provision entry; the runner's `provision` writes the final bytes to `gen/out.txt` and its command writes the same bytes: `Stored`, and the tree's `gen/out.txt` holds them. Rejects a result tree built from the difference between `before` and `after`, which lands the target's stale copy.
- `a_git_filter_planted_in_the_checkout_never_runs`: the command runs `git config filter.x.clean 'touch <marker>; cat'` and appends `* filter=x` to `.git/info/attributes` in the checkout, then writes the output: `Stored`, and the marker file (in a `TempDir` outside the checkout) does not exist. Rejects git run on the checkout's own `.git`.
- `a_linked_directory_in_the_output_fails`: both sides track `gen/sub/x.txt` (added with `git add -f`) and a `.gitignore` that names `gen/sub`, so the listing of step 10 hides the link and only the parent check sees it; the command replaces `gen/sub` with a symlink to a `TempDir` that holds another `x.txt`: `Failed`, and the store holds `Failed`. Rejects reading a file through a linked parent.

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
- A `--shared` clone writes new objects into itself: with `GIT_DIR` naming the repository's common directory `hash-object -w` writes there. Never run `write-tree` or `git add` in the checkout.
- Nothing under `loom/src/git` names `crate::verify` (the layering test). `crate::plan`, `crate::models` and `crate::utils` are allowed.
- `ls-files --others --exclude-standard` hides ignored files; a command that writes an ignored file passes the check of step 11 and is never stored. That is intended. A tracked file is always seen, ignored or not.
- No command may run while a merge lock is held: this function takes no `MergeLock`, and the caller holds the resolver lock only (D14).
- Provision uses the stage's confinement and a cold cache; do not read the stage cache (`verify/impact_tests/base/prepare.rs`).
- `rg -F 'replaced by w2' loom/src` must find nothing when you return.

## Report back

Files changed; names that moved; anything for plan 5 (cold provision per attempt, unverified kill of a confined child on daemon crash); anything unresolved.
