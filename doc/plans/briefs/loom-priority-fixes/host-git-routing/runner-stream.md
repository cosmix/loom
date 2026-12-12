# Brief: runner-stream

Stage `host-git-routing` of `doc/plans/PLAN-loom-priority-fixes.md`. Read `doc/plans/briefs/loom-priority-fixes/host-git-routing/stage.md` (Design, INVARIANTS) first. You make the streaming entry route through `WorktreeGit::discovered(root)` and give `CatFileBatch` its `HeldSpawn` lifetime. Sibling `runner-routing` writes `runner.rs` and `runner/pinned.rs` (the unrouted core and the other routed entries).

## Rules (quoted; you open no skill and no CLAUDE.md)

- Write complete code: no stubs, no placeholder bodies, no TODO markers, no unused items.
- Production files stay under 400 lines, functions under 50 lines.
- Comment only non-obvious constraints. No attribution, no personal data, repository-relative paths only.
- No git commands, nothing under `.loom/`, no dependency changes. Finish inside 1500 seconds.
- Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`. Run no tests that build git fixtures. Rows 1-6 compile only together: an error that names only a symbol pinned below as written by a sibling row is expected; do not edit sibling files to silence it, list it in your report.

## Files you own (write)

`loom/src/git/runner/stream.rs`, `loom/src/git/runner/cat_file.rs`.

## Read-only

`loom/src/git/runner/planted_links.rs`, tests under `loom/src/git/runner/` (a later row owns them). Siblings write `runner.rs`, `runner/pinned.rs`, `runner/defaults.rs`, `runner/global_option_tests.rs`, `runner/host_git_guard_tests.rs`, `git/worktree/{mod,routing,pinned,pinned_in_place,pinned_settings,config_worktree}.rs`.

## Interfaces pinned

You provide (`pub(in crate::git)`, re-exported from `git/runner.rs` by `runner-routing`):

- In `stream.rs`: `run_git_unrouted_stream_with_env<T: Send + 'static>(args: &[&str], root: &Path, env: &[(&str, &OsStr)], consume: impl FnOnce(Box<dyn Read + Send>) -> Result<T> + Send + 'static) -> Result<T>` (today's body of `run_git_stream_with_env`).
- Public entries keep their signatures: `run_git_stream_with_env`, `CatFileBatch::start`.

You consume (written by `pin-routing`): `crate::git::worktree::WorktreeGit::{discovered(dir) -> WorktreeGit, run_stream(...), spawn_held(&self, args: &[&str]) -> Result<HeldSpawn>}` and `HeldSpawn { argv: Vec<String>, env: Vec<(OsString, OsString)> }`. From `runner.rs` (written by `runner-routing`): `pub(super) fn never_routed(args: &[&str]) -> bool` (true for no subcommand, `clone`, `init`) and `git_timeout`.

## Steps

1. `stream.rs`: the old body of `run_git_stream_with_env` becomes `run_git_unrouted_stream_with_env`; `run_git_stream_with_env` routes through `WorktreeGit::discovered(root).run_stream(...)` unless `never_routed(args)`.
2. `cat_file.rs` `CatFileBatch::start`: call `spawn_held(&["cat-file", "--batch"])` on `WorktreeGit::discovered(root)`, build the command from `HeldSpawn { argv, env }`, and store the `HeldSpawn` in the struct (declared after `_process`, so the process is retired before the private directory is dropped). `refuse_links_in_discovered_git_dir` still runs for a discovered (unmanaged) route.

## Traps

- Recursion: the pinned modes in `WorktreeGit` call the `run_git_unrouted_*` names, never the public entries. If you see a public entry called from `git/worktree/pinned*.rs` or `config_worktree.rs`, that is a sibling's file: report it.
- `clone` / `init` must stay unrouted even when `root` is inside a managed checkout.
- Existing tests in `git/runner/tests.rs`, `cat_file_tests.rs` pin the call shapes; do not edit them (a later row does).

## Report

Files changed; compile result (name sibling-only errors); both entries and how they route (one line each); anything unresolved.
