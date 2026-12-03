# live-writing W1: the writer, the pre-turn write and the shutdown step

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md`, the plan's D2,
`doc/product/planner-collaboration/section_04.md` ("Writing to disk", "Plan files while
co-editing", "Claude's edits"), section 09's "Stopping" and "Restart and recovery", and the
"interface-drift:" memories (plan 1's SIGTERM step) first. You own only the files listed for W1.
W2 builds the disk side in parallel; both use `LiveDocs` and `LiveEvents` from live-documents.

## Grounding

- `loom/src/plan_session/bridge/flow.rs` `Bridge::deliver_step` (about line 33): `take_paste`
  under the session lock, then `self.host.deliver(...)` outside it. The pre-turn write goes
  between them, outside every bridge lock.
- `loom/src/plan_session/bridge/mod.rs:239` `trait TurnPins { begin_turn; end_turn }`;
  `Effect::BeginPins` fires from `turns.rs` when the turn begins (on `UserPromptSubmit`), which
  is after Claude has the prompt, so it cannot host the pre-turn write.
- `loom/src/plan_server/chat/pins.rs` `TextPins` implements `TurnPins` over the `TextStore`.
- `loom/src/plan_session/bridge/fake_host.rs`: the test host recording deliveries.
- Validation: `loom/src/plan_server/files/validate.rs` (`ValidationCache`, revalidation on batch).

## What to build

- `live/write/scheduler.rs`: `WriteScheduler::new(clock)` with `edited(path)`, `due(now)`,
  `written(path, outcome)`: a path is due with `Pause` 2 s after its last edit, or with
  `Interval` 2 s after its first unwritten edit while edits continue (D2). A failed write keeps
  the path dirty and retries every 2 s.
- `live/write/mod.rs`: `Writer` thread `loom-plan-live-write` ticking every 200 ms; for each due
  path: take the text under the entry lock, release it, `disk_io::write_text`, then emit
  `LiveEvent::Written { path, text, spans, reason }`; `LiveDocs::write_now` and `write_feature`
  route here and wait for the write (bounded 2 s); `CtrlS` comes from a
  `WritingCommand::WriteNow { channel }` (W2 defines the wire enum in `wire/live_writing.rs`;
  agree the variant in your report). Status per document pushed to its subscribers:
  `saved`, `saving` (dirty or writing), `cant_write { reason }`; the offline state is the
  browser's own. Untouched bytes: the text written is the live text, which differs from the file
  only where people edited (the hunks), so nothing else changes.
- Plan validation after each write of an unlocked plan: revalidate through the existing
  `ValidationCache` path and broadcast `validation`; never refuse or delay a write for errors.
- `TurnPins::before_turn(&self, session_id: &str)` with a default no-op body in
  `bridge/mod.rs`; `deliver_step` calls `pins.before_turn(id)` for a paste that delivers a
  queued user message (not for the closing message of an ending chat) before `host.deliver`.
  `TextPins::before_turn` (in `chat/pins.rs`) looks up the session's feature
  (`SessionView.feature`) and calls `write_feature(feature, BeforeTurn)` (every open document
  when the session has no feature), bounded at 2 s. `TextPins::begin_turn` also emits
  `LiveEvent::TurnStarted` and `end_turn` emits `TurnEnded { turn, chat: session id, asker:
  None, paths }` (plan 3 fills `asker`).
- Shutdown: `ctx.shutdown().register_step(ShutdownStep::WritePendingText, ShutdownHook { name:
  "live-write", drain, abort })` in hosted mode: write every dirty document, emit `Written { reason:
  Shutdown }`, return within the step's budget.
- A failed write also goes to `hosted::oplog::emit` (path and reason only, never text).
- Tests: `write/tests.rs` (scheduler edge cases, failure and retry, write_now while a write runs,
  validation broadcast without refusal) and `bridge/tests_before_turn.rs` (no before_turn for
  the closing message; a slow before_turn does not hold the bridge lock). Contract tests in
  `write/contract_tests.rs` and `bridge/before_turn_contract_tests.rs` exist; never edit them.
- Test hook `WriteFault::set(path, io::ErrorKind)` / `clear` behind `#[cfg(test)]` in
  `disk_io`'s caller, never in production builds.

## Done when

`cargo test --manifest-path loom/Cargo.toml --lib -- plan_server::live::write::
plan_session::bridge:: plan_server::chat::` passes. Report the wire variants you need from W2.
