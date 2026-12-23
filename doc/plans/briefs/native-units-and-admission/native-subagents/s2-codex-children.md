Read `doc/plans/briefs/native-units-and-admission/common.md` (section "Stage `native-subagents`", NS1 to NS9, SK7, DP6) and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/native-subagents/skeleton-surface.md`.

# native-subagents / s2-codex-children

Lane: codex sol, effort high; common.md rule 13 binds you, about 30 minutes. Starts with s1, s3, s4, s5 and s6. Why: a reducer over Codex child-thread notifications that no capture shows, beside the parent's interrupt and hand-off state; the deadline order of NS9 must hold against `Handoff`.

Statements about the repository were read at 62beb743c. Read each file again at the stage base and anchor every edit by symbol name or an `rg -F` sentinel, never by line number. Every provider form below is a claim from the provider's documentation, read on 2026-12-20 and never observed, unless its section names the program version it was read at: every fixture you build from a claim carries the comment `// constructed from <source>, 2026-12-20; not observed`, and carries each field's real forms where the reader meets them: present, explicit `null` and absent (an explicit `null` reads as absent; `doc/loom/knowledge/mistakes/refactor-stragglers.md`, "Shared parsers need real source and provider forms"). The first real capture is the user's `loom subagents probe`; where it differs, the gate fails closed (NS4). Nothing you write caps, delays or waits for work.

## Goal

NS5, NS8 and NS9 for Codex. A notification of another thread on the worker's stream is a child's: its start and end are journaled as `NativeEvent::Child`, its throttle error or throttled failed turn is marked as the parent's (TH1), and at the deadline each live child turn is interrupted before the parent's. The parent's turn bookkeeping, its report, its deadline and its outcome do not change. A foreign-thread notification that is none of these changes nothing.

## Files you own

- `loom/src/native_worker/machine/children.rs` (created by the skeleton; you write `Children`'s fields and the bodies of `on_notification` and `live_turns`; `child_id` and `child_title` stay as they are)
- `loom/src/native_worker/machine/children_tests.rs` (new; declare it in `children.rs`: `#[cfg(test)] #[path = "children_tests.rs"] mod tests;`)
- `loom/src/native_worker/machine/tests.rs` (one test edited, below; no other stage edits this file)

Remove the `Inert: ... replaced by stage native-subagents.` doc line of every body you write: the plan's leftover search is `rg -n "replaced by stage" loom/src loom-hooks`.

Read only: `machine/mod.rs`, `machine/turns.rs` (the skeleton's two call sites; stage throttle-signals' worker t2 edits other parts of it), `machine/test_support.rs`, `protocol/wire.rs`, the contract file `machine/children_contract_tests.rs`.

## Read first

- `turns.rs::on_notification`: returns nothing unless `State::InTurn`; then the skeleton's call `self.children.on_notification(self.thread_id.as_deref(), method, params, no_throttle_marker)` (stage `throttle-signals` puts `classify_text` there; leave the argument as you find it); `Some(actions)` is returned as is, `None` falls to the arms that guard on the parent's thread id. `on_deadline`: the skeleton's loop sends `turn/interrupt` for each `(thread, turn)` of `live_turns()` before `interrupt_and_grace`.
- `protocol/wire.rs::parse_notification`: `TurnStarted { thread_id, turn_id }` (from `/threadId`, `/turn/id`), `TurnCompleted { thread_id, turn_id, status, error }` (`/turn/status`, `/turn/error/message`), `Error { thread_id: Option, message, will_retry }` (`/threadId`, `/error/message` required, `willRetry` default false), `ItemCompleted`, `Other`.
- `machine/tests.rs::notification_for_another_thread_is_ignored`: on `thread_ready()` it asserts that `turn_started("other", "t1")`, `agent_item("other", ..)` and `turn_completed("other", "t1", "completed")` give no action. Two of the three now journal a child.
- Throttle-signals (stage beside yours, worker t2) adds an `Error` arm that marks an error with no `threadId` or the parent's, and pins `an_error_of_another_thread_is_ignored`: an error of a thread nothing announced gives no action. Your rule below keeps that true.

## What is known of Codex

Read in the app-server schema Codex 0.179.0 generates (`codex app-server generate-ts`), 2026-12-23:

- `thread/started` carries `thread`, with `id`, and as strings or `null` `parentThreadId`, `name`, `agentNickname`, `agentRole`; `preview` is a string, usually the thread's first user message, and may be empty.
- `turn/started` and `turn/completed` carry `threadId` and `turn` (`id`, `status` one of `completed`, `interrupted`, `failed`, `inProgress`, `error` an object with `message` or `null`). `error` carries `threadId`, `turnId`, `willRetry` and `error.message`. `turn/interrupt` takes `threadId` and `turnId`.

Not observed, and confirmed by the probe: that with subagents on, a child's notifications reach the worker's own connection with the child's `threadId`.

## The change (`children.rs`)

`Children` holds `BTreeMap<String, ChildThread>` keyed by child id, `ChildThread { live: bool, turn: Option<String>, titled: bool, parent: Option<String> }`. `on_notification(parent, method, params, classify)`:

1. The thread named: `/thread/id` for `thread/started`, else `/threadId` (a string; `null` or absent is no thread). No thread, `parent` is `None`, or the thread equals `parent`: return `None`.
2. The id fails `child_id`: return `Some(vec![])` (dropped, as today).
3. By method, for a valid foreign id `c`:
   - `thread/started`: the title is `child_title` of the first of `/thread/name`, `/thread/preview`, `/thread/agentRole`, `/thread/agentNickname` that is a string and not empty; `null`, absent and empty are skipped. The parent is `/thread/parentThreadId` when it is a string that passes `child_id` and is neither the worker's own thread nor `c`; else `None` (`null`, absent, or a child of the worker itself). Unknown `c` → insert live, persist `Child { id: c, title, parent, live: true }`. Known `c` that lacks a title or a parent this notification gives → keep it and persist `Child { id: c, title, parent, live: <its live flag> }`; otherwise nothing.
   - `turn/started` (`TurnStarted`): set `turn`; persist `Child { live: true }` when `c` is unknown or not live; mark live.
   - `turn/completed` (`TurnCompleted`, statuses `completed`, `failed`, `interrupted`; any other status: nothing): first, when status is `failed` and `error` is `Some(m)` and `classify(None, m)`: `Persist(Throttled { will_retry: false })`; then, when `c` is unknown or live, persist `Child { live: false }`; clear `turn`, mark not live (insert when unknown).
   - `error` (`Error`) of a known `c`: `classify(None, message)` → `Persist(Throttled { will_retry })` with the notification's own `willRetry`; nothing else. Of an unknown `c`: nothing (no evidence it is a child; keeps t2's pin).
   - anything else: nothing.
   Return `Some(actions)`. Never `Teardown`, never `StoreReport`, never a timer.
   A `Child` event of `turn/started` or `turn/completed` carries `title: None` and `parent: None`: the fold keeps what it has. A further turn of an ended child makes it live again (`Child { live: true }`), and it ends again with that turn.
