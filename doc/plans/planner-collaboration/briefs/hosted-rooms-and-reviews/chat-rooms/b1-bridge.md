# chat-rooms B1: the bridge in hosted mode

Read `doc/plans/planner-collaboration/briefs/hosted-rooms-and-reviews/common.md` first, then the
plan's D4, D6 and D9, then every `interface-drift:` memory (`loom memory list`); landed names win.
Knowledge: `doc/loom/knowledge/architecture/planning-session-bridge.md` sections Delivery;
Interrupt, end, teardown; Recovery; Chat model. You own `loom/src/plan_session/bridge/**`,
`loom/src/plan_session/model/mod.rs` and `loom/src/plan_server/live/disk/**` (plan 2's turn
attribution) and nothing else. Load the `loom-rust` and `loom-concurrency` skills.

Solo behaviour does not change at all: every existing bridge test keeps passing unedited, and
`enable_rooms` is the only switch. CONTRIBUTING.md's rules on `anyhow` context, no `unwrap` in
production code, `#[serial]` and `TempDir` apply; CLAUDE.md's 400-line file and 50-line function
limits apply (`cargo test --test maintainability`; no new baseline rows).

## Before coding

`loom map --outline` `start.rs`, `flow.rs`, `flow_state.rs`, `turns.rs`, `recovery.rs`,
`fetches.rs`, `stopping.rs`, `session.rs` and `mod.rs`; read `reserve` (`start.rs`), `deliver_step`
and `take_paste` (`flow.rs`), `on_idle` (`driver.rs`), `begin_turn`/`end_turn` (`turns.rs`), the
interrupt, end and teardown paths, and recovery. Read `tests_queue.rs`, `tests_lifecycle.rs` and
`harness.rs` for how tests drive a fake host. Then read plan 2's landed `TurnPins::before_turn`
call in `deliver_step` and its `TurnFiles` in `loom/src/plan_server/live/disk/`.

## What to build

1. **`Bridge::enable_rooms(&self, turn_cap: u32)`.** Stores `rooms: Option<RoomsMode { turn_cap }>`
   in the bridge's inner state. Never called in solo mode; `BridgeConfig` and its struct literals
   stay unchanged.
2. **Several chats.** In `reserve`, when rooms mode is on, an authoring or drafting session no
   longer refuses because another chat session is active; the summary-session rule stays as it is.
   With rooms off, `reserve` returns `BridgeError::Busy("a chat is running")` exactly as today.
3. **The turn gate** (new file `gate.rs`, `TurnGate` held in the bridge as `turn_gate`):
   - `try_take(&mut self, session: &str) -> bool` is called in `deliver_step` just before a queued
     user message is pasted (`turn_gate.try_take(` is a wiring check). Openings and closing
     messages are pasted without a slot: an opening carries the session's first turn only when
     rooms mode hands a continuation opening, in which case it takes a slot too (read how the
     opening is pasted and gate that path the same way).
   - A delivery that cannot take a slot stays in the session's queue, its session id goes to the
     back of `waiting` (once), and `BridgeEvent::Waiting { session, waiting: true }` is published;
     when it later gets a slot, `Waiting { waiting: false }`.
   - The slot is released exactly once when the turn ends: main `Stop`, `StopFailure`, interrupt,
     delivery timeout, session failure, end and teardown. On release the oldest waiting session
     whose delivery is due is woken by the driver's next tick.
   - Summary sessions take a slot for each delivered turn as chats do. Codex summary rebuilds do
     not use the bridge and are not counted.
   - `Bridge::turn_slots(&self) -> TurnSlots { cap: Option<u32>, running: Vec<String>,
     waiting: Vec<String> }`; `cap` is `None` with rooms off and the gate is inert there.
4. **Several running turns in attribution (D9).** Plan 2's `TurnFiles` and the
   `TurnEnded`/`ClaudeTurn` events must hold one entry per running turn key
   (`<session id>/<turn id>`); read plan 2's code and make the map keyed by turn key where it
   assumes one. Leave `asker: None` in what you emit; the room server fills it.
5. **Hosted recovery (D6).** With rooms mode on at start, recovery ends every surviving planning
   session whose process identity it verified, through the existing teardown, without delivering a
   closing message, and returns every pending input as today. An unverified process is never
   killed (keep the identity rule). Publish what it did as today's events so the room server can
   mark turns (the room server's `restart::recover` reads the records, not the bridge).
6. **Hosted fetch cards.** With rooms mode on, a `WebFetch` permission card is built with
   `listable: false`, so the card offers no "Always allow"; `AllowFetchHost` is refused with
   `BridgeError::Refused("not available on a shared planner")` (use the landed error variant that
   fits; record a memory if you add one).

## Tests

`loom/src/plan_session/bridge/rooms_contract_tests.rs` is written by the stage's main agent; you
declare it with `#[cfg(test)] mod rooms_contract_tests;` in `mod.rs` and make it pass. Add
`tests_rooms.rs` covering: the slot released once on each end path (Stop, StopFailure, interrupt,
delivery timeout, failure, end, teardown); FIFO order across three waiting sessions; a summary turn
counted; a continuation opening gated; recovery with rooms on sends no closing message; the
fetch card without "Always allow". Names `test_<action>_<condition>`.

## Done when

`cargo test --manifest-path loom/Cargo.toml --lib plan_session::bridge::` and
`--lib plan_server::live::` pass; clippy clean; no file over 400 lines. Report the exact public
items you added and every place you changed a solo path (expected: none).
