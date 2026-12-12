# Brief: pin-routing

Stage `host-git-routing` of `doc/plans/PLAN-loom-priority-fixes.md`. Read the stage prose first: `doc/plans/briefs/loom-priority-fixes/host-git-routing/stage.md`, sections "Design" and INVARIANTS. Every host-side git command must take its repository, ref store and configuration from the main repository's records, never from anything a session can write (a stage worktree's `.git` file, `R/.git/commondir`, a replaced `R/.git`). You write the worktree side: the filesystem route, the route-aware `WorktreeGit::discovered`, the in-place pin for the operator checkout, and two spawn helpers the runner uses.

## Rules (quoted; you open no skill and no CLAUDE.md)

- Write complete code: no stubs, no placeholder bodies, no TODO markers, no unused items.
- Production files stay under 400 lines, functions under 50 lines. `pinned.rs` is 369 lines: it may grow by at most 25 lines, so new code goes into `pinned_in_place.rs`.
- Comment only non-obvious constraints. No attribution, no personal data, repository-relative paths only.
- No git commands, nothing under `.loom/`, no dependency changes. Finish inside 1500 seconds.
- Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`. Run no tests that build git fixtures (you may run none). Rows 1-6 of this stage compile only together: a compile error that names only a symbol pinned below as written by a sibling row is expected; do not edit the sibling's files to silence it, list it in your report.

## Files you own (write)

- `loom/src/git/worktree/mod.rs`
- `loom/src/git/worktree/routing.rs` (new)
- `loom/src/git/worktree/pinned.rs`
- `loom/src/git/worktree/pinned_in_place.rs` (new)

## Read-only

`loom/src/git/worktree/{main_identity,pinned_registry,pinned_settings,config_worktree}.rs` and `scratch_admin*.rs` (their rules do not change), `loom/src/git/runner/planted_links.rs`, `loom/src/fs/work_dir.rs`. Sibling rows write `git/runner*` (including `runner/defaults.rs`), `user_git.rs`, `pinned_settings.rs`, `config_worktree.rs`. Tests (`routing_tests.rs`, `pinned_tests.rs`) belong to a later Claude row: do not write tests and do not add `mod routing_tests;`.

## Interfaces pinned

You provide (exact signatures):

- `pub(crate) enum HostRoute { Worktree { repo_root: PathBuf, top: PathBuf }, Main { repo_root: PathBuf }, Unmanaged }` and `pub(crate) fn host_route(dir: &Path) -> Result<HostRoute>`; `mod.rs` declares `mod routing;` and `pub(crate) use routing::{host_route, HostRoute};`.
- `WorktreeGit::discovered(dir: &Path) -> Self` (signature unchanged, now routed); `pub(crate) fn pinned_main_in_place(repo_root: &Path) -> Result<Self>`; `git_dir_path()` returns the real administrative directory in pinned and in-place modes, `None` when discovered.
- `pub(crate) fn run_with_env_within(&self, args: &[&str], env: &[(&str, &OsStr)], timeout: Duration) -> Result<Output>`: inherits the process environment like `run_git_with_env_within` does; the pin variables win over `env`.
- `pub(crate) fn with_spawn_env<T>(&self, args: &[&str], run: impl FnOnce(&[&str], &[(OsString, OsString)]) -> Result<T>) -> Result<T>`: the closure gets the argv (identity arguments included, exactly what `with_pin` builds) and the pin environment; the scratch directory lives until the closure returns and is then published. Discovered mode: the closure gets `args` and an empty slice.
- `pub(crate) struct HeldSpawn { pub(crate) argv: Vec<String>, pub(crate) env: Vec<(OsString, OsString)> /* plus a private guard keeping the private git directory alive until drop */ }` and `pub(crate) fn spawn_held(&self, args: &[&str]) -> Result<HeldSpawn>`: accepts only a read-only subcommand (`cat-file`; anything else is an error), publishes nothing on drop.
- Existing run methods (`run`, `run_checked`, `read_isolated`, `run_in_env_within`, `run_stream`) keep their signatures; a routing or pinning error recorded by `discovered` is returned by each of them.

You consume (written by `runner-routing` and `runner-stream`, signatures pinned): `crate::git::runner::{run_git_unrouted_with_env_within(repo_root: &Path, args: &[&str], env: &[(&str, &OsStr)], timeout: Duration) -> Result<Output>, run_git_unrouted_in_env_within(repo_root: &Path, args: &[&str], env: &[(OsString, OsString)], timeout: Duration) -> Result<Output>, run_git_unrouted_stream_with_env, git_timeout(args: &[&str]) -> Duration}`; `run_git_unrouted_stream_with_env<T: Send + 'static>(args: &[&str], root: &Path, env: &[(&str, &OsStr)], consume: impl FnOnce(Box<dyn Read + Send>) -> Result<T> + Send + 'static) -> Result<T>` lives in `runner/stream.rs` (`runner-stream`); all are `pub(in crate::git)` and re-exported from `git/runner.rs`.

## Steps

1. `routing.rs`: `host_route`, filesystem only. Calling git or any routed runner function from it would recurse. Canonicalize `dir`; for each ancestor `A`, nearest first: if `A.parent()` is named `.worktrees` and `R = A.parent().parent()` has `main_identity::main_identity_exists(&R.join(".loom/work"))`, return `Worktree { R, A }`; else if `A.join(".git")` exists (`symlink_metadata`, no follow): return `Main { A }` when `A/.loom/work` holds the identity, else `Unmanaged`. No ancestor: `Unmanaged`. A worktree whose `.git` file was deleted is still `Worktree`; a nested repository inside the checkout is `Unmanaged`.
2. `pinned.rs`: add `cwd: PathBuf` (git's working directory, the caller's `dir`) beside `work_tree` (the checkout top: the worktree root `A` or the repository root `R`; `pin_env` names `work_tree` as `GIT_WORK_TREE`, never the caller's subdirectory), plus a stored routing error. `discovered(dir)` calls `host_route`: `Worktree { R, A }` -> `Self::pinned(&R, &A)`, `Main { R }` -> `Self::pinned_main_in_place(&R)`, `Unmanaged` -> today's discovery; for the first two set `cwd = dir`; keep a routing or pinning error as a message and return it from every run method. Rewrite the doc comment of `discovered` and the module doc. Switch every git call inside this file to the `run_git_unrouted_*` functions (they replace `run_git`, `run_git_with_env`, `run_git_in_env_within`, `run_git_stream_with_env` here, lines 203-278 at HEAD); git runs in `cwd`.
3. `pinned_in_place.rs` (declare with `#[path = "pinned_in_place.rs"] mod in_place;` in `pinned.rs`, as `pinned_settings.rs` is): `pinned_main_in_place(repo_root)`: identity from `main_identity::identity_for(&canonical_root)`; a `Pin`-like record without a scratch directory. Before each command: `verify_pin`, `refuse_planted_links(common, &COMMON_WRITTEN_THROUGH)`, `refuse_ref_path_links(common, args)`, and an error naming `commondir` when `git_dir == common_dir` and `<git_dir>/commondir` exists (git's ref store reads that file whatever `GIT_COMMON_DIR` says). Environment: `GIT_DIR` = captured git dir, `GIT_COMMON_DIR` = captured common dir, `GIT_WORK_TREE` = checkout. No scratch directory: the real directory keeps the operator's `index.lock` and an `includeIf "gitdir:"` working, which `git/merge/fast_forward.rs` requires. Keep the identity arguments and `NO_NEW_BRANCH_REFLOG` rules of `with_pin` where they apply to the operator checkout (copy the order of checks of `with_pin` and `verify_pin`).
4. The three helpers `run_with_env_within`, `with_spawn_env`, `spawn_held`, for all three modes (pinned with scratch, in-place, discovered). `spawn_held` uses `ScratchAdmin::prepare` the way `with_pin` does and keeps it in `HeldSpawn`; it never publishes.

## Traps

- Recursion: nothing `host_route`, `pinned*`, `identity_for` or `verify_pin` calls may reach a routed runner entry; only the `run_git_unrouted_*` functions.
- A caller in a sandboxed session reaches this code too (`loom map`, `loom stage commit`): keep the `NoPrivateDirectory` fallback in `with_pin` as it is.
- `git worktree add|remove|prune|repair` run on the main checkout now carry `GIT_DIR`, `GIT_COMMON_DIR`, `GIT_WORK_TREE`. If `GIT_WORK_TREE` changes their behaviour, export only `GIT_DIR` and `GIT_COMMON_DIR` for the `worktree` subcommand and say so in the report.
- Do not reuse `WorkDir::new(dir)` to find the repository: it reads a worktree's `.loom/work` link and walks past a nested `.git`.
- `cargo test` may place `TMPDIR` inside a checkout: a repository there is nested, hence `Unmanaged`.

## Report

Files changed; compile result (name every error that only a sibling's pinned symbol caused); any decision the brief left open and what you chose; anything unresolved.
