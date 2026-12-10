# S1: the bridge runs rooms mode for solo

Where this brief and the plan differ, the plan is right.

Role: `loom-senior-software-engineer`. Read `common.md` in this directory first.

## Problem

`loom/src/plan_session/bridge/` has two modes. Without `enable_rooms` it runs one chat
(`inner.chat`, `Out::Delta`, `check_capacity` answers `Busy("a chat is running")`); with it,
several sessions run and each publishes to `subscribe_chat_sessions`. After this stage solo
calls `enable_rooms` too. Some behaviour solo depends on lives in the non-rooms branches. Your
job is to keep every such behaviour that the plan keeps, as an explicit `BridgeConfig` option,
so that nothing solo needs depends on rooms mode being off.

A stop is already one path in both modes: `stopping.rs` `drain` ends every live session at once
with a closing write (`EndCause::Draining`; a pressure session is torn down) and waits one bound
(`final_write_bound` plus slack, about 605 seconds) for all of them. A closing write takes no
turn slot. Do not change `drain`. The one mode test on these paths is in `recovery.rs`.

## Files you own

```text
loom/src/plan_session/bridge/**
loom/tests/plan_session_bridge_core_contracts.rs
loom/tests/plan_session_bridge_core_contracts/**
loom/tests/plan_session_bridge_runtime_contracts.rs
loom/tests/plan_session_bridge_runtime_contracts/**
loom/tests/plan_session_bridge_e2e.rs
loom/tests/plan_session_bridge_e2e/**
loom/src/plan_server/concept/tests_rebuilds.rs
```

`loom/src/plan_server/summaries/rebuilds/tests_bridge.rs` is W1's: W1 sets both fields in its
literal.

Do not delete the single-chat API in this stage (`inner.chat`, `Out::Delta`, `subscribe_chat`,
`chat_snapshot`, `chat_session_id`, `last_chat_owner`, the busy branch): the `server-cleanup`
stage does, once the web app has moved. `enable_rooms` keeps its signature and its zero-cap
warning in this stage; L1 never passes it zero on a solo planner.

## Steps

