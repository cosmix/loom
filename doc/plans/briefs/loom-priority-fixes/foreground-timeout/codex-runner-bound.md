# Brief: codex-runner-bound

Stage `foreground-timeout` of `doc/plans/PLAN-loom-priority-fixes.md`. You bound the Codex runner thread: `run_attempts` in `loom/src/pressure/codex_run.rs` blocks in `child.wait()` today. You are a Codex unit (gpt-6.2-astra, effort xhigh, algorithmically hard: process-group kill ordering and retry semantics).

Rules you must follow (you open no skills and no CLAUDE.md): no git commands, no `.loom/` paths, no new dependencies, no placeholders or stubs, production files at most 400 lines (`codex_run.rs` has 380 now: the new logic goes in `idle.rs`, and the net growth of `codex_run.rs` must stay under 15 lines) and functions at most 50 lines, doc comments must pass `RUSTDOCFLAGS="-D warnings" cargo doc` (backtick placeholders), no comments that mention an AI, no personal data or absolute paths. Do not run the whole test suite. Finish inside 3000 seconds.

## Files you own (write)

`loom/src/pressure/codex_run.rs`, `loom/src/pressure/codex_run/idle.rs` (new), `loom/src/pressure/codex_run/idle/tests.rs` (new; declared from `idle.rs` with `#[cfg(test)] mod tests;`).

## Read-only

`loom/src/claude/idle.rs` and `loom/src/pressure/models.rs` (written beside you; the lib compiles once those workers return, so write first and run the checks after; a compile error in their files is theirs), `loom/src/pressure/codex_run/{retirement.rs,tests.rs,log_file.rs}`, `loom/src/commands/pressure/**`, `loom/src/plan_server/pressure/codex.rs` (all callers of `spawn_codex_with_fallback` and `CodexRun::join`; none changes), `loom/src/process/owned.rs`, and the frozen contract file `loom/tests/foreground_timeout_contracts.rs` (read it first).

## Interfaces pinned

```rust
// Written by other workers
// loom/src/claude/idle.rs
pub(crate) struct IdleClock; // new(limit, now), progress(&mut, now), expired(&, now) -> bool, idle(&, now) -> Duration
pub(crate) struct MtimeWatch; // new(), advanced(&mut self, Option<SystemTime>) -> bool
pub(crate) fn newest_mtime<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Option<SystemTime>;
pub(crate) struct StepStalled { pub(crate) step: String, pub(crate) idle: Duration } // Error + Display
// loom/src/pressure/models.rs
pub fn step_timeout_for(root: &Path) -> Duration;

// Yours. NO existing public signature changes.
// loom/src/pressure/codex_run/idle.rs
pub(super) enum Attempt { Exited(ExitStatus), Stalled }
pub(super) fn wait_attempt(child: &mut Child, log_path: &Path, limit: Duration) -> io::Result<Attempt>;
// loom/src/pressure/codex_run.rs (private/unchanged public surface)
// CodexJob gains `idle_limit: Duration`; start_run computes it with step_timeout_for(repo_root).
// spawn_codex_with_fallback, CodexRetirement::spawn_with_fallback and CodexOutcome are UNCHANGED.
```

## Steps

1. `idle.rs`: `wait_attempt` loops: `child.try_wait()` every 200 ms (a child that exited in the tick the bound would expire is `Exited`: check `try_wait` first); every 2 s feed `MtimeWatch::advanced(newest_mtime([log_path]))` into `IdleClock::progress(Instant::now())`; the log counts as progress when it grows or is re-created. When `clock.expired(now)` after the `try_wait` check: call `crate::process::kill_group` (read `loom/src/process/owned.rs` for its exact signature and how it signals the child's group) WHILE the leader is still unreaped, so the group id cannot be recycled, then `child.wait()` to reap, and return `Attempt::Stalled`. Keep it under 50 lines per function.
2. `codex_run.rs`: add `mod idle;`, add `idle_limit: Duration` to `CodexJob`, set it in `start_run` from `crate::pressure::models::step_timeout_for(repo_root)` (read once per run; both `spawn_codex_with_fallback` and `CodexRetirement::spawn_with_fallback` go through `start_run`). In `run_attempts` replace `let status = child.wait();` with `idle::wait_attempt(&mut child, &job.log_path, job.idle_limit)`; keep `job.pid.store(0, ..)` after it. On `Attempt::Stalled` return `Err(anyhow::Error::new(StepStalled { step: "codex".to_owned(), idle: job.idle_limit }))` immediately, BEFORE the `job.unavailable_line(model)` check, so no fallback model ever starts; on `Exited(status)` continue exactly as today. `job.forget_groups()` already runs after `run_attempts` in the thread closure.
3. `idle/tests.rs` (use `sh` scripts and `tempfile`; each test under 15 s; spawn the child in its own process group as `spawn_codex_background` does, or call it): (a) a child that appends to its log every 200 ms for 2 s with limit 1 s ends `Exited`; (b) a child that logs nothing is `Stalled` within limit + 3 s and its whole group is gone (a grandchild `sleep` recorded in a pid file; poll `kill -0` for up to 5 s); (c) a child that exits in the same tick is `Exited`; (d) end-to-end through `spawn_codex_with_fallback`: repo_root with `.loom/work/config.toml` holding `[pressure]` `step_timeout_secs = 1`, a fake codex script that appends `attempt` to a file, prints the unavailable-model line in the form `log_file.rs` (`unavailable_line`) recognises, then sleeps 60 in a child; candidates `first`, `second`: `join()` is `Err`, its text contains `made no progress for`, the attempts file holds one line, and the sleeper is gone.

## Patterns

`loom/src/pressure/codex_run/tests.rs` for how fake codex scripts and the unavailable-model line are built. Do not copy `cancel_groups` (an outside kill with no reason): the bound lives in the thread that owns the `Child` so it can say why.

## Traps

- Kill before reaping; reaping first lets the group id be recycled.
- A stalled attempt must NOT reach `unavailable_line`, even when its log holds the unavailable-model line (a hung attempt that printed that line is still hung).
- `CodexRun::join` returns the runner's `Err`: the CLI (`wait_codex(..)?`) and the planner (`classify`, "Codex failed: <error>") already carry it; do not edit them.
- Reading the key inside `start_run` resolves the workspace from `repo_root`; the tests must write `.loom/work/config.toml` under their temporary `repo_root` and an empty `HOME` is not required (the user tier only matters when the project does not set the key).

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib -- pressure::codex_run
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed; the result of each check command; final line count of `codex_run.rs`; surprises; anything unresolved.
