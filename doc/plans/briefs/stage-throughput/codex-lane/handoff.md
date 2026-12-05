# codex-lane / handoff: a timed-out worker leaves a hand-off report

Read `doc/plans/briefs/stage-throughput/common.md` first (decision D7, last half). Paths below
are relative to `loom/`. Line numbers are advisory: locate each symbol with
`loom map --outline <file>` before editing.

## Goal

At the deadline the worker interrupts the running turn as today. When that turn's
`turn/completed` arrives, it sends one more `turn/start` on the same thread with a fixed
hand-off prompt, bounded by its own 90 s timer. When the hand-off turn completes with text, the
text is stored as `report.md` under the first line `TIMED OUT: partial work`, and the worker
ends `Outcome::TimedOut`. When the server refuses the turn, the turn ends any other way, or the
90 s pass, the worker ends `TimedOut` with no report, as it does today. This worker touches no
file of the `chain` or `cli-and-watch` workers and needs none of their types.

## Protocol facts

The repository holds no Codex app-server schema; `src/native_worker/protocol/wire.rs` builds
frames by hand. The installed Codex (`codex app-server generate-ts --out <scratch dir>`, v2
types `TurnStartParams`, `TurnStatus`, `TurnInterruptParams`) shows:

- `turn/start` takes `threadId` and `input`; a `turn/start` sent while a turn of the thread is
  still active adds its input to that turn instead of starting a new one. The hand-off
  `turn/start` is therefore sent only after the interrupted turn's `turn/completed`, never
  right after `turn/interrupt`.
- `TurnStatus` is `completed | interrupted | failed | inProgress`; `turn/interrupt` answers an
  empty object and the turn then completes with status `interrupted`.
- Nothing in the schema refuses a new turn on a thread whose last turn was interrupted.

Regenerate the types into the session scratch directory and confirm these three points before
coding. No live Codex call is possible in the sandbox. A refusal at run time is handled in code
(the `turn/start` error path below), so the feature degrades to today's behaviour.

## Pinned surface

```rust
// src/native_worker/machine/handoff.rs (new), re-exported from machine/mod.rs like STARTUP_DEADLINE_SECS
/// How long the hand-off turn after a deadline may run.
pub const HANDOFF_TURN_SECS: u64 = 90;
/// First line of a hand-off report.
pub const HANDOFF_REPORT_HEADER: &str = "TIMED OUT: partial work";
/// The text of the hand-off turn.
pub const HANDOFF_PROMPT: &str = "The deadline for this task has passed and your previous turn \
was interrupted. Do not run commands and do not edit files. Write a hand-off for the worker who \
continues this task, in three sections. Finished: what is complete, naming each file. Remaining: \
what is left, in the order it should be done. Notes: what a successor must know, such as \
decisions taken, files left in a partial state, failing tests and traps.";

// machine/mod.rs
pub enum Input { ..., HandoffElapsed }   // HANDOFF_TURN_SECS passed since ArmHandoff
pub enum Action { ..., ArmHandoff }      // emitted with the hand-off turn/start
```

Report text: `format!("{HANDOFF_REPORT_HEADER}\n\n{answer}")`, stored with `complete: false`.

Teardown reasons (outcome always `TimedOut`):

| Case | Reason |
| --- | --- |
| hand-off turn completed with text | `deadline expired; hand-off report stored` |
| hand-off turn completed with no agent message | `deadline expired; hand-off turn returned no text` |
| hand-off turn ended `failed` or `interrupted` | `deadline expired; hand-off turn ended {status}` |
| `turn/start` refused | `deadline expired; hand-off turn refused: {error message}` |
| 90 s passed | `deadline expired; hand-off turn did not finish within 90 s` |
| grace passed before the interrupted turn completed, or the transport closed | `deadline expired` (unchanged) |

## Files owned

New: `src/native_worker/machine/handoff.rs`, `src/native_worker/machine/tests_handoff.rs`.

Changed: `src/native_worker/machine/mod.rs`, `src/native_worker/machine/turns.rs`,
`src/native_worker/machine/tests_cancel.rs`, `src/native_worker/machine/tests.rs`,
`src/native_worker/supervisor/mod.rs`, `src/native_worker/supervisor/tests.rs` (only if a
supervisor-level test is added).

Frozen contract file (written by the contract session with its plain `mod` line in `src/native_worker/mod.rs`;
`doc/plans/briefs/stage-throughput/codex-lane/contracts.md` items 7 and 8 list what it asserts):
`src/native_worker/handoff_contract_tests.rs`. It drives `supervisor::run_session` with its own scripted transport and reads
`crate::native_worker::machine::HANDOFF_TURN_SECS` and `store::read_report`, so keep `HANDOFF_TURN_SECS` `pub` at that path and the
reason texts and the report header exactly as pinned in the table above.

