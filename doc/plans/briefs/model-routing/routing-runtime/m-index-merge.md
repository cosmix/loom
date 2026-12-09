# M: merge an index-only conflict without a session

Agent: `loom-senior-software-engineer`. First read `common.md` in this directory (rules and the
pinned signature). This change sits on the path that lands every stage's work; a wrong tree
here loses work or lands conflict markers.

## Files owned

- `loom/src/git/merge/index_conflict.rs` (new)
- `loom/src/git/merge/index_conflict/tests.rs` (new)
- `loom/src/git/merge/mod.rs`
- `loom/src/orchestrator/core/merge_handler/resolver_spawn.rs`
- `loom/src/orchestrator/core/merge_handler/spawn_loop_tests.rs` (one admission test, below)

`resolver_attempts.rs` belongs to unit K2 (its doc comment included).

Read-only: `loom/src/git/merge/tree.rs`, `loom/src/git/merge/test_support.rs`,
`loom/src/git/runner.rs`, `loom/src/fs/knowledge/index.rs`, `loom/src/fs/knowledge/types.rs`,
`loom/src/fs/docs_root.rs`, `loom/src/git/signing.rs`,
`loom/src/orchestrator/signals/merge/task.rs`, and the frozen
`loom/src/git/merge/index_conflict_contract_tests.rs`. No change to `tree.rs` or `runner.rs` is
expected; if you need one, stop and report why.

## What exists

- `merge_tree(repo, target, branch) -> Result<TreeMerge>` (`loom/src/git/merge/tree.rs:184`)
  runs `git merge-tree --write-tree --name-only --no-messages -z`.
  `TreeMerge::Clean { tree }` or `TreeMerge::Conflict { tree, paths }`; the conflict tree holds
  conflict markers; `paths` is deduplicated and exact (`tree.rs:211-216`): a lone conflict in
  `doc/loom/knowledge/architecture/INDEX.md` reports exactly that path. `mod.rs:38-40`
  re-exports it, so `index_conflict.rs` uses `super::tree::{merge_tree, TreeMerge}`.
- Four production callers. Two decide whether a merge lands and are switched by this unit:
  `merge_and_advance` (`loom/src/git/merge/mod.rs:224`, the call at `:231`), the landing path
  behind every `merge_stage` caller (the daemon's `land_stage_merge`,
  `commands/stage/merge.rs:85`, `commands/stage/merge/landing.rs:93`,
  `orchestrator/auto_merge.rs:105`, `orchestrator/progressive_merge/execution.rs:54`); and
  `Orchestrator::clean_merge_settled` (`resolver_spawn.rs:95`, the call at `:96`), the daemon
  probe that returns false on a conflict so a resolver spawns. Two stay on `merge_tree`:
  `resolver_conflicting_files` (`resolver_spawn.rs:360`) lists what the resolver's own
  `git merge` will conflict on for its signal, and an index-resolved empty list there would make
  `format_failure_section` (`signals/merge.rs:195-222`) say "No conflict was predicted";
  `Committer::merge_of` (`loom/src/git/stage_commit/checks/guarded.rs:81`) checks a merge
  commit.
- The knowledge index is generated text. `generate_index(root: &Path) -> Result<String>`
  (`loom/src/fs/knowledge/index.rs:171`) renders it from a knowledge directory on disk, with no
  timestamps, config or docs-root input; it reads only `<root>/<tier1>.md` and
  `<root>/<category>/*.md` for the seven `KnowledgeFile::all()` names (`types.rs:98`), skips
  symlinks (`index.rs:115`, `:144`, `:196`) and reads through bounded no-symlink reads
  (`MAX_KNOWLEDGE_FILE_BYTES`, 1 MiB, `read.rs:10`). `loom knowledge sync` writes exactly that
  string. Today a conflict in that one file starts a resolver session whose whole job is to
  regenerate it (`knowledge_index_step`, `loom/src/orchestrator/signals/merge/task.rs:54`).
- `docs_root_for(repo)` (`loom/src/fs/docs_root.rs:354`) scans the operator checkout's
  first-level directories (`scan_trees`, `:230`) and reads the project and user `docs.root`
  preference (`:325`). Neither describes the two revisions being merged: a detached or
  unrelated checkout can hold a second `docs/loom/knowledge` and make it fail or pick another
  root. Do not call it. `DocsRoot::parse` (`:51`) is the root-name check to reuse.
- `loom/src/git/runner.rs:90-101` is a timeout table (`git_timeout`), not an allow-list:
  `ls-tree`, `cat-file`, `hash-object`, `read-tree`, `update-index` and `write-tree` all run.
  `run_git` (`:219`) has no stdin. `run_git_with_env(args, &[("GIT_INDEX_FILE", path)], repo)`
  (`:224`) strips `GIT_INDEX_FILE`, `GIT_DIR` and the rest of `REPO_REDIRECT_ENV` first, then
  applies the caller's env, so a private index cannot leak; the path must be absolute.
