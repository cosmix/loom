# W1: one mode in the session bridge

Role: `loom-software-engineer`. The plan's Decisions are in `doc/plans/PLAN-solo-multi-chat.md`
(`IN_PROGRESS-PLAN-solo-multi-chat.md` once the run has started); D4 and D12 govern this work.
Where this brief and the plan differ, the plan is right.

## Files you own

```text
loom/src/plan_session/**
loom/tests/plan_session_bridge_core_contracts.rs
loom/tests/plan_session_bridge_core_contracts/**
loom/tests/plan_session_bridge_runtime_contracts.rs
loom/tests/plan_session_bridge_runtime_contracts/**
loom/tests/plan_session_bridge_e2e.rs
loom/tests/plan_session_bridge_e2e/**
loom/tests/planning_guidance_operator.rs
loom/tests/planning_guidance_operator/**
```

W2 owns `loom/src/plan_server/**` and removes every call there to what you delete. Do not edit
its files; report a caller you find.

## Problem

Since the `solo-rooms` stage both modes call `Bridge::enable_rooms`, so the bridge's single-chat
half has no production caller. Delete it, and make several sessions the bridge's only behaviour
with no mode call.

## Delete

- `inner.chat` and every read of it; `Out::Delta` and its dispatch; `Bridge::subscribe_chat`;
  `Bridge::chat_snapshot(for_holder)`; `Bridge::chat_session_id`; `Bridge::last_chat_owner`;
  `Bridge::turn_running`, which reads the single chat and has no production caller after
  `solo-rooms`.
- The busy branch of `check_capacity` (`BridgeError::Busy("a chat is running")`) and the error
  variant when nothing else returns it.
- `Bridge::enable_rooms` and the `Option` around `RoomsMode`: the turn gate always exists.
  `BridgeConfig` gains `turn_cap: u32`; zero is treated as one. Every `if let Some(rooms)`,
  `rooms.is_some()` and `rooms.is_none()` in `loom/src/plan_session/bridge` collapses to the
  rooms branch. List them with `rg -n 'rooms' loom/src/plan_session/bridge`.
  `TurnSlots.cap` keeps its type, `Option<u32>`, and is always `Some`: a frozen `solo-rooms`
  contract and `live/disk/install.rs` read it. Only the `Option` around `RoomsMode` goes.
- Add `turn_cap` to every `BridgeConfig` literal you own: the bridge's own tests and the ones
  under `loom/tests/`. W2 adds it to the literals under `loom/src/plan_server/`.

Keep `subscribe_chat_sessions`, `chat_snapshot_of(session)`, the turn gate, the
`closing_write_on_recovery` and `standing_host_grants` options, `Bridge::skip_closing_write`,
`Bridge::pause_authoring` and `Bridge::resume_authoring` (a pressure run calls the last two), and
every other `BridgeConfig` option the `solo-rooms` stage added. The bridge's zero-cap warning
goes with `enable_rooms`.

## Tests

- A test that pins the single chat (the busy refusal, `chat_session_id` after a start,
  `chat_snapshot(true)` as the way to read a session) is rewritten against the per-session API
  with the same assertions about the session. A test whose only subject is the deleted code
  (the busy refusal itself) is deleted; list each one in your report with the reason.
- `bridge/harness.rs` and the test helpers stop calling the deleted API.
- Tests that called `enable_rooms(n)` set `BridgeConfig.turn_cap` instead.
- The `chat_snapshot(true)` reads in `loom/tests/planning_guidance_operator.rs` and
  `loom/tests/plan_session_bridge_e2e/diagnose.rs` move to `bridge.sessions()` and
  `chat_snapshot_of(id)`.
- Never remove or weaken a `require_live_profile` or `require_facility` guard you find in a test
  file; move a guarded test to the per-session API with its guard in place.
- The frozen contract `loom/src/plan_session/bridge/single_mode_contract_tests.rs` passes, and
  the frozen `solo-rooms` contracts stay green without an edit.
- Focused runs: `cargo test --manifest-path loom/Cargo.toml --lib plan_session::`,
  `--test plan_session_bridge_core_contracts`, `--test plan_session_bridge_runtime_contracts`.

## Invariants

- The turn gate never admits more running turns than the cap; a pressure session takes no slot.
- No bridge listener runs while the bridge lock is held.
- Hosted and solo behaviour do not change in this stage: only dead code goes.

## Done

The focused runs, `cargo build --manifest-path loom/Cargo.toml` (after W2's edits are in the
tree; report a compile error that is in W2's files instead of fixing it),
`cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings` and
`cargo test --manifest-path loom/Cargo.toml --test maintainability` pass. Do not edit
`loom/maintainability-baseline.txt` (W2 would write it too): report the files and functions you
shrank and the main agent lowers their rows. Record mistakes and
decisions with `loom memory`; never write `doc/loom/knowledge/`; never run `git add`,
`git commit` or a `loom stage` command.
