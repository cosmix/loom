# Brief: tmux-spawn

Stage `tmux-and-hook-preflight` of `doc/plans/PLAN-loom-priority-fixes.md`; design in `stage.md` beside this file. You are a Codex worker: one concern, finish inside 1500 s. Siblings `preflight-core` and `dry-run-bind` own other files.

## Rules you must follow (Codex opens no CLAUDE.md)

- No `git`, no `.loom/` path, no `loom memory` or `loom knowledge` writes.
- Production files stay under 400 lines (`mod.rs` is 378: moving code out is the point), functions under 50 lines.
- No placeholders or stub bodies; no backwards-compatibility shims; no new dependency; no personal data or machine paths.
- `///` and `//!` lines are checked with `RUSTDOCFLAGS="-D warnings"`: intra-doc links must resolve.
- Run no tmux server and no whole-suite test; compile and format only (commands below). The Claude worker runs the tests.

## Problem

`evaluate_new_session` (`loom/src/orchestrator/terminal/tmux/mod.rs`) fails a spawn on any stderr from `tmux new-session`, even with exit 0, because one tmux version can fail to create its socket and still exit 0 (`error creating <path> (Operation not permitted)`). A harmless `~/.tmux.conf` warning therefore fails every stage. The `has-session` probe that follows in `spawn_in_tmux` already tells the cases apart. New rule: a spawn succeeds if and only if `new-session` exits 0 and `has-session -t <session>` on the same `-L <socket>` exits 0. Stderr is logged, and carried into the error only when the probe fails.

## Files you own (write)

- `loom/src/orchestrator/terminal/tmux/mod.rs`
- `loom/src/orchestrator/terminal/tmux/spawn_check.rs` (new)
- `loom/src/orchestrator/terminal/tmux/backend.rs` (the `spawn` doc comment only)
- `loom/src/orchestrator/terminal/tmux/tests.rs`
- `loom/src/orchestrator/terminal/tmux/tests_confirm.rs` (new)
- `loom/src/commands/attach/overview.rs`

## Read-only

- `loom/tests/tmux_new_session_contracts.rs` (frozen contract, never edit).
- `loom/src/orchestrator/terminal/tmux/backend_tests.rs`, `tests_spawn.rs`, `loom/src/orchestrator/core/merge_handler/resolver_stop_tests.rs`: they read the error prefixes.
- `loom/src/orchestrator/terminal/tmux/viewer.rs` and `reconcile.rs` mention `evaluate_new_session` in doc text; the re-export keeps the intra-doc link in `viewer.rs` resolving. Do not edit them.

## Interfaces pinned

```rust
// spawn_check.rs; mod.rs re-exports: pub(crate) use spawn_check::{confirm_session, evaluate_new_session};
pub(crate) fn evaluate_new_session(socket: &str, status_success: bool, stderr: &str) -> anyhow::Result<()>;
pub(crate) fn confirm_session(
    program: &std::ffi::OsStr,
    socket: &str,
    session_name: &str,
    status_success: bool,
    stderr: &str,
) -> anyhow::Result<()>;
```

- `evaluate_new_session` fails only when `!status_success`, with exactly `tmux new-session failed for socket '{socket}': {stderr}`. Exit 0 is `Ok` whatever `stderr` holds.
- `confirm_session` calls `evaluate_new_session`, then runs `-L <socket> has-session -t <session_name>` built with `tmux_control_command_at(program, &[...])` (already in `mod.rs`) through `crate::process::run_bounded_output` with `TMUX_PROBE_TIMEOUT` and operation text `tmux has-session (<socket>)`. Probe exit non-zero: `anyhow::bail!("tmux has-session failed for '{session_name}' on socket '{socket}': {probe_stderr}")`, with ` (new-session said: {stderr})` appended when the trimmed `new-session` stderr is not empty. Probe exit 0 with non-empty `new-session` stderr: one `tracing::warn!` naming the socket and the text, then `Ok(())`. A probe that cannot run or times out is an error with the existing `Failed to probe tmux session ...` context.
- `spawn_in_tmux(socket, session_name, cwd, command)` keeps its signature and calls `confirm_session(std::ffi::OsStr::new("tmux"), socket, session_name, output.status.success(), &stderr)?` where it ran `evaluate_new_session` plus the inline probe; the best-effort `PRESENTATION_OPTIONS` loop stays after it.
- `commands/attach/overview.rs::verify_viewer_session` calls `confirm_session` with `OsStr::new("tmux")`, `viewer_socket`, `OVERVIEW_SESSION` and the `new-session` output; its own `Command::new("tmux")` probe is deleted and its doc comment says exit status plus the `has-session` probe decide.

## Steps

1. Create `spawn_check.rs` with the two functions and doc comments; move `evaluate_new_session` and its doc out of `mod.rs`; add `mod spawn_check;`, the re-export and `#[cfg(test)] mod tests_confirm;`; update `spawn_in_tmux` and its "Success detection" doc (two conditions: `new-session` exits 0 and `has-session` exits 0). Acceptance: `cargo check --lib` clean.
2. Edit `overview.rs::verify_viewer_session` as pinned.
3. `backend.rs`: the `spawn` doc says `evaluate_new_session` rejects an exit-0 spawn whose stderr carried a `~/.tmux.conf` warning; rewrite to the new rule. The abort closure and every abort path stay untouched.
4. Tests. `tests.rs`: rename `new_session_succeeds_only_on_clean_exit_and_empty_stderr` to `new_session_exit_zero_is_ok_whatever_stderr_holds` and add a case with stderr text; delete `new_session_exit_zero_with_stderr_is_a_failure`; keep `new_session_nonzero_exit_is_a_failure`. `tests_confirm.rs`: write a stub `tmux` shell script into a `tempfile::TempDir` (mode 0755 through `PermissionsExt::from_mode`), pass its path as `program`, no PATH change and no `#[serial]`. Cases: exit 0 plus config warning plus `has-session` exit 0 gives `Ok`; exit 0 plus `error creating <path> (Operation not permitted)` plus `has-session` exit 1 gives `Err` whose text holds `Operation not permitted` and `has-session failed`; non-zero exit gives `Err` before any probe (the stub appends its arguments to a file and the test asserts `has-session` was not called). Write them; you cannot run them.
5. Another caller exists: `loom/src/plan_session/launch.rs` calls `spawn_in_tmux`; it needs no edit. `plan_session/tmux_io.rs::check` is a different path: do not touch it.

## Patterns

- `tests_spawn.rs::ClaudeOnPathGuard` for writing an executable stub. Do not copy its `set_var("PATH")`.
- `mod.rs::run_tmux_control` for the control command setup (stage environment, `TERM=dumb`).

## Traps

- Error prefixes `tmux new-session failed for socket` and `tmux has-session failed for` are read by `backend_tests.rs`, `resolver_stop_tests.rs` and `tests_spawn.rs::assert_abort_cleanup` (`message.contains(socket)`): keep them byte-identical.
- Any post-start failure must still abort the server; `TmuxBackend::spawn` already does. Leave it.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
rustfmt --edition 2021 --check loom/src/orchestrator/terminal/tmux/mod.rs loom/src/orchestrator/terminal/tmux/spawn_check.rs loom/src/orchestrator/terminal/tmux/backend.rs loom/src/orchestrator/terminal/tmux/tests.rs loom/src/orchestrator/terminal/tmux/tests_confirm.rs loom/src/commands/attach/overview.rs
```

## Report

Files changed; check results; surprises; anything unresolved.