Read-only: `src/native_worker/protocol/**`, `src/native_worker/testkit/**`,
`src/native_worker/runtime_contract_tests.rs`, `src/native_worker/machine/startup_contract_tests.rs`,
`src/native_worker/store.rs`, `src/native_worker/model.rs`, `src/native_worker/ids.rs` (the
`chain` worker edits the last two). Frozen contract files of this stage
(`src/native_worker/handoff_contract_tests.rs`) are read-only.

## Changes

### 1. Hand-off state (`machine/mod.rs:95-140`, new `machine/handoff.rs`)

Add `handoff: Handoff` to `Machine` (`Handoff::Idle` in `new`):

```rust
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Handoff { Idle, AwaitInterrupted, Active }
```

`handoff.rs` holds the constants and an `impl Machine` block with:

```rust
/// The interrupted turn ended: ask the same thread for the hand-off.
pub(super) fn begin_handoff(&mut self) -> Vec<Action>;
/// The hand-off turn ended with `status`.
pub(super) fn end_handoff(&mut self, turn_id: &str, status: &str) -> Vec<Action>;
pub(super) fn on_handoff_elapsed(&mut self) -> Vec<Action>;
/// The turn/start of the hand-off was refused.
pub(super) fn handoff_refused(&mut self, message: &str) -> Vec<Action>;
```

`Machine::step` routes `Input::HandoffElapsed` to `on_handoff_elapsed`. `mod handoff;` and
`pub use handoff::HANDOFF_TURN_SECS;` sit beside `mod turns;`.

Check: `cargo build`.

### 2. Transitions (`machine/turns.rs`)

- `on_deadline` (`:174-185`): also sets `handoff = AwaitInterrupted`.
- `on_turn_completed` (`:88-132`): the `if self.closed.is_some()` branch dispatches: with
  `AwaitInterrupted` it calls `begin_handoff` (whatever the interrupted turn's status: the
  outcome stays `TimedOut` either way); with `Active` it calls `end_handoff`; with `Idle` it
  ends `Cancelled` as today. Move the dispatch into a helper in `handoff.rs` so
  `on_turn_completed` stays under 50 lines.
- `begin_handoff`: `handoff = Active`; returns `self.turn_request(thread_id,
  &[HANDOFF_PROMPT.to_string()])` and `Action::ArmHandoff`. Without a thread id it ends as today.
- `end_handoff`: `completed` marks the turn in the report accumulator and, when
  `self.report.report()` returns text, emits `Action::StoreReport { text: header + "\n\n" +
  text, complete: false }`; then `finish(Outcome::TimedOut, <reason from the table>)`. Use
  `finish`, not `end`: `end` would replace the reason with the closed one.
- `on_turn_start` (`:25-39`): an error while `handoff == Active` calls `handoff_refused`.
- `learn_turn` (`:41-54`): no `turn/interrupt` for a turn learned while `handoff == Active`
  (today `interrupt_sent` already suppresses it; make the rule explicit in the condition).
- `on_grace` (`:205-211`): returns nothing while `handoff == Active`; otherwise unchanged.
- `on_handoff_elapsed`: while `Active`, `finish(TimedOut, ".. did not finish within 90 s")`
  (interpolate `HANDOFF_TURN_SECS`); otherwise nothing.
- `on_cancel` during the hand-off stays ignored (the machine is already closed); the 90 s bound
  ends it.
- Queued next-turn messages are never dispatched into the hand-off turn; `finish` settles them
  `CancelledBeforeDelivery` as today.

Pattern: the startup deadline (`ArmStartupDeadline`, `on_startup_deadline`). Do not copy: the
startup deadline ends through `end`; the hand-off paths end through `finish` with their own
reasons.

Check: `cargo test --lib native_worker::machine`.

### 3. Supervisor timer (`supervisor/mod.rs:49-160`, `:206-234`)

- `const HANDOFF: Duration = Duration::from_secs(HANDOFF_TURN_SECS);` beside `GRACE`.
- `Session` gains `handoff_at: Option<Instant>` (`None` in `new`).
- `apply`: `Action::ArmHandoff => self.handoff_at = Some(now + HANDOFF)`.
- `iteration`: after the grace check, `if self.handoff_at.is_some_and(|at| now >= at) {
  self.handoff_at = None; self.feed(Input::HandoffElapsed, now)?; }`.
- `supervisor/mod.rs` is 367 lines; stay under 400.

Check: `cargo test --lib -- native_worker::supervisor native_worker::runtime_contract_tests native_worker::handoff_contract_tests`.