- `git checkout-index` takes file paths only: `checkout-index --prefix=<dir>/ --
  doc/loom/knowledge/` exits 1 ("is not in the cache"), `-a` writes the whole repository, and it
  applies `.gitattributes` filters. Do not use it.

## What to build

`pub fn merge_tree_resolving_index(repo: &Path, target: &str, branch: &str) -> Result<TreeMerge>`
in `loom/src/git/merge/index_conflict.rs`, re-exported from `loom/src/git/merge/mod.rs`.

1. Call `merge_tree`. Return `Clean` and every `Err` from it as they are.
2. On `Conflict { tree, paths }`: resolve only when `paths` is exactly one entry `P` that,
   split on `/`, is exactly `[<r>, "loom", "knowledge", "INDEX.md"]` with
   `DocsRoot::parse(<r>)` accepting `<r>` (never compare `PathBuf::display()`, never
   `ends_with`). Otherwise return the conflict unchanged.
   Then take the knowledge root from the two revisions being merged. For each of `target` and
   `branch`: list its first-level entries (`git ls-tree -z <rev>`), keep the names
   `DocsRoot::parse` accepts whose mode is `040000`, and keep those `<d>` for which
   `<d>/loom` and `<d>/loom/knowledge` are trees too (`git ls-tree -z <rev> -- <d>/loom
   <d>/loom/knowledge`, mode `040000`). This is `scan_trees`' exactly-one-tree rule applied
   to a revision. Resolve only when both revisions give the same one-element set `{<r>}`;
   two roots in one revision or different roots in the two revisions return the conflict.
3. Resolve only when both `target` and `branch` hold `P` as a regular file of the same mode:
   `git ls-tree <rev> -- <P>` shows `100644` or `100755` on each side, and the two modes are
   equal. A deletion on either side (git reports a modify/delete conflict as one path and
   leaves the edited file in the conflict tree), a symlink (`120000`) or a mode mismatch
   returns the conflict.
4. Resolve, inside one `tempfile::TempDir` that owns everything you write:
   - Materialise: `git ls-tree -r -z <conflict tree> -- <r>/loom/knowledge/`. For each entry of
     mode `100644` or `100755` whose path is a tier-1 file or sits directly under a
     `KnowledgeFile::dir_name()` directory, write its raw blob bytes
     (`git cat-file blob <oid>`, or `crate::git::runner::CatFileBatch`, `runner.rs:11`) under
     the TempDir at the same relative path. Skip `120000` and `160000` entries, so a symlinked
     topic stays out exactly as `generate_index` skips it on disk. The conflicted `INDEX.md`
     itself is not an input of `generate_index`.
   - Run `generate_index` over the materialised knowledge directory.
   - Write the bytes to a file in the TempDir and store it with
     `hash-object -w --no-filters -- <file>` (the precedent is
     `loom/src/plan_server/live/versions/git.rs:236-242`); `run_git` has no stdin.
   - Start an empty private index file inside the TempDir (absolute path), `read-tree <conflict
     tree>` into it through `run_git_with_env` with `GIT_INDEX_FILE`, replace the entry with
     `update-index --cacheinfo <mode>,<blob>,<path>` keeping the conflict tree's mode,
     `write-tree`, and return `TreeMerge::Clean { tree: <new tree> }`.
   Materialising from raw blobs is required: `checkout-index` and any worktree checkout apply
   `.gitattributes` (an `ident` attribute expands `$Id$` to `$Id: <oid> $`, `eol` rewrites
   line ends), and the generator copies blurbs verbatim, so the index would not match the
   committed topics. Respect the generator's read bound: a materialised topic larger than
   `MAX_KNOWLEDGE_FILE_BYTES` makes `generate_index` fail, which returns the conflict.
5. Any failure inside steps 2-4 returns the original `Conflict` and logs one
   `tracing::debug!` line with the cause (a persistent failure repeats on every daemon tick; a
   warn would flood the log). The resolver session remains the fallback.

