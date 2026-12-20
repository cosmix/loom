# W1 acp-machine: the ACP reducer for agy workers

Tier: opus, effort medium. Starts after W0 returned, in parallel with W2 to W5.

## Working rules

- Read doc/plans/briefs/agy-support/common.md first; it is not repeated here.
- Edit only the files under "Files you own". Never run git, never spawn subagents, never edit
  doc/loom/knowledge, never use auto-memory. Record a mistake, a surprise or a decision the
  brief left to you at once: `loom memory note "<text>"` or `loom memory decision "<text>"`.
- Format only the files you touched: `rustfmt --edition 2021 <file>...` (never a project-wide
  format command; doc/loom/knowledge/mistakes/codex-worker-briefing.md, "Briefs Named
  Project-Wide Commands the Subagent Guard Blocks, and the Wrong Edition (2026-12-02)").
- Keep every non-test file under 400 lines and every function under 50 lines;
  loom/maintainability-baseline.txt may never gain a row or a larger number.
- Run only the test commands this brief names, never the whole suite. Where the tree
  contradicts this brief, the tree wins: say so in your report.
- Contract files are frozen: never edit a file whose name ends in `contract_tests.rs` or
  `_contracts.rs` unless this brief lists it as yours. Make them pass.

## Goal

A second pure reducer, `AcpMachine`, that drives one agy worker over the Agent Client
Protocol with the same `Input` and `Action` vocabulary the Codex `Machine` uses, so the
supervisor loop (W2) can run either. It performs no I/O: it maps inputs to actions.

## Files you own

- loom/src/native_worker/acp/mod.rs (the reducer), acp/prompts.rs (the prompt slots and the
  held answer), acp/wire.rs (frame builders), acp/report.rs (the capped text buffers) (new;
  split further if a file nears 400 lines), acp/tests.rs, acp/tests_steer.rs,
  acp/tests_limits.rs and acp/tests_*.rs (new)
- loom/src/native_worker/mod.rs (add `pub mod acp;`; module doc at :1 becomes provider
  neutral: "Native workers: records, protocol and the pure state reducers." Keep the
  `#[cfg(test)] mod` lines of the frozen contract files that the contract session's
  scaffold added; add one only if it is absent)
- loom/src/native_worker/protocol/correlate.rs, protocol/correlate_tests.rs
- loom/src/native_worker/machine/mod.rs, loom/src/native_worker/machine/messages.rs

Read only: machine/turns.rs, machine/handoff.rs, protocol/frame.rs, protocol/wire.rs,
protocol/policy.rs, model.rs, the frozen loom/tests/agy_acp_contracts.rs.

## Pinned interface (the frozen contracts call exactly this)

```rust
// loom/src/native_worker/acp/mod.rs
#[derive(Debug, Clone)]
pub struct AcpConfig {
    pub cwd: PathBuf,
    pub model: String,          // family, e.g. "gemini-helium"
    pub effort: String,         // e.g. "high"
    pub task_text: String,      // the whole first prompt, built by the supervisor
    pub client_version: String,
}
pub struct AcpMachine { /* private */ }
impl AcpMachine {
    pub fn new(config: AcpConfig) -> Self;
    pub fn step(&mut self, input: Input) -> Vec<Action>;  // crate::native_worker::machine::{Input, Action}
    pub fn is_finished(&self) -> bool;
}
```

## Reuse, with these exact edits

1. correlate.rs:5-38: make the correlator generic, `pub struct Correlator<P = Pending>` with
   a manual `impl<P> Default` (derive would demand `P: Default`) and `impl<P> Correlator<P>`
   for new, register, resolve, outstanding. The Codex machine keeps `Correlator` unchanged
   (machine/mod.rs:108,124); correlate_tests.rs must pass untouched or with type
   annotations only.
2. machine/mod.rs:19: `mod messages;` becomes `pub(in crate::native_worker) mod messages;`;
   in messages.rs widen `MessageBook` and the methods you call (is_new, has_queued, enqueue,
   begin_steer, steer_result, dispatch_queued, delivered_for_turn, settle) and
   `message_action` from `pub(super)` to `pub(in crate::native_worker)`. Do the same for
   `bounded_method` (machine/mod.rs:284). No behaviour change: every Codex machine test
   must pass unchanged.
3. In machine/mod.rs widen the re-export at :36 to
   `pub use handoff::{HANDOFF_PROMPT, HANDOFF_REPORT_HEADER, HANDOFF_TURN_SECS};`: the frozen
   integration test loom/tests/agy_acp_contracts.rs names the prompt, and `mod handoff;`
   stays private. Use `HANDOFF_PROMPT`, `HANDOFF_REPORT_HEADER`, `HANDOFF_TURN_SECS` from
   machine/handoff.rs:10-18 and `STARTUP_DEADLINE_SECS` (machine/mod.rs:40); the
   -32601 refusal text is the one protocol/policy.rs:28-29 uses.

## Wire shapes (captured from agy 1.6.0; restated, do not change)

Every frame loom sends carries `"jsonrpc": "2.0"` (the Codex builders in protocol/wire.rs
do not, so write ACP builders in acp/wire.rs).

```json
{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":1,"clientCapabilities":{},"clientInfo":{"name":"loom","version":"<client_version>"}}}
{"jsonrpc":"2.0","id":2,"method":"session/new","params":{"cwd":"<cwd>","mcpServers":[]}}
{"jsonrpc":"2.0","result":{"sessionId":"<session id>","models":{},"modes":{}},"id":2}
{"jsonrpc":"2.0","id":3,"method":"session/set_model","params":{"sessionId":"<s>","modelId":"gemini-helium-low"}}
{"jsonrpc":"2.0","result":{},"id":3}
{"jsonrpc":"2.0","id":5,"method":"session/prompt","params":{"sessionId":"<s>","prompt":[{"type":"text","text":"<text>"}]}}
{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"<s>","update":{"sessionUpdate":"tool_call","toolCallId":"call_1","status":"completed","kind":"edit","title":"File hello.txt"}}}
{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"<s>","update":{"sessionUpdate":"tool_call_update","toolCallId":"call_2","status":"completed","kind":"execute"}}}
{"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"<s>","update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"done"},"messageId":"step-5"}}}
{"jsonrpc":"2.0","result":{"stopReason":"end_turn","usage":{"inputTokens":15122,"outputTokens":188,"cachedReadTokens":17133,"cachedWriteTokens":0,"thoughtTokens":81,"totalTokens":32443}},"id":5}
{"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":"<s>"}}
{"jsonrpc":"2.0","method":"session/request_permission","params":{"sessionId":"<s>","toolCall":{"toolCallId":"call_3","kind":"execute"},"options":[{"optionId":"allow","name":"Allow","kind":"allow_once"},{"optionId":"deny","name":"Deny","kind":"reject_once"}]},"id":"1"}
{"jsonrpc":"2.0","id":"1","result":{"outcome":{"outcome":"selected","optionId":"deny"}}}
```

An unknown model id answers set_model with error -32602 "Unknown model ID: ...". A
session/cancel makes the running prompt answer `stopReason: "cancelled"`. A second
session/prompt sent while one runs pre-empts it: the first answers `"end_turn"`, the
second runs on. Other update kinds (agent_thought_chunk, usage_update,
available_commands_update, config_option_update, session_info_update) carry nothing the
machine uses.

## Behaviour (every rule here is required)

Startup
- `Start`: `ArmStartupDeadline`, send initialize. Initialize ok: send session/new with
  `config.cwd`. session/new ok: persist `ThreadStarted { thread_id: sessionId }` and send
  session/set_model with `modelId = "<model>-<effort>"`. set_model ok: send the task prompt
  (`config.task_text` as the one text block), persist `TurnStarted { turn_id }`, then
  `ArmDeadline`.
- An error answer at any startup step finishes Failed with "<method> failed: <message>"
  (e.g. "session/set_model failed: Unknown model ID: x"); a session/new answer without a
  string sessionId finishes Failed "session/new response missing sessionId".
- `StartupDeadline` before the task prompt is sent finishes TimedOut "startup deadline
  (120 s) passed before the agy session started" (format with STARTUP_DEADLINE_SECS);
  after that it is ignored. A `Cancel` during startup follows machine/turns.rs:160-177: no
  request yet finishes at once; otherwise the next startup answer finishes Cancelled
  "worker is closing" (after persisting ThreadStarted when that answer is session/new).

Prompts and turn ids
- Every session/prompt the machine sends (task, next turn, steer, hand-off) gets
  `turn_id = "p<json-rpc id>"` and a `TurnStarted` persist when it is sent. The machine
  keeps the prompts it sent and has not seen answered as an ordered list of slots, oldest
  first (see "Prompt slots"); the newest slot is the newest prompt, and an answered prompt
  that is not the newest was superseded.
- Report text: per slot, collect the text of `agent_message_chunk` updates whose content
  type is "text" into two buffers, `all` and `after_tool`. A `tool_call` or
  `tool_call_update` update starts `after_tool` afresh. The report of a prompt is its
  after-tool text when the trim is not empty, else all its text. Sending a new prompt resets
  nothing: a new slot starts with empty buffers and every older slot keeps its own.
- A prompt answer (Ok) always persists, in this order, `TurnCompleted { turn_id, status }`
  then, when the result has a `usage` object, `Usage { turn_id, model: config.model,
  effort: config.effort, input: inputTokens, cache_read: cachedReadTokens, cache_write:
  cachedWriteTokens, output: outputTokens, thought: thoughtTokens }` (a missing field is
  0). `status` is "superseded" for an answer to a prompt that is not the newest, else the
  `stopReason` string ("unknown" when absent).
- Superseded answer: the message whose steer prompt pre-empted it becomes Delivered
  (`MessageBook::steer_result(id, Ok(()))`, which names the steer prompt's turn id); it
  never stores a report and never finishes the run; its text and stop reason are kept as the
  held answer (see "Prompt slots").
- Newest answer, worker not closing:
  - `end_turn` with next-turn messages queued: send one prompt whose text blocks are the
    queued texts in order (`dispatch_queued`), persist its TurnStarted; those messages are
    marked Delivered (`delivered_for_turn` with the new turn id) when that prompt's answer
    arrives.
  - `end_turn` with nothing queued: `StoreReport { text, complete: true }` when the report
    is not empty, then finish Succeeded "turn completed".
  - `cancelled`: finish Cancelled "prompt cancelled".
  - any other stopReason: finish Failed "prompt ended <stopReason>".
  - error answer: finish Failed "session/prompt failed: <message>" for the task, next-turn
    and hand-off prompts (the hand-off text is the one listed under "Cancel, deadline,
    hand-off"); an error answer to a steer prompt follows "Prompt slots".

Prompt slots (steer, pre-emption and answer order; these rules replace any single
"previous prompt" bookkeeping)
- State: `slots` (at most MAX_PROMPTS_IN_FLIGHT = 4; each holds rpc id, turn id, kind Task |
  NextTurn | Steer { message_id } | Handoff, and its two text buffers), `held` (the stop
  reason and text of the latest prompt that answered while a newer one was outstanding),
  `finish` (a stored finish decision, below). A steer that would exceed 4 is Rejected "too
  many prompts in flight" and sends nothing.
- Frames that carry no prompt id (every `session/update`) belong to the OLDEST slot. agy
  writes one ordered stream and answers the pre-empted prompt before the pre-empting one runs,
  so a chunk that arrives before the older prompt's answer was written by it. Nothing is moved
  between slots afterwards. A frame with no slot (after finish, or before the task prompt) is
  dropped.
- An Ok answer for request R finds its slot (unknown R: ignore). It persists TurnCompleted and
  Usage once, then removes the slot:
  - a newer slot is outstanding: status "superseded"; the next slot, when it is a Steer,
    delivers its message; `held` becomes this answer's stop reason and text; nothing else.
  - this was the newest: the stop reason as status; a Steer slot's own message becomes Delivered
    if it is not yet terminal; then the newest-answer rules above run on this slot's text. When
    older slots are still outstanding and the rules would finish the run, do not finish: store
    the decision (`finish`), send nothing, `ArmGrace`; every later older answer persists
    TurnCompleted "superseded" and Usage, and the run finishes with the stored decision when
    the last older slot answered or on `GraceElapsed`. `Cancel` and `Deadline` while a
    decision is stored are ignored. A newest answer that sends the next-turn prompt needs no
    wait.
  - the newest answer clears `held`.
- An error answer for request R to a Steer slot removes the slot and calls
  `steer_result(message_id, Err(detail))`, which is a no-op when an older answer already made the
  message Delivered (exactly one terminal state per message). When the slot was the newest:
  other slots remain: the last of them is the newest again; none remain and `held` is set: run
  the newest-answer rules on the held stop reason and text without persisting TurnCompleted or
  Usage again, and an end_turn that finishes Succeeded gets the reason "turn completed (a steer
  prompt was refused: <message>)" when the refused message was already Delivered; none remain
  and nothing is held: finish Failed "session/prompt failed: <message>". An error for a steer
  slot that is not the newest only removes it.
- Delivery states: each message ends in exactly one of Delivered, Rejected, DeliveryUnknown
  (settle at finish, for a steer still Dispatching) or CancelledBeforeDelivery; the book's
  `steer_result` removes the entry, so a second call is a no-op. Every trace test below asserts
  the count per message id.

Text bounds
- Each buffer holds at most MAX_ACP_TEXT_BYTES = 1_048_576 bytes (the frame limit
  MAX_FRAME_BYTES), cut at a char boundary; later chunks add nothing and set the buffer's
  `truncated` flag. With 4 slots at most 8 MiB is ever retained. Without the cap many legal
  frames pass the 4 MiB record limit and `store::write_report` refuses the report
  (store.rs:179-181), which aborts the supervisor loop with an error instead of a settled report (supervisor/mod.rs:225).
- A report taken from a truncated buffer gets the line "\n\n[report truncated: loom kept the
  first 1048576 bytes]" appended (the constant's value formatted in) and is stored with
  `complete: false`; the run still finishes Succeeded, reason "turn completed (report
  truncated)". The after-tool buffer is chosen first, so a short final message after a huge
  tool-free preamble is stored whole and complete. The hand-off report applies the same marker
  inside "TIMED OUT: partial work\n\n<report>".

