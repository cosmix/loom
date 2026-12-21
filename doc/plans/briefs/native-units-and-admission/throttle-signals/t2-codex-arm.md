Read `doc/plans/briefs/native-units-and-admission/common.md` and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/throttle-signals/skeleton-surface.md`.

# throttle-signals / t2-codex-arm

Lane: codex sol, effort high; common.md rule 13 binds you. About 20 minutes. Starts when t1-marker-table returns, in the same message as t3 and t4.

## Goal

Item TH1. The Codex reducer reads the `error` notification it drops at 3d7d3271f: an error whose message matches the marker table persists `Throttled { will_retry }` with the notification's own `willRetry`, and the unit keeps running. An error that matches no marker, retried or not (a dropped connection, a reconnect), persists nothing and changes nothing (TH5). A failed turn whose error message names a throttle leaves a `Throttled { will_retry: false }` mark before the unit ends. Only those two error fields are classified, never the agent's messages or any other output. This stage only emits the mark; what it does is stage `admission`'s. The reducer emits only `Action::Persist(NativeEvent::Throttled { will_retry })`; the supervisor writes it to the invocation's `events.jsonl` (`supervisor/session.rs`, `apply`) and the skeleton's fold reads it.

## Files you own

- `loom/src/native_worker/machine/turns.rs`
- `loom/src/native_worker/machine/tests_throttle.rs` (created empty and declared `#[cfg(test)] mod tests_throttle;` in `machine/mod.rs` by the stage's main agent)
- `loom/src/native_worker/machine/tests_cancel.rs` (one test edited, below)

Read only, never edited: `machine/mod.rs` (the main agent wrote its module lines), `machine/test_support.rs`, `machine/throttle_contract_tests.rs` (contract file), `protocol/**`, `loom/src/units/**`, everything under `acp/` (t3).

## Read first (at the stage base; read at 3d7d3271f)

Read each again before editing and anchor by symbol name, never by line number.

