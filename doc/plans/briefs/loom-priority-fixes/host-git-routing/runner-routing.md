# Brief: runner-routing

Stage `host-git-routing` of `doc/plans/PLAN-loom-priority-fixes.md`. Read `doc/plans/briefs/loom-priority-fixes/host-git-routing/stage.md` (Design, INVARIANTS) first. You make every public runner entry except the stream and cat-file ones route through `WorktreeGit::discovered(repo_root)`, so the 176 production `run_git*` call lines and the 39 `WorktreeGit::discovered` sites need no edit. The spawning core stays reachable, unrouted, under new names for the files that build the pin. Sibling `runner-stream` writes `runner/stream.rs` and `runner/cat_file.rs`.

## Rules (quoted; you open no skill and no CLAUDE.md)

- Write complete code: no stubs, no placeholder bodies, no TODO markers, no unused items.
- Production files stay under 400 lines, functions under 50 lines. `runner.rs` is 332 lines: put anything that is not routing glue into a new file only if a function would pass 50 lines.
- Comment only non-obvious constraints. No attribution, no personal data, repository-relative paths only.
- No git commands, nothing under `.loom/`, no dependency changes. Finish inside 1500 seconds.
- Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`. Run no tests that build git fixtures. Rows 1-6 compile only together: an error that names only a symbol pinned below as written by a sibling row is expected; do not edit sibling files to silence it, list it in your report.

## Files you own (write)

`loom/src/git/runner.rs`, `loom/src/git/runner/pinned.rs`.

## Read-only

`loom/src/git/runner/planted_links.rs`, tests under `loom/src/git/runner/` (a later row owns them). Siblings write `runner/stream.rs`, `runner/cat_file.rs`, `runner/defaults.rs`, `runner/global_option_tests.rs`, `runner/host_git_guard_tests.rs`, `git/worktree/{mod,routing,pinned,pinned_in_place,pinned_settings,config_worktree}.rs`.

## Interfaces pinned

You provide (all `pub(in crate::git)`, re-exported from `git/runner.rs`):

- `run_git_unrouted_with_env_within(repo_root: &Path, args: &[&str], env: &[(&str, &OsStr)], timeout: Duration) -> Result<Output>` and `run_git_unrouted_in_env_within(repo_root: &Path, args: &[&str], env: &[(OsString, OsString)], timeout: Duration) -> Result<Output>`: today's bodies of `run_git_with_env_within` and `run_git_in_env_within`, no routing.
- `pub(super) fn never_routed(args: &[&str]) -> bool` (true for no subcommand, `clone`, `init`), used by `runner-stream`; and the re-export, as `pub(in crate::git)`, of `run_git_unrouted_stream_with_env` (written by `runner-stream` in `runner/stream.rs`, signature `<T: Send + 'static>(args: &[&str], root: &Path, env: &[(&str, &OsStr)], consume: impl FnOnce(Box<dyn Read + Send>) -> Result<T> + Send + 'static) -> Result<T>`).
- `git_timeout(args: &[&str]) -> Duration` becomes `pub(in crate::git)`.
- Public entries keep their signatures: `run_git`, `run_git_checked`, `run_git_checked_bytes`, `run_git_bool`, `run_git_with_env`, `run_git_with_env_within`, `run_git_in_env_within`, `run_git_pinned`, `run_git_pinned_within`, `run_git_pinned_checked` (`run_git_stream_with_env` and `CatFileBatch::start` belong to `runner-stream`, which keeps their signatures).
- `runner.rs` declares `mod defaults;` and `#[cfg(test)] mod host_git_guard_tests;`.

You consume (written by `pin-routing`): `crate::git::worktree::WorktreeGit::{discovered(dir) -> WorktreeGit, run_with_env_within(&self, args, env: &[(&str, &OsStr)], timeout) -> Result<Output>, run_in_env_within(&self, args, env: &[(OsString, OsString)], timeout) -> Result<Output>, with_spawn_env<T>(&self, args: &[&str], run: impl FnOnce(&[&str], &[(OsString, OsString)]) -> Result<T>) -> Result<T>}`. From `defaults.rs` (written by `runner-defaults`): `NO_PROGRAM_ARGS`, `harden_env(&mut Command)`, `without_external_diff(args) -> Vec<&str>`.

## Steps

1. `runner.rs`: rename the spawning bodies to the two `run_git_unrouted_*` functions. `global_args` places `defaults::NO_PROGRAM_ARGS` after `NO_MAINTENANCE_ARGS` and applies `defaults::without_external_diff` next to `without_gitlink_recursion`; `harden` calls `defaults::harden_env(command)` before the caller's environment is applied. Update the `global_args` doc comment.
2. Routed entries (`never_routed` is declared `pub(super)` in `runner.rs`): `run_git_with_env_within(repo_root, args, env, timeout)` and `run_git_in_env_within(repo_root, args, env, timeout)` become: if `never_routed(args)` call the unrouted function, else `WorktreeGit::discovered(repo_root)` then `run_with_env_within` / `run_in_env_within`. `never_routed(args)` is true when `subcommand(args)` is `None` (`--version`) or `Some("clone")` or `Some("init")`: with `GIT_DIR` exported git would create the new repository inside the pinned one (`stage_cache/base_checkout.rs` runs `clone --shared` from a scratch directory that can sit under the checkout). Every other public entry already funnels through these two; check `run_git_checked_bytes`, `run_git_bool`.
3. `pinned.rs` (`run_git_pinned_within`, which drops repository-selection variables and reads a stdin file): unless `never_routed`, call `WorktreeGit::discovered(repo_root).with_spawn_env(args, |argv, env| ...)` and build the command with `git_command`, adding the pin environment after the redirect variables are removed.

## Traps

- Recursion: the pinned modes in `WorktreeGit` call the `run_git_unrouted_*` names, never the public entries. If you see a public entry called from `git/worktree/pinned*.rs` or `config_worktree.rs`, that is a sibling's file: report it.
- `git --version` and `clone` / `init` must stay unrouted even when `repo_root` is inside a managed checkout.
- `GIT_TERMINAL_PROMPT`, editor and pager variables come from `defaults::harden_env`; do not set them here.
- Existing tests in `git/runner/tests.rs`, `commit_graph_tests.rs` pin the call shapes; do not edit them (a later row does).

## Report

Files changed; compile result (name sibling-only errors); every public entry you own and how it routes (one line each); anything unresolved.
