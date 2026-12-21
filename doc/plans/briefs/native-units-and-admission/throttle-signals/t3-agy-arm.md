Read `doc/plans/briefs/native-units-and-admission/common.md` and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/throttle-signals/skeleton-surface.md`.

# throttle-signals / t3-agy-arm

Lane: agy neon, effort high; common.md rule 13 binds you. About 20 minutes. Starts when t1-marker-table returns, in the same message as t2 and t4.

## Goal

Item TH2. A `session/prompt` error answer that ends an agy run persists `NativeEvent::Throttled { will_retry: false }` before the run's end decision when its JSON-RPC code or its message matches the marker table. The Agent Client Protocol has no stable error code for a rate limit, a quota or an overload, so the table's text markers are the only rule; the error code reaches the table as text (`429` matches, `-32000` does not). Only the error answer's code and message are classified, never the agent's message chunks or any other output. An error that matches no row is an ordinary failure (TH5): it persists nothing and the run ends as at 3d7d3271f. This stage only emits the mark; what it does is stage `admission`'s.

## Files you own

- `loom/src/native_worker/acp/answers.rs`
- `loom/src/native_worker/acp/tests_throttle.rs` (created empty and declared `#[cfg(test)] mod tests_throttle;` in `acp/mod.rs` by the stage's main agent)
- `loom/src/native_worker/acp/test_support.rs` (one helper added, one rewritten)

Read only, never edited: `acp/mod.rs`, `acp/close.rs`, `acp/prompts.rs`, `acp/tests.rs` (392 lines), `acp/tests_steer.rs`, `acp/throttle_contract_tests.rs` (contract file), `loom/src/units/**`, everything under `machine/` (t2).

## Read first (at the stage base; read at 3d7d3271f)

Read each again before editing and anchor by symbol name, never by line number.

- `acp/answers.rs` (247 lines at 30ecfcef1, read again there: the commit before it added one arm to `steer_refused`):
  - `AcpMachine::on_prompt_answer(&mut self, id: u64, result: Result<Value, RpcError>)` calls `self.on_prompt_err(slot, newest, &error.message)` for an error.
  - `fn on_prompt_err(&mut self, slot: Slot, newest: bool, message: &str) -> Vec<Action>`: a `Steer` slot goes to `steer_refused`; a non-newest answer is ignored; a `Handoff` slot expires with "turn refused: {message}"; a `Task` or `NextTurn` slot of a closing worker awaiting its cancel begins the hand-off; any other `Task` or `NextTurn` slot calls `self.decide(self.end_decision(Outcome::Failed, format!("session/prompt failed: {message}")))`.
  - `fn steer_refused(&mut self, message_id: &str, newest: bool, message: &str)`: reports the steer refused; when it was the newest and no prompt is outstanding, `match self.held.take()` has three arms: a held answer concludes; `None if self.closed.is_some() && self.handoff == Handoff::AwaitCancelled` begins the hand-off (a cancelled steer prompt that answers with an error; the arm of 30ecfcef1); the last `None` ends the run with the same `session/prompt failed: {message}` decision.
  - `decide` finishes now, or stores the decision and arms the grace while older prompts are outstanding.
