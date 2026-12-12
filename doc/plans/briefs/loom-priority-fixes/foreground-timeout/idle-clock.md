# Brief: idle-clock

Stage `foreground-timeout` of `doc/plans/PLAN-loom-priority-fixes.md`. You write the shared idle clock and mtime helpers that three drivers use. You are a Codex unit (gpt-6.2-sol).

Rules you must follow (you open no skills and no CLAUDE.md): no git commands, no `.loom/` paths, no new dependencies (std only), no placeholders or stubs, production file at most 400 lines and functions at most 50 lines, test files have no cap, doc comments on every `pub(crate)` item (the stage runs `RUSTDOCFLAGS="-D warnings" cargo doc`: put a CLI placeholder or generic in backticks), no comments that mention an AI, no personal data or absolute paths. Do not run the whole test suite. Finish inside 1500 seconds.

## Files you own (write)

`loom/src/claude/idle.rs` (new), `loom/src/claude/idle/tests.rs` (new; declared from `idle.rs` with `#[cfg(test)] mod tests;`).

## Read-only

Everything else. The `config-key` worker adds `pub(crate) mod idle;` to `loom/src/claude.rs`; do not edit that file. Until it returns the module is not compiled: write your code, then check once `claude.rs` declares the module.

## Interfaces pinned

```rust
// loom/src/claude/idle.rs, every item pub(crate)
pub(crate) struct IdleClock { /* limit, last progress Instant, paused */ }
impl IdleClock {
    pub(crate) fn new(limit: Duration, now: Instant) -> IdleClock;
    pub(crate) fn progress(&mut self, now: Instant);      // never moves the last-progress instant backwards
    pub(crate) fn pause(&mut self);
    pub(crate) fn resume(&mut self, now: Instant);        // counts from `now`
    pub(crate) fn idle(&self, now: Instant) -> Duration; // zero while paused; saturating
    pub(crate) fn expired(&self, now: Instant) -> bool;  // false while paused; true when idle >= limit
}
pub(crate) struct MtimeWatch { /* newest seen */ }
impl MtimeWatch {
    pub(crate) fn new() -> MtimeWatch;
    pub(crate) fn advanced(&mut self, newest: Option<SystemTime>) -> bool; // true only when newest is later than every earlier value
}
pub(crate) fn newest_mtime<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Option<SystemTime>;
pub(crate) fn newest_mtime_under(dir: &Path, since: SystemTime) -> Option<SystemTime>;
pub(crate) fn describe(limit: Duration) -> String;
#[derive(Debug)]
pub(crate) struct StepStalled { pub(crate) step: String, pub(crate) idle: Duration }
// Display: "<step> made no progress for <describe(idle)> (pressure.step_timeout_secs); it was stopped"; impl std::error::Error
```

Semantics: `newest_mtime` looks at regular files only (use `symlink_metadata`; a symlink, a directory or a missing or unreadable path is skipped) and returns the latest modification time. `newest_mtime_under(dir, since)` walks `dir` and returns the latest mtime among `*.jsonl` regular files whose mtime is at least `since`, at depth at most 3 below `dir` (`<dir>/<session>.jsonl` is depth 1, `<dir>/<session>/subagents/agent-x.jsonl` is depth 3); a subdirectory is entered only when its own mtime is at least `since`; symlinks are skipped (not followed); at most 20 000 directory entries are examined in one call (stop scanning and return what was found). A missing `dir` gives `None`. `describe`: whole minutes when the duration is a multiple of 60 s and at least 60 s ("1 minute", "30 minutes"), else whole seconds ("1 second", "90 seconds"); no other forms.

## Steps

1. Write `idle.rs` with the items above, in dependency order: clock, watch, scans, `describe`, `StepStalled`.
2. Write `idle/tests.rs`: clock (progress resets idle, progress with an earlier instant does not move it back, pause reports zero and never expires, resume counts from the resume instant, expires exactly at the limit); watch (first value true, equal or earlier false, `None` false); `newest_mtime` (regular file counted, symlink to a fresh file not counted, missing path skipped) built with `tempfile` and `std::fs::File::set_modified`; `newest_mtime_under` (main transcript and a depth-3 subagent transcript counted, a `.txt` file not counted, a stale file before `since` not counted, a stale subdirectory not entered, a symlink not followed, 2 000 stale files scanned in under one second); `describe` for 1, 90, 60 and 1800 seconds; the `Display` text of `StepStalled`.

## Patterns

`loom/src/provider_data/resolve.rs` shows the transcript layout (`<slug>/<session>.jsonl`, `<session>/subagents/agent-<id>.jsonl`). Do not copy its use of `is_dir()` / `exists()` (they follow symlinks).

## Traps

- Use `std::time::Instant` (monotonic) for the clock, never `SystemTime`.
- Saturating arithmetic: `now` earlier than the last progress gives zero idle, never a panic.
- `RUSTDOCFLAGS="-D warnings"`: backtick anything that looks like a link or tag in a doc comment.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib -- claude::idle
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed; the result of each check command; surprises; anything unresolved.
