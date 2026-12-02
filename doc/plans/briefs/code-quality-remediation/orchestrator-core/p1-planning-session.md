# orchestrator-core / P1: planning session paste Enter, shared tmux control, owner watch trait name, Flow groups

Tier: sonnet. Wave 1, beside C1, C2 and C3 (disjoint files). Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal

Four small changes in the planning session. The Enter that submits a paste becomes a per-session deadline the bridge's driver honours on a later tick, instead of a detached `loom-paste-enter` thread that sleeps 150 ms: no thread outlives the bridge, and no session's paste delay holds up another session's tick. `tmux_io::run` uses the shared `run_tmux_control` instead of rebuilding it. The trait `plan_session::owner_watch::OwnerProbe` stops sharing a name with `commands::subagents::wait::lease::OwnerProbe`. The 23-field bridge `Flow` struct is split into four groups.

## Files owned

- `src/plan_session/bridge/**` (create `src/plan_session/bridge/flow_state.rs`)
- `src/plan_session/tmux_io.rs`, `src/plan_session/tmux_host.rs`, `src/plan_session/owner_watch.rs`
- `src/plan_session/tmux_io_tests.rs` (one added line in `a_long_paste_reaches_the_pane_and_teardown_removes_the_socket`; nothing else)
- `tests/plan_redesign_contracts.rs` (the `use` line importing `OwnerProbe` and the `impl OwnerProbe for World` line; nothing else).

The pressure driver under `src/plan_server` and the other `SessionHost` implementations there (`plan_server/chat/tests.rs`, `plan_server/guidance/tests/install.rs`, `plan_server/summaries/rebuilds/tests_alive.rs`) belong to other units; do not edit them. The new host method has a default body so they compile unchanged.

## Read only

`src/orchestrator/terminal/tmux/mod.rs` (`tmux_control_command`, `run_tmux_control`). `run_tmux_control` is already `pub(crate)` there (the orchestrator changed it before this wave; the unit running beside you also edits that file and does not change its signature): `fn run_tmux_control(args: &[&str], timeout: Duration, operation: impl Into<String>) -> Result<std::process::Output>`. If `rg -n 'pub\(crate\) fn run_tmux_control' src/orchestrator/terminal/tmux/mod.rs` finds nothing, report it and finish the other steps. Never edit that file. `src/plan_session/tmux_io_tests.rs` shows what the paste tests expect.

## Start from

`paste_text`, `enter_after_paste`, `run` in `tmux_io.rs`; `SessionHost` in `bridge/host.rs`; `deliver_step`, `take_paste` and `Session::pasted` in `bridge/flow.rs`; `opening_step` in `bridge/opening.rs` (it already presses Enter from the driver); `tick_session` in `bridge/driver.rs`; `Call` and `FakeHost` in `bridge/fake_host.rs`; `OwnerProbe`, `SessionOwnerProbe`, `FakeProbe` (test module) in `owner_watch.rs`; `Flow` and `Session` in `bridge/session.rs`.

## Steps