Then switch exactly the two deciding callers, `merge_and_advance` and
`clean_merge_settled`, from `merge_tree` to `merge_tree_resolving_index`, imported with `use`
and called by bare name (the source graph resolves only that form, and the plan's `reachable`
checks start from both callers). No other change to them: `clean_merge_settled` then lands an
index-only conflict through `land_stage_merge`, with the merge lock, the target hold, the
control-path gate and `clean_merge_lacks_original_work` applied as for any clean merge.
`merge_and_advance` does not distinguish a resolved tree after its match: the control-path
gate, the shortstat, `PendingMerge`, `advance_target`, signing through `commit_merge` and
`record_merge` all run. `loom/src/orchestrator/core/merge_handler/resolver_spawn.rs` is 393
lines and `loom/src/git/merge/mod.rs` 356: the caller edits must not add lines to
`resolver_spawn.rs`, and `mod.rs` gains at most the `mod` and `pub use` lines.

The probes in `clean_merge_settled` run without the merge lock; that is safe because each call
uses its own TempDir and private index and writes only content-addressed objects.

A plan's `deny_write` guarded path is checked on resolver commits (`guarded.rs:55-65`), never on
the daemon's merge commit; a regenerated `INDEX.md` lands through the daemon commit, which is
intended.

## Invariants

1. A conflict whose path list is anything other than exactly the knowledge `INDEX.md` comes
   back unchanged: same tree, same paths.
2. The resolved tree differs from the conflict tree in that one path and nowhere else.
3. The `INDEX.md` blob in the resolved tree equals `generate_index` over the knowledge files of
   that same tree, byte for byte, so the next stage's completion knowledge check passes on the
   target.
4. The entry is replaced only when target and branch both hold `INDEX.md` as a regular file
   of the same mode; a symlink, a mode mismatch or a deletion on either side returns the
   conflict. The knowledge root is the one `<r>/loom/knowledge` tree both revisions hold;
   nothing reads the checkout or config to choose it.
5. Nothing touches the operator's checkout, its index or any ref: the function writes objects
   and a private index inside its TempDir only.
6. An ambiguous or differing knowledge root and every failure while resolving return the
   original conflict; none becomes `Clean` and none becomes `Err`.

## Tests

The frozen contracts cover an index-only conflict, a conflict that also names another file, a
lone `src/lib.rs` conflict, a nested `INDEX.md` and a branch that deletes the index. Add unit
tests in a new `loom/src/git/merge/index_conflict/tests.rs` (declared from `index_conflict.rs`
with `#[cfg(test)] mod tests;`), built with `crate::git::merge::test_support`
(`init_repo`, `commit_file`, `stage_branch`, `git_ok`, `git_out`, `rev`, `snapshot`) as
`loom/src/git/merge/tree/tests.rs` builds them. Never define a local git runner and never set
`user.email`: `loom/tests/test_git_guard_contracts.rs` fails the suite on either.

- Invariant 2: diff the two trees with `git diff-tree -r --name-only`.
- Invariant 4: both branches replace `INDEX.md` by different symlinks (git reports one path
  with mode `120000`); the result equals `merge_tree`'s.
- Invariant 6: a knowledge topic file over `MAX_KNOWLEDGE_FILE_BYTES` makes `generate_index`
  fail; the result equals `merge_tree`'s.
- A repository-root `INDEX.md` conflict returns the conflict.
- A repository with a non-default docs root (`docs/loom/knowledge` in both revisions)
  resolves its own index path.
- The same index-only merge run while the operator checkout is detached at an unrelated
  commit, or holds an untracked `docs/loom/knowledge`, gives the same resolved tree.
- Target holds `doc/loom/knowledge` and branch moved it to `docs/loom/knowledge` with an
  `INDEX.md` conflict on one of them: the result equals `merge_tree`'s.
- A `.gitattributes` with `*.md ident` and a topic blurb containing `$Id$`: the resolved
  `INDEX.md` blob equals `generate_index` over the raw blobs (unexpanded `$Id$`).
- End to end: `merge_stage(.., MergeGate::Enforce)` on the index-only fixture, with a work dir
  that holds no `stages/` directory (`mod.rs:172` then skips `verify_completed_tip`), returns
  `MergeResult::Success`; the target tip has two parents; the tip's `INDEX.md` equals
  `generate_index` over its knowledge files; the main checkout is clean after the
  fast-forward.
- Daemon admission, in `spawn_loop_tests.rs` with its existing fixtures: a stage awaiting
  merge whose branch conflicts with the target only in the knowledge `INDEX.md` goes through
  `spawn_resolver_if_due`; it returns false, no merge session record and no resolver signal
  exist afterwards, `merge-resolver-attempts/<stage>.count` is absent, the target tip has two
  parents and the stage is merged.

Run `cargo test --manifest-path loom/Cargo.toml --lib git::merge::`.

## Report

Files changed, the test command and its result, the output of
`loom map --impact merge_tree_resolving_index` (it must list `merge_and_advance` and
`clean_merge_settled`; the graph sees tracked files only, so ask the main agent to `git add`
the new files first, or report that you could not run it), and any caller you found that this
brief does not name.
