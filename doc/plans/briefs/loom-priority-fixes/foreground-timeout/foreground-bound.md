# Brief: foreground-bound

Stage `foreground-timeout` of `doc/plans/PLAN-loom-priority-fixes.md`. You put the idle bound inside `claude::run_foreground` (`loom/src/claude/session.rs`), which `loom pressure` and `loom knowledge bootstrap` both call. You are a Codex unit (gpt-6.3-astra, effort xhigh, algorithmically hard: you decide when a person's interactive session is killed and when it is not).

Rules you must follow (you open no skills and no CLAUDE.md): no git commands, no `.loom/` paths, no new dependencies, no placeholders or stubs, production files at most 400 lines and functions at most 50 lines (tests in `stall_tests.rs` have no cap), doc comments on non-private items must pass `RUSTDOCFLAGS="-D warnings" cargo doc` (backtick placeholders), no comments that mention an AI, no personal data or absolute paths. Do not run the whole test suite. You may run the scoped commands below. Finish inside 3000 seconds.

## Files you own (write)

`loom/src/claude/session.rs`, `loom/src/claude/session/bound.rs` (new), `loom/src/claude/session/stall_tests.rs` (new; declared from `session.rs` with `#[cfg(test)] mod stall_tests;`), `loom/src/commands/pressure/spawn.rs`.

## Read-only

`loom/src/claude.rs`, `loom/src/claude/idle.rs`, `loom/src/pressure/models.rs` (written by the `config-key` and `idle-clock` workers beside you; the lib compiles once they return: write first, run checks after, and rerun every few minutes; a compile error in their files is theirs), `loom/src/commands/knowledge/bootstrap/**` (calls `run_foreground`; it needs no edit), `loom/src/provider_data/resolve.rs`, and the frozen contract file `loom/tests/foreground_timeout_contracts.rs` (read it first: it is the behaviour you must satisfy).

## Interfaces pinned

```rust
// Written by other workers (fixed signatures)
// loom/src/claude/idle.rs
pub(crate) struct IdleClock; // new(limit, now), progress(&mut, now), pause, resume(&mut, now), idle(&, now) -> Duration, expired(&, now) -> bool
pub(crate) struct MtimeWatch; // new(), advanced(&mut self, Option<SystemTime>) -> bool
pub(crate) fn newest_mtime<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Option<SystemTime>;
pub(crate) fn newest_mtime_under(dir: &Path, since: SystemTime) -> Option<SystemTime>;
pub(crate) struct StepStalled { pub(crate) step: String, pub(crate) idle: Duration } // Error + Display
// loom/src/pressure/models.rs
pub fn step_timeout_for(root: &Path) -> Duration;
// loom/src/provider_data/resolve.rs (existing)
pub fn projects_root() -> Option<PathBuf>;           // ~/.claude/projects
pub fn project_slug(cwd: &Path) -> String;

// Yours
// loom/src/claude/session.rs
pub(crate) fn run_foreground(claude_path: &Path, cwd: &Path, args: &[String], marker: &Path) -> Result<ClaudeOutcome>; // SIGNATURE UNCHANGED; now bounded
fn run_foreground_with(claude_path: &Path, cwd: &Path, args: &[String], marker: &Path, bound: &StepBound) -> Result<ClaudeOutcome>; // private
// loom/src/claude/session/bound.rs
pub(super) struct StepBound { /* limit, transcripts: Vec<PathBuf>, tty: Option<PathBuf>, probe_every: Duration */ }
impl StepBound {
    pub(super) fn new(limit: Duration, transcripts: Vec<PathBuf>, tty: Option<PathBuf>, probe_every: Duration) -> StepBound;
    pub(super) fn for_claude_session(limit: Duration, cwd: &Path) -> StepBound; // probe_every 5 s
}
```

## Facts at HEAD you design against

- `run_foreground` spawns the child with `Stdio::inherit()` for stdin, stdout and stderr (`session.rs` lines 103-105): loom cannot observe the session's output or input. The progress signals real at HEAD are: the transcript files Claude Code writes under `~/.claude/projects/<slug>/` (`<session>.jsonl` and `<session>/subagents/agent-<id>.jsonl`), and, on a terminal, the access time of the stdin tty device.
- The poll loop runs every `POLL_INTERVAL_MS` (300 ms) in this order: `try_wait` (the marker wins over the exit code), then `marker.exists()`, then `thread::sleep`. Keep that order and add the probe after the marker check.
- `terminate_idle_session` (SIGTERM, `TERM_GRACE_MS` wait, SIGKILL) already exists; reuse it for expiry. The session is a member of the operator's foreground process group: do NOT `killpg`.

## Steps

1. `bound.rs`: `StepBound::new` and `for_claude_session(limit, cwd)`: `transcripts` = `projects_root()` joined with `project_slug(&cwd.canonicalize().unwrap_or(cwd))` and with `project_slug(cwd)`, deduplicated, empty when `projects_root()` is `None`; `tty` = `Some(path of ttyname(stdin))` when stdin is a terminal (`nix::unistd::isatty` and `ttyname`, both already available through the `nix` dependency; check `loom/Cargo.toml` features with `rg -n '^nix' loom/Cargo.toml` and use only what is enabled), else `None`; `probe_every` 5 s. Add a small stateful `Probe` (inside `bound.rs`) holding the `IdleClock`, one `MtimeWatch`, the spawn `SystemTime`, `seen: bool` (a transcript directory existed at some probe), and `next_probe: Instant`; `Probe::poll(&mut self, now: Instant) -> Option<Duration>` returns `Some(idle)` exactly when the bound has expired. A probe runs only when `now >= next_probe`: it sets `seen` when any `transcripts` entry `is_dir()`, takes the newest of `newest_mtime_under(dir, spawn_time)` over all directories and of the tty device's access time (`std::fs::metadata(tty).accessed()`, NEVER `modified()`, because the modification time is Claude's own redraw), feeds `MtimeWatch::advanced`, and on `true` calls `IdleClock::progress(now)`. `poll` reports expiry only when `clock.expired(now)` AND (`seen` OR `tty.is_none()`): a terminal session whose transcript directory never appeared is unobservable and is never stopped (the slug rule belongs to Claude Code).
2. `session.rs`: `run_foreground` builds `StepBound::for_claude_session(crate::pressure::models::step_timeout_for(cwd), cwd)` and calls `run_foreground_with(.., &bound)`; move today's body there. Spawn, then loop: child exit, marker, then `probe.poll(Instant::now())`; on `Some(idle)` call `terminate_idle_session(&mut child)?`, `remove_if_exists(marker)?`, and return `Err(anyhow::Error::new(StepStalled { step: "the claude session".to_owned(), idle }))`. The marker and exit checks come first in the same iteration, so a marker present at the instant of expiry completes the step. Keep every function under 50 lines (split the spawn into a helper if needed). Remove nothing else: the other tests and `classify_exit` stay.
3. `commands/pressure/spawn.rs` `run_claude_foreground`: when the error downcasts to `crate::claude::idle::StepStalled`, add `anyhow` context: `"{slash} stopped; the run ended before its record, so the plan was not recorded as pressure-tested and keeps what the session had edited (review git diff); run loom pressure <plan> again"` (use the real `slash`; the plan name is not in scope, so write "run `loom pressure` again on the plan"). The signature does not change.
4. `stall_tests.rs` (calls `run_foreground_with` with short limits and `/bin/sh` as the fake claude, `tempfile` directories, `probe_every` 100 ms; each test finishes in under 15 s): (a) silent child (`exec sleep 60`), `tty: None`, limit 1 s: `Err` downcasting to `StepStalled`, child gone (pid file, `kill -0` check), marker removed; (b) a child that appends to a `*.jsonl` file under the transcript directory every 200 ms for 3 s with limit 1 s completes normally (exits 0) and is not stopped; (c) marker present at expiry: a child that touches the marker at about 900 ms and sleeps, limit 1 s, gives `Completed`; (d) terminal rule: `tty: Some(<plain file>)` and a transcript directory that never exists: the silent child is NOT stopped within 4 s (it exits by itself at 3 s and the outcome is `Exited`); (e) `tty: Some(<plain file>)` with the transcript directory existing but silent: stopped; (f) the tty file's access time counts as progress and its modification time does not (set both with `File::set_times` or `filetime`-free std calls available in this repo; if setting the access time alone is not possible with std, skip this test and say so in the report); (g) a transcript file older than the spawn does not count as progress.
5. Compile and run the scoped checks below once the sibling workers' files exist.

## Patterns

`session.rs` `terminate_idle_session` and `crate::process::wait_with_deadline` (`loom/src/process/owned.rs:181`) for the grace wait. `loom/src/provider_data/resolve.rs` for the slug rule. Do not copy `run_foreground`'s unbounded `loop`.

## Traps

- Never use wall-clock elapsed time to decide expiry; only `IdleClock`.
- Never treat the tty `modified()` as input.
- `StepBound`'s `tty` is `Some` exactly when stdin is a terminal; the tests pass a plain file for it.
- Existing tests in `session.rs` call `run_foreground(..)` with `/bin/sh`; they run with the real config (default 1800 s) and a non-terminal stdin and must keep passing.
- Do not edit `commands/knowledge/bootstrap/**`.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib -- claude::session
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed; the result of each check command; whether test (f) was possible; surprises; anything unresolved.