1. Paste Enter, scheduled on the bridge. The driver visits sessions one after another every tick, so a sleep on the driver thread would hold every other session for 150 ms per paste; the Enter is therefore a deadline, not a sleep.
   - `tmux_io.rs`: delete `enter_after_paste` and the thread. `paste_text` ends after `paste-buffer` and presses nothing; its doc comment says the caller submits the paste. Move `ENTER_AFTER_PASTE` (150 ms, with its doc comment on why the Enter must trail the paste) to `bridge/flow.rs` as `pub(super) const`.
   - `bridge/host.rs`: `SessionHost::deliver` documents "paste `text`; the bridge submits it with `submit_paste`". Add `fn submit_paste(&self, _socket: &str, _target: &str) -> anyhow::Result<()> { Ok(()) }` with a doc comment ("press the Enter that submits the paste `deliver` placed"); a default body, as `press_enter` has, so the test hosts under `src/plan_server` compile unchanged. `tmux_host.rs` implements it as `tmux_io::press(socket, target, "Enter")`.
   - `bridge/fake_host.rs`: add `Call::SubmitPaste(String)` (doc: the Enter that submits one paste) and implement `submit_paste` to log it. `Call::Deliver`'s doc comment becomes "one paste; its Enter is the following `SubmitPaste`". `Call::PressEnter` keeps meaning a further Enter without a paste, so every existing count of `PressEnter` and every `delivered(..)` list stays as it is.
   - `Delivery` (step 4) gains `enter_due: Option<Instant>`. `Session::pasted` sets it to `Instant::now() + ENTER_AFTER_PASTE` when the paste succeeded and leaves it `None` on a failed paste. `take_paste` returns `None` while `enter_due` is `Some`, so a session's next paste never reaches the pane before the previous paste's Enter.
   - Add `Bridge::enter_step(id)` in `flow.rs`, called in `tick_session` right before `deliver_step`: under the session lock, when the phase is `Live` and `enter_due` has passed, take it (`Option::take`) and claim the socket and target; outside the lock call `host.submit_paste`. A failed Enter is only logged (`tracing::warn!(session = %id, %error, "cannot submit the paste")`), as today: the missing `UserPromptSubmit` times the delivery out and `opening_step` presses again for an opening. A session that leaves `Live` before the deadline drops it with the session; nothing runs after the bridge stops.
   - The Enter now follows its paste after 150 ms rounded up to the next driver tick, never sooner than 150 ms.
   - Tests, in a new file `src/plan_session/bridge/tests_paste_enter.rs` (declared in `bridge/mod.rs` beside the other test modules), on the `Harness` with the fake host: `each_paste_is_submitted_once_after_the_pause` (one sent message: `Deliver`, then exactly one `SubmitPaste` for that socket, logged no sooner than 150 ms after the `Deliver`); `a_waiting_enter_does_not_hold_another_session` (two sessions each sent one message while the driver runs: in `host.calls()` both `Deliver` calls precede the first `SubmitPaste`, and each socket gets exactly one `SubmitPaste`); `a_second_paste_waits_for_the_first_enter` (two messages queued on one session: the second `Deliver` comes after the first `SubmitPaste`); `an_ended_session_gets_no_pending_enter` (end or tear down a session within 150 ms of its `Deliver`: no `SubmitPaste` for that socket is ever logged, checked 500 ms later). Read `tests_queue.rs` and `tests_opening.rs` for how a test sends a message and waits.
   - `tmux_io_tests.rs`: `a_long_paste_reaches_the_pane_and_teardown_removes_the_socket` relied on `paste_text` sending the final Enter. Add `press(&socket, "plan-io", "Enter").unwrap();` right after its `paste_text(..)` call (import `press` with `paste_text`) and change nothing else; its assertions stay.
2. Shared control command. In `tmux_io.rs::run`, replace the `tmux_control_command(&full)` plus `run_bounded_output(..)` pair with `run_tmux_control(&full, TMUX_IO_TIMEOUT, operation.clone()).with_context(|| operation.clone())?` (import `crate::orchestrator::terminal::tmux::run_tmux_control`). `load_buffer` keeps `tmux_control_command` because it sets stdin on the command before running it; keep its `run_bounded_output` call. Drop imports that become unused.
3. Trait name. In `owner_watch.rs` rename the trait `OwnerProbe` to `OwnerWatchProbe` (keep `SessionOwnerProbe`, which implements it, and every method). Update `run(probe: &mut dyn OwnerWatchProbe, ..)`, the impl, the test `FakeProbe` impl and doc comments. In `tests/plan_redesign_contracts.rs` change only the import and the `impl` line. The other trait (`commands/subagents/wait/lease.rs`) keeps its name.
4. Flow groups. Create `bridge/flow_state.rs` (declare `mod flow_state;` in `bridge/mod.rs`) and move `Flow` out of `session.rs` into it, with the new groups below, each `#[derive(Default)]` and `pub(super)` with `pub(super)` fields, and each field keeping its doc comment. Import `Opening`, `Queued`, `Delivering`, `Request`, `EndPlan`, `EventKey` and the other field types from `super::session`. `Session::flow` keeps the type `Flow` (`session.rs` imports it from `flow_state`).
   - `Flow { delivery: Delivery, turn: TurnState, ending: Ending, requests: RequestBook, counter: u64, applied: HashSet<EventKey>, background_changed: bool, pending_saved: Vec<String> }`
   - `Delivery { opening, queue, delivering, undelivered, awaiting_record, paused, quiet_until, skip_delivery, enter_due }` (`enter_due` is new, step 1)
   - `TurnState { id: Option<String> (was `flow.turn`), prompted, press_pending, pressed, changed }`
   - `Ending { plan: Option<EndPlan> (was `flow.end`), close_ready, closing_stopped }`
   - `RequestBook { by_id: BTreeMap<String, Request> (was `flow.requests`), recovered, fetch_grant }`
