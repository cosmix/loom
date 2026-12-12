# Brief: unrouted-callers

Stage `host-git-routing` of `doc/plans/PLAN-loom-priority-fixes.md`. Four files whose git calls must name their route, plus the source-scanning test that fails when someone adds a git call that bypasses the runner's routing. Every edit and decision is settled below; change nothing else.

## Rules (quoted; you open no skill and no CLAUDE.md)

- Write complete code: no stubs, no TODO markers, no unused imports. Functions under 50 lines (test functions included). Rust 2021, `anyhow` and the `regex` crate are already dependencies; add none.
- No attribution, no personal data. No git commands, nothing under `.loom/`, no dependency changes. Finish inside 1500 seconds.
- Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`. Run no tests that build git fixtures; the pure parser tests below are fine (`cargo test --manifest-path loom/Cargo.toml --lib -- git::worktree::checks`). Rows 1-6 compile only together: an error naming only a symbol a sibling row writes (`run_git_unrouted_*`) is expected; list it.

## Files you own (write)

`loom/src/git/worktree/checks.rs`, `loom/src/commands/knowledge/annotate.rs`, `loom/src/git/worktree/pinned_settings.rs`, `loom/src/git/worktree/config_worktree.rs`, `loom/src/git/runner/host_git_guard_tests.rs` (new; sibling `runner-routing` adds `#[cfg(test)] mod host_git_guard_tests;` to `loom/src/git/runner.rs`, you do not edit that file).

## Read-only

`loom/tests/integration/binary_spawn_guard.rs` (the pattern: needles built from string parts so the guard never matches itself, a sanctioned list with a reason per entry, a recursive file walk); `loom/tests/test_git_guard_contracts.rs` (`src_path_is_test`, `inline_test_module_start`: copy their test-file rule, an integration test cannot be imported).

## Interfaces pinned

- `check_git_available() -> Result<()>` and `check_worktree_support() -> Result<()>` keep signatures and messages: `Git is not installed or not in PATH`, `Git is not working properly`, `Git worktree feature not supported. Requires git 2.15+`.
- Written by `runner-routing` (and `runner-stream` for the stream entry): `crate::git::runner::{run_git_unrouted_with_env_within(repo_root: &Path, args: &[&str], env: &[(&str, &OsStr)], timeout: Duration) -> Result<Output>, run_git_unrouted_in_env_within(repo_root: &Path, args: &[&str], env: &[(OsString, OsString)], timeout: Duration) -> Result<Output>}`, both `pub(in crate::git)`; `git_timeout(args) -> Duration` also `pub(in crate::git)`.

## Steps

