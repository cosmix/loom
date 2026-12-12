# Brief: runner-defaults

Stage `host-git-routing` of `doc/plans/PLAN-loom-priority-fixes.md`. Read `doc/plans/briefs/loom-priority-fixes/host-git-routing/stage.md` (Design, "Runner defaults", key inventory) first. Every git command loom runs gets defaults that neutralise each program key that has an override, so a rewritten `R/.git/config` cannot run a program for loom's git.

## Rules (quoted; you open no skill and no CLAUDE.md)

- Write complete code: no stubs, no TODO markers, no unused items. Functions under 50 lines, files under 400.
- Comment only non-obvious constraints. No attribution, no personal data.
- No git commands, nothing under `.loom/`, no dependency changes. Finish inside 1500 seconds.
- Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`. Run no tests that build git fixtures. Pure string tests that need no repository are allowed (`cargo test --manifest-path loom/Cargo.toml --lib -- git::runner::defaults`). Rows 1-6 compile only together; a compile error naming only a symbol a sibling row writes is expected, list it in your report.

## Files you own (write)

- `loom/src/git/runner/defaults.rs` (new)
- `loom/src/git/runner/global_option_tests.rs` (update the expected prefix only)

## Read-only

`loom/src/git/runner.rs` (the sibling `runner-routing` declares `mod defaults;` and calls your three items; `NO_HOOKS_ARGS`, `NO_COMMIT_GRAPH_ARGS`, `NO_MAINTENANCE_ARGS`, `without_gitlink_recursion`, `harden`, `global_args` live there).

## Interfaces pinned

- `pub(super) const NO_PROGRAM_ARGS: [&str; 10] = ["-c", "credential.helper=", "-c", "protocol.allow=never", "-c", "protocol.file.allow=always", "-c", "log.showSignature=false", "-c", "core.pager=cat"];` with a doc comment naming what each closes: `credential.helper` (no credential program), `protocol.allow=never` (no transport runs; loom runs no network git) with `protocol.file.allow=always` (the local-path file protocol `stage_cache` clones use), `log.showSignature` (no `gpg.program` run on `git log`), `core.pager` (no pager program).
- `pub(super) fn harden_env(command: &mut std::process::Command)`: `.env("GIT_EDITOR", "true")`, `GIT_SEQUENCE_EDITOR=true`, `GIT_TERMINAL_PROMPT=0`, `GIT_PAGER=cat`; the caller's environment, applied after it by `runner.rs`, may still override them.
- `pub(super) fn without_external_diff<'a>(args: &[&'a str]) -> Vec<&'a str>`: inserts `--no-ext-diff` and `--no-textconv` immediately after the subcommand of `diff`, `log` and `show`, before any `--` separator and before pathspecs; any other subcommand returns `args` unchanged. Find the subcommand with `super::subcommand_index` (see `without_gitlink_recursion` in `runner.rs`, the same splice; copy its handling of global options such as `-c x=y` and `-C dir` before the subcommand).

## Steps

1. Write `defaults.rs` with the three items and unit tests that need no repository: the splice for `["diff", "--name-only"]`, `["-c", "a=b", "log", "-p", "--", "f"]` (inserted before `--`), `["show", "HEAD"]`, `["status"]` (unchanged), `["diff"]` with a leading `--no-optional-locks`, `["--version"]` (unchanged); `harden_env` sets the four variables (read back with `Command::get_envs`).
2. `global_option_tests.rs`: the expected global prefix includes `NO_PROGRAM_ARGS` after the three existing groups; update only what the new prefix changes.

## Traps

- `--no-ext-diff` and `--no-textconv` are options of the subcommand, not git-level options: placing them before the subcommand makes git fail.
- A pathspec literally named `--no-textconv` after `--` must stay a pathspec: insert before `--`, never after.
- Content filters (`filter.<d>.clean|smudge|process`) are deliberately NOT overridden: overriding them makes every worktree-to-index comparison read a `git-lfs` or `git-crypt` project as modified.

## Report

Files changed; compile result; the exact argv your splice produces for the six cases; anything unresolved.