5. Rewrite every access across `bridge/**`, tests included (run `rg -n '\bflow\.' src/plan_session/bridge` first and rewrite every hit), with one scripted pass so no field is rewritten twice: a `perl -pi -e` over the files that maps `\bflow\.(\w+)\b` through a table (`opening`, `queue`, `delivering`, `undelivered`, `awaiting_record`, `paused`, `quiet_until`, `skip_delivery` to `delivery.<name>`; `turn` to `turn.id`; `prompted`, `press_pending`, `pressed`, `changed` to `turn.<name>`; `end` to `ending.plan`; `close_ready`, `closing_stopped` to `ending.<name>`; `requests` to `requests.by_id`; `recovered`, `fetch_grant` to `requests.<name>`; every other name unchanged). Run `cargo fmt` on the touched files, then `cargo check --lib` and fix what remains by hand. Test code cannot be compiled in your wave (see Proof), so scan it instead: `rg -n '\bflow\.(opening|queue|delivering|undelivered|awaiting_record|paused|quiet_until|skip_delivery|prompted|press_pending|pressed|changed|close_ready|closing_stopped|recovered|fetch_grant|end)\b' src/plan_session/bridge` and `rg -n 'flow\.(turn|requests)([^.]|$)' src/plan_session/bridge` must find nothing.
6. Stale knowledge. `doc/loom/knowledge/architecture/planning-session-bridge.md`, section `## Delivery`, says the Enter comes from a short-lived `loom-paste-enter` thread and that the driver thread never sleeps. Record: `loom memory note "stale-knowledge: architecture/planning-session-bridge.md#Delivery claims the paste Enter comes from a detached loom-paste-enter thread; the tree pastes without an Enter (plan_session/tmux_io.rs::paste_text), sets Delivery::enter_due 150 ms ahead, and the driver's enter_step presses it through SessionHost::submit_paste on the first tick after the deadline; a session's next paste waits for that Enter, and the driver thread still never sleeps. Correction: <the corrected sentence>"`. Run `rg -n 'OwnerProbe' ../doc/loom/knowledge` and, if a file other than a mistakes file names `plan_session::owner_watch::OwnerProbe`, record a second note naming the new trait name `OwnerWatchProbe`. Never edit a knowledge file.

## Traps

- `flow.turn` becomes `flow.turn.id`; a global replace of `turn` into a group name would also hit `turns.rs` identifiers. The `\b` anchored table above does not.
- `flow.requests` before and after: `flow.requests.get(..)` becomes `flow.requests.by_id.get(..)`; the `recovered` map is a sibling in `RequestBook`, not inside `by_id`.
- `tmux_io::check` treats any stderr output with exit 0 as a failure (recorded in `mistakes/tmux-backend.md`: tmux reports some failures that way); keep `run` on that path.
- Existing tests count `Call::PressEnter` (the opening's re-press) and read `delivered(..)`. The scheduled Enter is `Call::SubmitPaste`, a separate variant, so none of those counts or lists changes; an existing assertion that would need a new value means the Enter went through `press_enter` by mistake.
- Never sleep on the driver thread and never start a thread for the Enter.
- `plan_session/bridge/session.rs` stays under 400 lines after `Flow` leaves it; `flow_state.rs` holds the five structs only.
- The size ledger has no row for any file under `src/plan_session` or for `tests/plan_redesign_contracts.rs`, so `Flow` moving out of `session.rs` carries none.

## Done when

- `rg -n 'loom-paste-enter|enter_after_paste' src` finds nothing, and `rg -n 'thread::sleep' src/plan_session/tmux_io.rs src/plan_session/bridge --glob '!*tests*'` finds no new line.
- `rg -n 'submit_paste' src/plan_session/bridge/flow.rs src/plan_session/tmux_host.rs` finds the call and the implementation.
- `rg -n 'OwnerProbe' src/plan_session tests` finds only `SessionOwnerProbe` and `OwnerWatchProbe`.
- `Flow` has eight fields; `Delivery` has nine, every other group at most eight.

## Proof

The frozen contract `src/orchestrator/core/tick_state_contract_tests.rs` is compiled into the library's test target and names `TickStates`, which a later unit creates. Until that unit returns, `cargo check --all-targets`, `cargo build --all-targets` and every `cargo test --lib` fail on that file. You cannot fix that and must not try: never create, stub or alias `TickStates` or any item outside your files, and never edit a contract file. `tests/plan_redesign_contracts.rs` is a separate test target and builds now:

```bash
cargo check --lib
cargo check --test plan_redesign_contracts
cargo clippy --lib -- -D warnings
```

`cargo test --lib plan_session::` (including `bridge::tests_paste_enter` and the tmux-backed `tmux_io_tests`) runs after the last wave; the main agent runs it. In your report say that it was not run and why.