- `acp/mod.rs`: `Decision`, `end_decision` (keeps a closing worker's outcome), `finish_with` (`StoreReport`, then `Teardown` last); it imports `RpcError` from `protocol::frame` and `answers.rs` takes it through `super::RpcError`.
- `protocol/frame.rs`: `pub struct RpcError { pub code: i64, pub message: String }`.
- `acp/test_support.rs`: `err(id, message)` builds an error answer with code `-32000`; `running()` returns a machine whose task prompt is request `TASK_PROMPT` (4, turn `p4`); `steer(id, text)` sends prompt 5 at once; `persisted`, `teardown`.
- `loom/src/units/throttle.rs`: `pub fn classify_text(code: Option<&str>, text: &str) -> bool` (t1's body).

## The change

1. `on_prompt_answer`: `Err(error) => self.on_prompt_err(slot, newest, &error),`.
2. `on_prompt_err(&mut self, slot: Slot, newest: bool, error: &RpcError) -> Vec<Action>`: the `Steer` arm calls `self.steer_refused(&message_id, newest, error)`; the `Handoff` arm keeps `format_args!("turn refused: {}", error.message)`; the closing arm is unchanged; the last arm becomes `SlotKind::Task | SlotKind::NextTurn => self.prompt_failed(error),`.
3. `steer_refused(&mut self, message_id: &str, newest: bool, error: &RpcError)`: use `error.message` where it used `message` (`steer_result`'s `Err(error.message.clone())`, the `refusal` passed to `conclude`); the last, unguarded `None` arm becomes `actions.extend(self.prompt_failed(error));`. The guarded `None if self.closed.is_some() && self.handoff == Handoff::AwaitCancelled` arm before it stays byte for byte: it answers loom's own cancel and marks nothing.
4. A new method in the same `impl AcpMachine` block and a free function at the end of the file:

   ```rust
   /// Ends the run on a prompt error. A throttle named by the error's code or
   /// message is persisted first, so the journal holds it before the end.
   fn prompt_failed(&mut self, error: &RpcError) -> Vec<Action> {
       let mut actions: Vec<Action> = prompt_throttle(error).into_iter().collect();
       let reason = format!("session/prompt failed: {}", error.message);
       let decision = self.end_decision(Outcome::Failed, reason);
       actions.extend(self.decide(decision));
       actions
   }
   ```

   ```rust
   /// A prompt error as a throttle mark: agy does not retry a prompt, so a
   /// throttle that ends the run is final.
   fn prompt_throttle(error: &RpcError) -> Option<Action> {
       classify_text(Some(&error.code.to_string()), &error.message)
           .then_some(Action::Persist(NativeEvent::Throttled { will_retry: false }))
   }
   ```

   Import `crate::units::throttle::classify_text`. The skeleton left a private `no_throttle_marker` in `acp/mod.rs`, passed to the children module's call; `acp/mod.rs` is not your file, and the stage's main agent puts `classify_text` there and deletes the function before you start.

Only the two branches that end the run with "session/prompt failed" mark a throttle. An older prompt's error that the reducer ignores, a refused steer that does not end the run, the hand-off's refusal, and a cancelled steer prompt that answers with an error while the worker closes mark nothing. The failure reason text stays byte for byte `session/prompt failed: <message>`. `answers.rs` ends near 260 lines.

In `test_support.rs` add `pub(super) fn err_code(id: u64, code: i64, message: &str) -> Input` (the body `err` has now, with `code`) and rewrite `err` as `err_code(id, -32000, message)`.

## Tests (`tests_throttle.rs`: `use super::test_support::*; use super::*;`)

- `a_throttled_task_prompt_error_marks_before_the_end`: `running()`, then `err(TASK_PROMPT, "Resource has been exhausted: RESOURCE_EXHAUSTED")`: `persisted` contains `NativeEvent::Throttled { will_retry: false }` exactly once, its `Persist` action's index is below the `Teardown` index, and `teardown` is `(Outcome::Failed, "session/prompt failed: Resource has been exhausted: RESOURCE_EXHAUSTED")`. Rejects a mark after the teardown and a changed reason.
- `a_throttle_code_alone_marks_the_error`: `err_code(TASK_PROMPT, 429, "boom")` persists one `Throttled { will_retry: false }`. Rejects a reducer that drops the code.
- `a_plain_prompt_error_has_no_mark`: `err(TASK_PROMPT, "boom")`: no `Throttled`, teardown `(Outcome::Failed, "session/prompt failed: boom")`.
- `a_refused_steer_that_ends_the_run_marks_a_throttle`: `running()`, then `steer("m1", "Also tests.")` (prompt 5), `err(TASK_PROMPT, "boom")` (not the newest: no action), `err(5, "usage limit reached")`: one `Throttled { will_retry: false }` before the `Teardown`, teardown `(Outcome::Failed, "session/prompt failed: usage limit reached")`.
- `a_refused_steer_with_a_held_answer_has_no_mark`: `running()`, `steer("m1", "Also tests.")`, `ok(TASK_PROMPT, end_turn())`, `err(5, "rate limit")`: no `Throttled`; teardown `Outcome::Succeeded` (the held answer concludes, as `late_refusal_reapplies_the_held_answer` in `tests_steer.rs` shows).
- `a_cancelled_prompt_error_begins_the_hand_off_without_a_mark`: `running()`, `Input::Deadline`, then `err(TASK_PROMPT, "rate limit")`: no `Teardown`, no `Throttled` persist, and one `session/prompt` sent (the hand-off, as `tests_steer.rs::hand_off_follows_a_cancelled_prompt_that_answers_with_an_error` asserts). Rejects a mark on the answer to loom's own cancel.
- `a_cancelled_steer_prompt_error_begins_the_hand_off_without_a_mark`: `running()`, `steer("m1", "one")`, `Input::Deadline`, `err(TASK_PROMPT, "request cancelled")`, then `err(5, "rate limit")`: no `Teardown`, no `Throttled` persist, and the hand-off prompt is sent (as `tests_steer.rs::hand_off_follows_a_cancelled_steer_prompt_that_answers_with_an_error` asserts at 30ecfcef1). Rejects replacing the guarded arm of `steer_refused`.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::acp
rustfmt --edition 2021 --check loom/src/native_worker/acp/answers.rs loom/src/native_worker/acp/tests_throttle.rs loom/src/native_worker/acp/test_support.rs
wc -l loom/src/native_worker/acp/answers.rs
```

Run them in the foreground. Every test of `acp/tests.rs` and `acp/tests_steer.rs` must pass unchanged: their messages (`boom`, `busy`, `nope`, `cancelled by agy`) name no marker. `native_worker::acp::throttle_contract_tests` belongs to the contract writer; report its result, change nothing in it.

## Traps

- `acp/tests.rs` is at 392 lines: put every new test in `tests_throttle.rs`.
- `decide` may store the decision and return only `ArmGrace` while older prompts are outstanding; the `Throttled` persist is still returned now, before the eventual `Teardown`.
- Keep `on_prompt_err` and `steer_refused` under 50 lines each (24 and 22 at 3d7d3271f).
- Never mark a throttle in `on_prompt_ok`: a `stopReason` is no error answer.
- Never classify `agent_message_chunk` text or the report: an agent can write about a rate limit without being throttled.

## Report

Files changed with line counts; each command and its result; lines added and deleted outside tests (expected about +20, -6 in `answers.rs`); any sentence of doctrine or knowledge your change makes false (expected: none).