- `machine/turns.rs` (220 lines at 3d7d3271f): `Machine::on_notification` matches `wire::Notification::{TurnStarted, TurnCompleted, ItemCompleted}` with a thread guard and drops the rest through `_ => Vec::new()`; it returns nothing unless `self.state == State::InTurn`. `Machine::on_turn_completed` (45 lines) pushes `Persist(NativeEvent::TurnCompleted { .. })`, then for status `failed` with no close in progress calls `self.finish(Outcome::Failed, error.unwrap_or_else(|| "turn failed".into()))`; with a close in progress it calls `on_closing_turn_completed` (`machine/handoff.rs`).
- `machine/mod.rs`: `Action` (`Send`, `Persist(NativeEvent)`, `StoreReport`, `ArmStartupDeadline`, `ArmDeadline`, `ArmGrace`, `ArmHandoff`, `Teardown { outcome, reason }`), `Machine::finish` (pushes `Teardown` last).
- `protocol/wire.rs`: `Notification::Error { thread_id: Option<String>, message: String, will_retry: bool }`, parsed from `/threadId`, `/error/message` (required) and `willRetry` (default false). No change to `protocol/**` is needed.
- `machine/test_support.rs`: `active()` (thread `th-1`, turn `t1` running), `thread_ready()`, `started()`, `notify(method, params)`, `turn_completed(thread, turn, status)`, `persisted`, `teardown`.
- `machine/tests_cancel.rs` (401 lines; a test file, exempt from the size limit): `unknown_turn_status_and_error_notifications_are_ignored` asserts that an `error` notification with `willRetry: true` yields no action. That premise is what TH1 changes.
- `loom/src/units/throttle.rs`: `pub fn classify_text(code: Option<&str>, text: &str) -> bool` (t1's body).

## The change

1. `on_notification`: add one arm before `_ => Vec::new()`:

   ```rust
   wire::Notification::Error {
       thread_id,
       message,
       will_retry,
   } if thread_id
       .as_deref()
       .is_none_or(|id| self.thread_id.as_deref() == Some(id)) =>
   {
       error_throttle(will_retry, &message).into_iter().collect()
   }
   ```

   An error with no `threadId` counts; one naming another thread is dropped as before.

2. `on_turn_completed`: right after the `actions.push(Action::Persist(NativeEvent::TurnCompleted { .. }))` line, add `actions.extend(failed_turn_throttle(status, error.as_deref()));`. It runs before both the closing branch and the `failed` branch, so the mark is persisted before any `Teardown`. The function stays under 50 lines (46).

3. Two private free functions at the end of `turns.rs`, after the `impl Machine` block:

   ```rust
   /// An `error` notification whose message names a throttle marker, as a
   /// mark carrying the notification's own `willRetry`. Codex retries a
   /// `willRetry` error by itself, so the unit keeps running; an error that
   /// names no marker, retried or not, is no throttle and marks nothing.
   fn error_throttle(will_retry: bool, message: &str) -> Option<Action> {
       classify_text(None, message)
           .then_some(Action::Persist(NativeEvent::Throttled { will_retry }))
   }

   /// A failed turn whose message names a throttle marker.
   fn failed_turn_throttle(status: &str, error: Option<&str>) -> Option<Action> {
       (status == "failed" && error.is_some_and(|message| classify_text(None, message)))
           .then_some(Action::Persist(NativeEvent::Throttled { will_retry: false }))
   }
   ```

   Import `crate::units::throttle::classify_text` at the top of `turns.rs`. The skeleton left a private `no_throttle_marker` in `turns.rs` and passes it to the children module's call (`self.children.on_notification(.., no_throttle_marker)`): put `classify_text` in that argument and delete the function, so that `rg -F no_throttle_marker loom/src/native_worker/machine` prints nothing.

No arm ends the unit, arms a timer or sends a frame. A `willRetry` error never fails the unit: Codex retries it, and failing there is a defect (TH1). An error whose message names no marker changes nothing, whatever its `willRetry`. `turns.rs` ends near 245 lines.

## Tests

`tests_throttle.rs` starts with `use super::test_support::*; use super::*; use serde_json::json;` and a local helper `fn error(thread: Option<&str>, message: &str, will_retry: bool) -> Input` that builds `notify("error", ..)` with `turnId: "t1"`, `error.message` and `willRetry`, leaving `threadId` out when `thread` is `None`.

- `a_retried_throttle_persists_a_mark_and_keeps_running`: on `active()`, `error(Some("th-1"), "Rate limit reached; retrying in 2s", true)` gives exactly `[Action::Persist(NativeEvent::Throttled { will_retry: true })]` and `!is_finished()`; a following `turn_completed("th-1", "t1", "completed")` tears down `(Outcome::Succeeded, "turn completed")`. Rejects a reducer that fails the unit on a retried error and one that drops the notification.
- `a_retried_network_error_marks_nothing`: `error(Some("th-1"), "stream disconnected; reconnecting 1/5", true)` gives no action and the unit keeps running. Rejects a mark for every retried error.
- `an_error_without_a_thread_counts`: `error(None, "429 Too Many Requests", true)` gives one `Throttled { will_retry: true }`.
- `an_error_of_another_thread_is_ignored`: `error(Some("th-other"), "rate limit", true)` gives no action.
- `a_final_error_naming_a_marker_persists_a_final_throttle`: `error(Some("th-1"), "Rate limit reached", false)` gives exactly `[Persist(Throttled { will_retry: false })]` and the unit is not finished.
- `a_final_error_naming_no_marker_changes_nothing`: `error(Some("th-1"), "bad request", false)` gives no action and the unit is not finished.
- `an_error_before_the_turn_is_ignored`: on `started()` (state `AwaitInit`) `error(None, "rate limit", true)` gives no action.
- `a_throttled_failed_turn_persists_the_mark_before_teardown`: `notify("turn/completed", {threadId th-1, turn {id t1, status failed, error {message "You've hit your usage limit."}}})` on `active()`: `persisted` equals `[TurnCompleted { t1, failed }, Throttled { will_retry: false }]`, the index of the `Throttled` persist is below the index of the `Teardown` action, and `teardown` is `(Outcome::Failed, "You've hit your usage limit.")`. Rejects a mark written after the teardown and a changed failure reason.
- `a_failed_turn_naming_no_marker_has_no_mark`: the same with message `"provider failed"`: no `Throttled` in `persisted`, teardown unchanged.
- `a_cancelled_unit_still_marks_a_throttled_failure`: on `active()`, `Input::Cancel { reason: "stop" }`, then the throttled `turn/completed` above: `Throttled { will_retry: false }` is persisted and the teardown is `(Outcome::Cancelled, "stop")`.

Edit `tests_cancel.rs`: rename `unknown_turn_status_and_error_notifications_are_ignored` to `unknown_turn_status_is_ignored` and delete its `error` notification assertion; keep the `inProgress` assertion and `assert!(!machine.is_finished())`. Report this as an intended integrity event: the deleted assertion pinned the dropped notification that TH1 removes; `a_retried_error_persists_a_throttle_and_keeps_running` replaces it.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::machine
rustfmt --edition 2021 --check loom/src/native_worker/machine/turns.rs loom/src/native_worker/machine/tests_throttle.rs loom/src/native_worker/machine/tests_cancel.rs
wc -l loom/src/native_worker/machine/turns.rs
```

Run them in the foreground. `native_worker::machine::throttle_contract_tests` belongs to the contract writer; report its result, change nothing in it.

## Traps

- `on_turn_completed` is at 45 lines: the one added line keeps it under 50; put any further logic in the free functions.
- `error` is moved into `finish` later in `on_turn_completed`; read it with `error.as_deref()` before that.
- The `Throttled` persist must come before `Teardown` in the returned vector: the supervisor applies actions in order, and the journal fold treats the `Terminal` event as the end.
- Classify only the `error` notification's message and the failed turn's error message; never an `item/completed` agent message, which can discuss a rate limit without being one.
- `turn/start` and `thread/start` errors are outside TH1; leave `on_turn_start` and `on_thread_start` unchanged.
- `units` code never imports `crate::commands`; `native_worker` importing `crate::units` is allowed.

## Report

Files changed with line counts; each command and its result; the integrity event in `tests_cancel.rs`; lines added and deleted outside tests (expected about +24, -0 in `turns.rs`); any sentence of doctrine or knowledge your change makes false (expected: none).