1. First edit, before anything else: add the pinned items of `common.md`: `EndCause::Paused`,
   `BridgeConfig.closing_write_on_recovery`, `BridgeConfig.standing_host_grants`,
   `Bridge::skip_closing_write(&self, sessions: Vec<String>)`,
   `Bridge::pause_authoring(&self, reason: &'static str) -> Vec<String>` and
   `Bridge::resume_authoring(&self)`. `BridgeConfig` has no `Default` and
   every construction is a full literal, so set both fields to `true` (solo's value) in every
   literal you own:
   - `bridge/harness.rs` and `bridge/before_turn_contract_tests.rs`;
   - `loom/tests/plan_session_bridge_e2e.rs` and every literal under
     `loom/tests/plan_session_bridge_*/**` (among them
     `plan_session_bridge_runtime_contracts/support.rs`);
   - `loom/src/plan_server/concept/tests_rebuilds.rs`.

   L1 sets both fields from `!ctx.is_hosted()` in `plan_server/chat/config.rs` and in
   `collab/rooms/test_host.rs`; you set nothing for hosted.
2. The two settled mode tests become options, and each has one site:
   - `recovery.rs`, the `final_write` line `!pressure && self.lock().rooms.is_none()` becomes
     `!pressure && self.config.closing_write_on_recovery`. No stop reads the option.
   - `requests.rs`, `view.listable &= !rooms` becomes `view.listable &= standing_host_grants`.
3. `Bridge::skip_closing_write(sessions)` records session ids that crash recovery tears down
   whatever `closing_write_on_recovery` says; the plan-server wiring calls it before
   `spawn_recovery`. A pressure session keeps its own rule (torn down).
4. `EndCause::Paused` gets its own arm where `Session::end` chooses what to deny: it denies
   pending and new permission prompts with `DenyReason::SessionEnded` and the text
   `the chat is pausing: a pressure run is starting`, never the holder-away text (the holder is
   present). Every other bridge branch treats `Paused` as it treats `Holder`.
5. Walk every other `rooms` branch. List them with `rg -n 'rooms' loom/src/plan_session/bridge`
   (sites include `ending.rs`, `commands.rs`, `flow.rs`, `turns.rs`, `start.rs`, `confirm.rs`,
   `requests.rs`, `interrupt.rs`, `fetches.rs`, `recovery.rs`, `local.rs`, `rebuilding.rs`). For
   each, write one line in your report: what the non-rooms branch does, whether the rooms branch
   keeps it, and your ruling:
   - the plan's inventory keeps it (plan section "What happens to each solo behaviour") and the
     rooms branch drops it: add a `BridgeConfig` option for solo's behaviour, off for hosted;
   - the inventory removes it, or the rooms branch keeps it: no change.

   A behaviour the inventory does not mention is a question: keep solo's behaviour behind an
   option and flag it in the report. The walk done for the plan found fifteen sites in eleven
   files and no third behaviour to keep; the rest are the capacity check and the kept ended chat
   (D1, D2), the always-queued send (D8), the publish stream (D4) and turn-slot machinery that
   rooms mode extends.
6. The authoring pause (D13). The pause is a field of the bridge's inner state, read by
   `check_capacity` and set and listed under one lock hold, so a start is either in the set
   `pause_authoring` returns or refused. `check_capacity`, which `reserve` runs under the same
   lock that inserts a session, answers `BridgeError::Busy(reason)` for an `Authoring` start
   while the pause is set; `Pressure`, `Summary` and `FindingsSort` starts ignore it.
   `pause_authoring` returns the ids of every `Authoring` session that is neither ended nor
   failed, one still preparing included; ending a session that is still preparing works as
   ending a live one. `resume_authoring` clears the pause. W1's run calls both.
7. `rebuilding.rs` attributes a rebuild to `chat_session_id`. In rooms mode attribute it per
   session, as the hosted branch does.

## Invariants

- Hosted behaviour is unchanged: with both options false and rooms enabled, every existing
  hosted and rooms test passes untouched (`bridge/tests_rooms.rs`, `rooms_contract_tests.rs`).
- A pressure session never takes a turn slot and never gets a closing write.
- A closing write takes no turn slot. The turn gate never admits more turns than the cap, and a
  session that ends releases its slot.
- No bridge listener runs while the bridge lock is held.
- Never remove or weaken a `require_live_profile` or `require_facility` guard in a test file you
  edit.

## Named tests

Function names are pinned; any module of your territory. A Rust function with a pinned name that
is no test fails `clippy` as dead code.

| Test | Proves |
| --- | --- |
| `paused_denies_open_prompts` | an end with `Paused` denies a pending prompt with the pausing text |
| `recovery_tears_down_a_skipped_session` | with `closing_write_on_recovery` set, a session named to `skip_closing_write` gets no closing write and another session gets one |
| `a_paused_bridge_refuses_an_authoring_start` | `pause_authoring` returns the live authoring sessions, one still preparing included; an `Authoring` start then answers `Busy` with the reason while a `Pressure` start succeeds; after `resume_authoring` an `Authoring` start succeeds |

## Tests

- Recovery with rooms enabled gives each of two recovered sessions the closing write when
  `closing_write_on_recovery` is true and none when it is false.
- With `standing_host_grants: true` and rooms enabled, a fetch permission view is listable; with
  false it is not.
- `pause_authoring` and `resume_authoring` as in the named test, and a start racing the pause is
  either in the returned set or refused.
- Each option you add in step 5 gets a test with the non-default value.
- Focused run: `cargo test --manifest-path loom/Cargo.toml --lib plan_session::bridge::`, and
  `--test plan_session_bridge_core_contracts`, `--test plan_session_bridge_runtime_contracts`,
  `--test plan_session_bridge_e2e`.

## Done

The focused runs, `cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings`
and `cargo test --manifest-path loom/Cargo.toml --test maintainability` pass. The report holds
the step 5 table and the options you added.