1. `checks.rs`: `check_git_available` runs `crate::git::runner::run_git(&["--version"], &std::env::temp_dir())`; an `Err` maps to `Git is not installed or not in PATH`, a non-zero exit to `Git is not working properly`. `check_worktree_support` calls `check_git_available`, then runs the same command again, parses `git version X.Y[.Z...]` from stdout (X and Y as integers) and bails with the existing message when below 2.15 or unparseable. Reason: a routed `git worktree list` in a temp directory that is no repository fails. Extract a pure `fn supports_worktrees(version_line: &str) -> bool` and test: `git version 2.15.0` true, `git version 2.14.9` false, `git version 2.39.3 (Apple Git-146)` true, `git version 3.0.1` true, `garbage` false. Drop the `Command` and `NO_HOOKS_ARGS` imports if unused.
2. `annotate.rs` (the function with the raw `Command::new("git")` near line 125): replace it with `crate::git::runner::run_git(&["rev-parse", "--verify", "--end-of-options", &format!("{revision}^{{commit}}")], project_root)` using the same rev expression as the old command; keep the success check and the messages `Failed to run git rev-parse` and `Git revision '{revision}' does not resolve to a commit`. Remove unused imports.
3. `pinned_settings.rs` (lines 25, 75, 83 at HEAD): the two calls `run_git_with_env(args, self.pin_env, self.work_tree)` and `run_git_in_env_within(self.work_tree, args, &vars, GIT_READ_TIMEOUT)` become `run_git_unrouted_with_env_within(self.work_tree, args, self.pin_env, git_timeout(args))` and `run_git_unrouted_in_env_within(...)` with the same arguments; update the import line. These reads build the identity arguments of a pin and must not route (they would recurse).
4. `config_worktree.rs` (line 24 and 255): `run_git_with_env(args, &[("GIT_DIR", OsStr::new(NO_REPOSITORY))], repo_root)` becomes `run_git_unrouted_with_env_within(repo_root, args, &[("GIT_DIR", OsStr::new(NO_REPOSITORY))], git_timeout(args))`; it exports its own `GIT_DIR`, so routing would add a second one.
5. `host_git_guard_tests.rs` (guard). Paths from `env!("CARGO_MANIFEST_DIR")` (the `loom/` directory). Four `#[test]` functions (once the sibling rows have returned you may run `cargo test --manifest-path loom/Cargo.toml --lib -- git::runner::host_git_guard_tests`; if it fails only because a sibling file lacks a change, report it):

   - `raw_git_commands_only_in_the_runner`: walk `src/**/*.rs`. Production text of a file: skip the file when its relative path has a component named `tests`, a file name `tests.rs`, ending `_tests.rs`, or starting `tests_`, or when it is this file; otherwise drop the lines from the first `#[cfg(test)]` whose next non-blank line opens an inline `mod name {` to the end of the file. Strip all whitespace from the remaining text and look for the needle `Command::new("git")`, built as `["Command::new(", "\"git\")"].concat()`. Allowed files with reasons: `git/runner.rs` ("the runner's spawning core"), `git/user_git.rs` ("the operator's own git with hooks, pinned in place by host_route"). Fail listing every other `path:line`.
   - `unrouted_core_only_in_pinning_code`: same walk; the needle `run_git_unrouted` (built from parts) may appear only in `git/runner.rs`, `git/runner/stream.rs`, `git/worktree/pinned.rs`, `git/worktree/pinned_settings.rs`, `git/worktree/config_worktree.rs`; reason for all: "builds or verifies the pin itself, so routing would recurse". The needle may also appear in `git/worktree/pinned_in_place.rs`: allowed, same reason.
   - `shell_hooks_run_no_git_outside_git_side_hooks`: every `*.sh` directly in `../loom-hooks/` (not `tests/`); per line skip it when its first non-blank character is `#`; remove text between matching single quotes and between matching double quotes on that line; then a match of the regex `(^|[;&|(]|\$\(|` followed by a backtick `)\s*git\s+[-a-z]` is a git invocation (build the pattern string from parts so it is readable). Allowed files: `git-reference-transaction-hook.sh` and `git-pre-commit-hook.sh`, reason "git-side hook: runs inside the git process that invoked it, the operator's or a sandboxed session's, never loom's host process". Fail listing file and line. This test passes only after the earlier stage `dead-hooks-removal` deleted `commit-guard.sh`; that stage is merged before this one.
   - `regex_ignores_a_bare_git_word`: the line shape `[[ "$x" == git ]]` of `_worktree_policy.sh` (no subcommand follows) is not a match after quote stripping; a line `status=$(git status --porcelain)` is.

## Traps

- Do not change the argument order of `run_git(args, dir)`: arguments first.
- `check_git_available` runs at startup before any repository exists: `std::env::temp_dir()` is a plain directory, `Unmanaged`.
- Guard: Build every needle from parts, or the file matches itself (it is also skipped by name).
- Guard: A needle inside a comment of a production file still counts as text: keep the scan simple, no comment parsing.
- Guard: Each allowlist entry is a `(path, reason)` pair; a stale entry (a file that no longer contains the needle) does not fail the test.

## Report

Files changed; compile result; any production file the guard flags that is not in its lists (path, line) and what it runs; anything unresolved.