## INVARIANTS

- The outcome of a worker whose deadline passed is always `TimedOut`, with or without a report.
- The hand-off `turn/start` is sent at most once, only after the interrupted turn's
  `turn/completed`, on the same thread, with `HANDOFF_PROMPT` as its only input.
- The hand-off turn is bounded by its own `HANDOFF_TURN_SECS` timer; the interrupt grace never
  ends a running hand-off turn, and nothing waits on the hand-off without that timer.
- `report.md` after a deadline exists only when the hand-off turn completed with agent text,
  and its first line is `TIMED OUT: partial work`.
- A refused or failed hand-off turn ends the worker exactly as today's deadline path does
  (`TimedOut`, no report).
- A cancel before the deadline never triggers a hand-off.

## Tests to add (`machine/tests_handoff.rs`, declared in `machine/mod.rs` under `#[cfg(test)]`)

Build machines with `test_support::{active, ok, err, turn_completed, agent_item, ...}`.

| Test | Setup | Assertion | Wrong implementation it fails on |
| --- | --- | --- | --- |
| `interrupted_turn_completion_starts_one_hand_off_turn` | `active()`, `Deadline`, `turn_completed("th-1","t1","interrupted")` | one `turn/start` whose input text is `HANDOFF_PROMPT`, `ArmHandoff`, no `Teardown` | hand-off sent with the interrupt (steers the old turn) |
| `hand_off_completion_stores_the_report_and_times_out` | then `ok(<id>, {"turn":{"id":"t2"}})`, `agent_item(.., "t2", .., "final_answer")`, `turn_completed(.., "t2", "completed")` | `StoreReport` text starts `TIMED OUT: partial work\n\n`, `complete: false`; `Teardown(TimedOut, "deadline expired; hand-off report stored")` | ending `Succeeded`, or no report |
| `refused_hand_off_ends_timed_out_without_a_report` | `err(<id>, -32600, "no")` on the hand-off `turn/start` | no `StoreReport`; reason starts `deadline expired; hand-off turn refused:` | hanging on the refused turn |
| `hand_off_timer_ends_the_worker` | hand-off active, `Input::HandoffElapsed` | `Teardown(TimedOut, "... within 90 s")`, no report | waiting on the extra turn without a timer |
| `grace_does_not_end_a_running_hand_off` | hand-off active, `GraceElapsed` | no actions | grace ending the hand-off at 5 s |
| `hand_off_ending_failed_or_interrupted_has_no_report` | each status on `t2` | `TimedOut`, reason names the status, no report | storing partial text |
| `hand_off_without_text_has_no_report` | `t2` completed with no item | reason `... returned no text` | storing an empty report |
| `cancel_during_hand_off_is_ignored` | hand-off active, `Cancel` | no actions; later completion still stores the report | cancel overriding `TimedOut` |
| `completed_interrupted_turn_still_asks_for_a_hand_off` | deadline, then `t1` completes `completed` | hand-off `turn/start` | the unchanged closed branch |
| `hand_off_turn_is_not_interrupted_when_learned` | hand-off `turn/started` for `t2` | no `turn/interrupt` | `learn_turn` interrupting while closed |

Existing tests that change:
- `tests_cancel.rs::deadline_with_active_turn_interrupts_arms_grace_and_times_out`
  (`:171-182`): completing `t1` now yields the hand-off `turn/start`; rename it
  `deadline_with_active_turn_interrupts_and_asks_for_a_hand_off` and assert the new actions.
- `tests.rs::any_input_after_teardown_yields_nothing` (`:275-293`): add `Input::HandoffElapsed`.
- `runtime_contract_tests.rs::deadline_settles_timed_out` and
  `startup_contract_tests.rs::on_time_thread_start` stay green unchanged: their peers never
  complete the interrupted turn, so the grace ends them as today. Do not edit them.

## Traps

- `Machine::end` substitutes the closed outcome and reason; every hand-off ending uses
  `finish` with its own reason.
- `ReportAccumulator::report` reads the turn last passed to `mark_completed`; mark the hand-off
  turn before reading.
- `item/completed` is recorded only for `self.turn_id`; the hand-off turn id is learned from
  the `turn/start` response or `turn/started`.
- The hand-off must not start when the closed outcome is `Cancelled` (only `on_deadline` sets
  `AwaitInterrupted`).
- `testkit/` is included by several test modules without `dead_code` allowances; do not add
  helpers there.

## Test filters

```bash
cargo test --lib -- native_worker::machine native_worker::supervisor
cargo test --lib -- native_worker::runtime_contract_tests native_worker::handoff_contract_tests
```