Messages
- `Delivery::Steer` while the newest prompt runs and the worker is not closing: persist
  Dispatching (`begin_steer(id, new turn id)`), send a session/prompt with the message
  text, persist its TurnStarted, add its Steer slot. Nothing about the running prompt is
  reset, so a later refusal can fall back to it. With no running prompt or while closing: Rejected "no
  active turn", as machine/messages.rs:164-177 does.
- `Delivery::NextTurn`: as machine/messages.rs:148-162 (queued; Rejected "worker is
  closing" while closing). Duplicate message ids are ignored (`is_new`).

Cancel, deadline, hand-off
- `Cancel { reason }` with a prompt running: persist `CancelRequested { reason }`, send the
  session/cancel notification once (no id), `ArmGrace`. The newest prompt's answer then
  finishes Cancelled with the cancel reason (any stopReason).
- `Deadline` with a prompt running and not closing: persist `DeadlineExpired`, send
  session/cancel, `ArmGrace`. When the newest prompt answers (it answers "cancelled"),
  send the hand-off prompt (`HANDOFF_PROMPT`) and `ArmHandoff`. Never send the hand-off
  before that answer: agy would pre-empt, and the cancelled prompt's answer could be read
  as the hand-off's.
- The hand-off prompt is matched by its request id. Its `end_turn` answer with a report
  stores `"TIMED OUT: partial work\n\n<report>"` with `complete: false` and finishes TimedOut
  "deadline expired; hand-off report stored"; an empty report finishes TimedOut "deadline
  expired; hand-off turn returned no text"; another stopReason "deadline expired; hand-off
  turn ended <stopReason>"; an error answer "deadline expired; hand-off turn refused:
  <message>"; `HandoffElapsed` "deadline expired; hand-off turn did not finish within 90
  s". These are the Codex texts of machine/handoff.rs:55-94.
- `GraceElapsed` while closing and no hand-off is running: finish with the closing outcome
  and reason, as machine/turns.rs:213-219.

Server requests and transport
- `session/request_permission`: answer with the first option whose kind is "reject_once"
  (outcome "selected", its optionId), or `{"outcome":{"outcome":"cancelled"}}` when none
  is; every other method gets error -32601 with the policy.rs text. Both persist
  `ServerRequestRefused { method }` through `bounded_method`. Never pick an allow option.
- `TransportClosed`: finish Failed "agy acp closed its output" (a closing worker keeps its
  closing outcome, as `Machine::end` does). This holds after startup as well: the frozen
  acp-start-sends-family-effort-model-id scenario continues past startup with
  `Input::TransportClosed` and expects the Failed teardown with that reason.
- Every finish settles the message book first (`MessageBook::settle`), as
  machine/mod.rs:164-175 does. After finishing, every input yields no action.

## Tests to add (acp/tests*.rs, beside the frozen contracts)

Steer and answer-order traces (acp/tests_steer.rs; names binding; each asserts the persisted
events, the stored report, the teardown and the count of terminal states per message id; a
helper `terminal_states(actions, message_id)` counts Delivered, Rejected, DeliveryUnknown and
CancelledBeforeDelivery):
- `refused_steer_keeps_the_older_prompts_partial_text`: chunk "Part one.", steer m1, chunk
  "Part two.", error answer to the steer prompt ("busy"), end_turn answer to the first prompt:
  report "Part one.Part two." complete, Succeeded, m1 has one terminal state, Rejected "busy".
  Fails for a machine that resets the buffers when it sends the steer.
- `queued_old_answer_delivers_the_steer_and_the_new_prompt_reports`: chunk "done.", steer m1;
  then, in wire order, chunk "tail.", the first prompt's end_turn answer (with usage), chunk
  "B text", the steer prompt's end_turn answer. TurnCompleted "superseded" for the first
  prompt, m1 Delivered with the steer prompt's turn id exactly once, report "B text" only,
  two Usage events, Succeeded.
- `late_refusal_reapplies_the_held_answer`: the same start, then the steer prompt answers
  with an error after the first prompt's end_turn answer: m1 stays Delivered with no Rejected
  event, the stored report is the first prompt's text, complete, Succeeded with the reason
  naming the refused steer, and the first prompt's Usage was persisted once.
- `two_rapid_steers_deliver_in_order`: steer m1, steer m2 before any answer, then answers for
  the first, second and third prompt: m1 Delivered with the second prompt's turn id, then m2
  Delivered with the third's, three TurnCompleted and three Usage events, report from the
  third prompt only.
- `refused_middle_steer_hands_the_older_answer_to_the_next`: steers m1 and m2, the first steer
  prompt errors while the first prompt is unanswered: m1 Rejected; the first prompt's answer
  then delivers m2; the last prompt finishes the run.
- `newest_answer_before_an_older_one_waits_for_it`: the steer prompt answers end_turn before
  the first prompt: Delivered for m1, no Teardown, an ArmGrace; the first prompt's later answer
  persists TurnCompleted "superseded" and Usage and then the run finishes Succeeded with the
  steer prompt's report. A variant ends with `GraceElapsed` instead of the older answer and
  finishes with the same decision.
- `steer_beyond_four_prompts_in_flight_is_rejected` and
  `finish_with_an_unresolved_steer_marks_delivery_unknown` (cancel while a steer is
  Dispatching: its only terminal state is DeliveryUnknown).

Text bounds (acp/tests_limits.rs; names binding):
- `many_legal_chunks_beyond_the_cap_keep_a_bounded_report`: twelve 512 KiB chunks (6 MiB, each
  a legal frame) then an end_turn answer: the stored text is at most MAX_ACP_TEXT_BYTES plus the
  marker, ends with the marker, `complete` is false, the finish is Succeeded "turn completed
  (report truncated)", and a `#[cfg(test)]` accessor `retained_text_bytes()` never exceeds the
  cap per buffer while the chunks arrive. Fails for unbounded accumulators.
- `a_short_final_message_after_a_huge_preamble_is_complete`: 3 MiB of chunks, a tool_call,
  then "Final.": the report is "Final." and `complete` is true.
- `hand_off_report_over_the_cap_is_truncated_and_incomplete`: the deadline path with the same
  chunks stores "TIMED OUT: partial work" plus the truncated report and the marker.

Also:

An Ok answer with `stopReason: "max_tokens"` finishes Failed with a reason that contains
`max_tokens` and stores no report (no contract covers this one: it is yours to prove).
Startup error at each step; startup deadline before and after the prompt; a steer refused
by an error answer leaves the older prompt running and finishing the run; next-turn
messages sent after end_turn and delivered on that prompt's answer; duplicate message id;
cancel during startup; grace elapsing after cancel and after deadline; hand-off timer;
permission request without a reject option; report fallback to all text when nothing
follows the last tool call; a late frame after finish. Copy the helper style of
loom/src/native_worker/machine/test_support.rs:1-160 into an acp test helper file.

## Traps

- doc/loom/knowledge/mistakes/codex-worker-briefing.md, "A New Journal Event the Real
  Supervisor Refused": you persist `Usage` and `TurnCompleted` status "superseded"; W0
  added the variant and W2 chains a scripted run through the real store.
- doc/loom/knowledge/architecture/codex-concurrency.md, "Supervisor, Runner and
  Settlement": the supervisor applies actions in order and stops on Teardown; persist
  before finishing.

## Checks

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::acp
cargo test --manifest-path loom/Cargo.toml --lib native_worker::machine
cargo test --manifest-path loom/Cargo.toml --lib native_worker::protocol
cargo test --manifest-path loom/Cargo.toml --test agy_acp_contracts
```

## Report

Files changed, test results, every rule above you could not meet and why, and any frame
shape the contracts assume that differs from the list above.
