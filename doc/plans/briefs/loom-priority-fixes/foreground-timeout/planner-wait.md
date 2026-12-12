# Brief: planner-wait

Stage `foreground-timeout` of `doc/plans/PLAN-loom-priority-fixes.md`. You bound the planner server's Claude pressure step: `wait_claude` in `loom/src/plan_server/pressure/driver/step.rs` waits for the session's end with no bound. You are a Codex unit (gpt-6.2-sol).

Rules you must follow (you open no skills and no CLAUDE.md): no git commands, no `.loom/` paths, no new dependencies, no placeholders or stubs, production files at most 400 lines (`step.rs` has 382 now: the logic goes in the new `step/idle.rs`; `step.rs` may grow by at most 12 lines) and functions at most 50 lines, doc comments must pass `RUSTDOCFLAGS="-D warnings"` (backtick placeholders), no comments that mention an AI, no personal data or absolute paths. Do not run the whole test suite. Finish inside 1500 seconds.

## Files you own (write)

`loom/src/plan_server/pressure/install.rs`, `loom/src/plan_server/pressure/driver.rs`, `loom/src/plan_server/pressure/driver/step.rs`, `loom/src/plan_server/pressure/driver/step/idle.rs` (new; declared from `step.rs` with `mod idle;`), `loom/src/plan_server/pressure/driver/chat.rs`, `loom/src/plan_server/pressure/tests.rs`, `loom/src/plan_server/pressure/tests/stalls.rs` (new; add `mod stalls;` to `tests.rs`), `loom/src/plan_server/pressure/tests/fake.rs`.

## Read-only

`loom/src/claude/idle.rs` and `loom/src/pressure/models.rs` (written beside you; the lib compiles once those workers return), `loom/src/plan_server/pressure/driver/claude_only.rs` (its `wait_claude` call and verdict mapping go through `failed_verdict` and `state_of`, so it needs no edit; confirm with a compile), `loom/src/plan_session/bridge/mod.rs` (the `BridgeEvent` type), `loom/src/plan_server/pressure/codex.rs` (a Codex stall arrives as the runner's `Err`, which `classify` already renders as "Codex failed: <error>"; no edit).

## Interfaces pinned

```rust
// Written by other workers
// loom/src/claude/idle.rs (pub(crate))
IdleClock::{new(limit: Duration, now: Instant), progress(&mut self, now), pause(&mut self), resume(&mut self, now), expired(&self, now) -> bool, idle(&self, now) -> Duration}
MtimeWatch::{new(), advanced(&mut self, Option<SystemTime>) -> bool}
fn newest_mtime<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Option<SystemTime>;
fn describe(limit: Duration) -> String;   // "30 minutes", "90 seconds"
// loom/src/pressure/models.rs
pub fn step_timeout_for(root: &Path) -> Duration;

// Yours
// install.rs: Tools { .., pub(crate) step_idle: Option<Duration> }   // Tools::standard() sets None
// driver.rs:  RunEnv { .., pub(super) step_idle: Duration }          // Tools value, else step_timeout_for(ctx.root()), set in `accept`
// step.rs:    Waited::Stalled(Duration)
```

## Steps

1. `install.rs` and `driver.rs`: add the two fields. In `accept`, set `step_idle: runs.tools.step_idle.unwrap_or_else(|| step_timeout_for(ctx.root()))`.
2. `step/idle.rs` (new, `pub(super)` items): a small `StepWatch` holding the `IdleClock`, an `MtimeWatch` and the 2 s transcript duty state, with `observe(&mut self, event: &BridgeEvent, id: &str, now: Instant)` (any event of session `id` calls `progress(now)`; the variants carry the session as `id`, except `Waiting`, which carries `session`; `Waiting { waiting: true, .. }` of this session calls `pause()` and `waiting: false` calls `resume(now)`), `feed_transcripts(&mut self, sessions: &dyn PressureSessions, id: &str, now: Instant)` (newest mtime over `transcripts(id)` main plus every subagent path through the `MtimeWatch`, then `progress(now)` when it advanced) and `stalled(&self, now: Instant) -> Option<Duration>` (the idle time when expired).
3. `step.rs`: add `Waited::Stalled(Duration)`; `state_of` maps it to `StepState::Failed`; `failed_verdict` maps it to `stop(label.to_owned(), format!("the session made no progress for {} (pressure.step_timeout_secs); it was stopped", describe(idle)))`. In `wait_claude` create `StepWatch::new(self.step_idle, Instant::now())`; pass `&mut` it to `next_end` (which calls `observe` for every event it receives, including the ones that are not an end); call `feed_transcripts` inside the existing `found.due(now)` duty; check `stalled(now)` LAST in each tick, after the end, stop, Codex-poll, teammate and pane checks, so an `Ended` event and a Stop win over the bound. When `Waited::Stalled` is returned the existing `end_claude` tears the session and Codex down (state is not `Done`).
4. `chat.rs`: the `match` on `Waited` (line 40) gets a `Waited::Stalled(_)` arm handled like `TimedOut` (it cannot occur in the chat wait).
5. `tests.rs`: `tools_at` gets `step_idle: None`. `tests/fake.rs`: let the fake sessions return configurable transcript paths from `transcripts(id)` and let a test emit bridge events into a run (read the file first; extend it minimally). `tests/stalls.rs` (copy the setup of a run test in `tests/runs.rs`; use `step_idle: Some(Duration::from_millis(600))` or similar short limits): (a) a session that emits nothing and whose transcripts do not change ends the run Failed with a reason containing `made no progress for` and `pressure.step_timeout_secs`, and the fake records the session ended; (b) a session whose transcript file mtime advances every 200 ms is not stopped within 3 limits and ends normally with its marker; (c) `Waiting { waiting: true }` pauses the clock past 3 limits and `waiting: false` resumes it, after which a silent session is stopped; (d) an `Ended` event and a Stop request win over a simultaneously expired bound.

## Patterns

`wait_claude` and `next_end` as they are; `Every` in `step.rs` for periodic duties; `tests/runs.rs` for the run harness. Do not copy `chat.rs` `wait_all_ended`'s wall-clock deadline: this wait is idle-based.

## Traps

- `Waiting` carries `session`, not `id`; matching the wrong field makes the pause never apply.
- The expiry check must not run while paused (the clock handles it) and must run after the other checks.
- `Tools` is built by a struct literal in `tests.rs` only; adding a field breaks that literal until you edit it.
- Do not change `RunEndKind`, any wire type or any web file.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
cargo test --manifest-path loom/Cargo.toml --lib -- plan_server::pressure::
cargo fmt --manifest-path loom/Cargo.toml --all
```

Codex runs no fixture-backed tests: if the scoped tests need a fixture you cannot run, say so; the stage's main agent converges them with a Claude worker.

## Report

Files changed; the result of each check command; final line count of `step.rs`; surprises; anything unresolved.