4. `live_turns()`: `(id, turn)` for every live child with a turn, in id order.

Keep every function under 50 lines (split per method into private helpers).

## Tests (`children_tests.rs`, `use super::*; use serde_json::json;`; a fake classifier `fn fake(_: Option<&str>, text: &str) -> bool { text.contains("429") }`)

Drive `Children` directly with `Some("th-1")` as parent:

- `a_parent_or_threadless_notification_is_not_a_child`: `turn/started` of `th-1`, an `error` without `threadId`, one with `"threadId": null`: each `None`.
- `a_child_turn_journals_start_then_end`: `turn/started` th-c c1 → `[Child{th-c, live true}]`; again → `[]`; `turn/completed` th-c c1 completed → `[Child{th-c, live false}]`; `live_turns()` empty; `turn/started` th-c c2 → one `Child` with live true again.
- `thread_started_names_a_child_once`: `thread/started` with `thread.id` th-c twice → one `Child` live.
- `thread_started_names_the_child_that_started_it`: `parentThreadId` th-c on th-d → `parent: Some("th-c")`; `th-1` (the worker), `null` and absent → `None`; th-d known from `turn/started`, whose `thread/started` then names th-c → one more `Child` with that parent.
- `title_comes_from_the_first_named_field`: `name` null with `preview` "List the files" → that title; `preview` "" with `agentRole` null and `agentNickname` "Ada" → "Ada"; none present → `None`; a child known from `turn/started` whose `thread/started` then names one → one more `Child` with the title and `live: true`.
- `a_throttled_child_failure_marks_before_the_end`: after a start, `turn/completed` failed with `error.message` "429 Too Many Requests" → `[Throttled{false}, Child{false}]`; with `"error": null` and with `error` absent → `[Child{false}]` only.
- `a_known_childs_error_keeps_will_retry`: `willRetry` true, `null` and absent give `Throttled{true}`, `Throttled{false}`, `Throttled{false}`; a non-matching message gives `[]`.
- `an_unknown_threads_error_changes_nothing`: `Some(vec![])`.
- `an_invalid_child_id_is_dropped`: `threadId` of 129 bytes, or holding a space → `Some(vec![])`.
- `noise_of_a_child_changes_nothing`: `item/completed`, `item/started`, `future/method` with a child's `threadId` → `Some(vec![])`, `live_turns` unchanged.
- `live_turns_lists_running_children`: two children started, one completed → only the other, with its turn.

Through `Machine` (`super::super::test_support::*`): `a_childs_turn_does_not_touch_the_parents`: `active()`, child turn started and completed, then `turn_completed("th-1", "t1", "completed")` tears down `(Succeeded, "turn completed")`. `the_deadline_interrupts_children_first`: `active()`, child th-c turn c1 started, `Input::Deadline`: the first `turn/interrupt` sent names th-c c1, the second th-1 t1, then `ArmGrace`.

Edit `machine/tests.rs`: rename `notification_for_another_thread_is_ignored` to `notification_for_another_thread_changes_no_parent_state`; its `turn_started("other", ..)` and `turn_completed("other", ..)` now assert `persisted(..)` equals one `Child` event each (live true, then false) and no `Send` or `Teardown`; the `agent_item` assertion and `!is_finished()` stay. Report it as an intended integrity event.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::machine
rustfmt --edition 2021 --check loom/src/native_worker/machine/children.rs loom/src/native_worker/machine/children_tests.rs loom/src/native_worker/machine/tests.rs
```

`native_worker::machine::children_contract_tests` and stage throttle-signals' `tests_throttle` run in that filter; report their results. The reducer passes the inert `no_throttle_marker` in your worktree (or `classify_text`, a stub, once stage `throttle-signals` merged first), so a test never drives a failed or error notification through `Machine` to see a throttle mark: drive those through `Children` with the fake instead.

## Traps

- Never touch the parent's `turn_id`, `done_turns`, `report` or state: you only see `parent`.
- The skeleton's call sits after the `InTurn` guard: a child notification before the parent's thread started is dropped, as today.
- Persist `Throttled` before the `Child` end, as the parent's mark precedes its end.

## Report

Files and line counts; checks and results; the integrity event; lines added and deleted outside tests (about +110); sentences made false: none in doctrine.
