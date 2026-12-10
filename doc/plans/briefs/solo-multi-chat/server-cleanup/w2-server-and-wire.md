# W2: the server's single-chat leftovers and the final wire

Role: `loom-software-engineer`. The plan's Decisions are in `doc/plans/PLAN-solo-multi-chat.md`
(`IN_PROGRESS-PLAN-solo-multi-chat.md` once the run has started); D4 and D12 govern this work.
Where this brief and the plan differ, the plan is right.

## Files you own

```text
loom/src/plan_server/**
loom/tests/plan_chat_operator.rs
loom/tests/plan_chat_operator/**
web/src/plan/api/schema-chat.ts
web/src/plan/api/schema-chat.test.ts
web/src/plan/api/fixtures/chat-frames.json
web/src/plan/api/fixtures/chat-commands.json
```

`loom/tests/plan_chat_operator.rs` is yours for any single-chat read `solo-rooms` left in it.

W1 owns `loom/src/plan_session/**` and deletes, in the same wave, `Bridge::subscribe_chat`,
`chat_snapshot(for_holder)`, `chat_session_id`, `last_chat_owner`, `turn_running`,
`enable_rooms` and `BridgeError::Busy` for a running chat. `BridgeConfig` gains `turn_cap: u32`.

## Steps

1. Wire (`loom/src/plan_server/wire/chat.rs`):
   - remove `ChatFrame::Snapshot` and `ChatFrame::Delta` and the
     `#[allow(clippy::large_enum_variant)]` with its comment when the lint no longer fires;
   - `ChatCommand::Send.session` and `ChatCommand::ConfirmKickoff.session` become `String`
     (required); the refusal `This message names no session.` and the `confirm_kickoff` arm
     that refused a missing session go with their `None` arms;
   - remove `QueueReturnCause::Recovery` only if no code constructs it after the `solo-rooms`
     stage; otherwise leave it and say so.
2. Fixtures and the web schema, in the same change: drop the `snapshot` and `delta` entries from
   `chat-frames.json`; give every `send` entry and every `confirm_kickoff` entry of `chat-commands.json` a
   `session` (it becomes required on both); give the controls that named no chat a `session`. `session-commands.json` is the
   slash command list and holds no `send`: do not edit it. In `schema-chat.ts` remove the
   `snapshot` and `delta` members of the frame union, so the web schema no longer parses those
   frames, and make `session` required on `send` and on `confirm_kickoff`. The Rust tests that include these fixtures
   (`wire/tests_chat.rs` and the others `rg -n 'api/fixtures' loom/src` lists) and
   `schema-chat.test.ts` pass on the same files.
3. Server leftovers. Run `rg -n 'is_hosted\(\)|\.hosted\(\)' loom/src/plan_server/chat
   loom/src/plan_server/collab/rooms` and, for each branch whose two arms now do the same thing,
   keep one. Delete code only the single solo chat used and nothing calls: the solo arm of
   `chat/publish.rs`, `with_holder` for the chat stream, the `retained_owner` fallback start in
   `chat/dispatch.rs`, and whatever `cargo build` then reports unused. Do not touch a branch
   that still differs by mode (roles against the holder, the audience, the operations log, the
   inbox, write grants, pressure and run install).
4. Callers of W1's deletions: `chat::install_with` sets `BridgeConfig.turn_cap` in place of
   `enable_rooms`. Add `turn_cap` to the `BridgeConfig` literals in `chat/config.rs`,
   `collab/rooms/test_host.rs`, `concept/tests_rebuilds.rs` and
   `summaries/rebuilds/tests_bridge.rs` (W1 adds it to the bridge's own literals and to those
   under `loom/tests/`). Tests that call `enable_rooms(n)` after building a bridge
   (`collab/rooms/test_host.rs`, `collab/rooms/tests/isolation.rs`,
   `collab/rooms/tests/recovery_delivery.rs`, `chat/scope_contract_tests.rs`) set the cap through
   the config they build. Tests in `loom/src/plan_server` and in
   `loom/tests/plan_chat_operator.rs` that call `bridge.chat_session_id()` or
   `bridge.chat_snapshot(true)` as a helper read `bridge.sessions()` and
   `bridge.chat_snapshot_of(id)`.
5. The deleted names are gone from the tree: `rg -n 'chat_session_id|last_chat_owner|enable_rooms|\.subscribe_chat\(|\.chat_snapshot\(|fn chat_snapshot\(|\.turn_running\(|Out::Delta|ChatFrame::Snapshot|ChatFrame::Delta' loom/src/plan_session loom/src/plan_server loom/tests -g '*.rs'`
   prints nothing, and so does `rg -n '"frame": ?"(snapshot|delta)"' web/src/plan/api/fixtures`.

## Tests

- The frozen contract `loom/src/plan_server/wire/single_mode_contract_tests.rs` passes, and the
  frozen `solo-rooms` contracts stay green without an edit: `a-send-names-its-session` builds its
  sessionless send as JSON and accepts a parse failure as the refusal, and
  `solo-reads-the-turn-cap` reads `TurnSlots.cap` as `Some(1)`.
- Never remove or weaken a `require_live_profile` or `require_facility` guard you find in a test
  file; move a guarded test to the per-session API with its guard in place.
- No test is deleted unless its only subject is deleted code; list each in your report.
- Focused runs: `cargo test --manifest-path loom/Cargo.toml --lib plan_server::`,
  `--test plan_server_contracts`, and
  `cd web && node_modules/.bin/vitest run src/plan/api src/plan/chat`.

## Done

The focused runs, `cargo build --manifest-path loom/Cargo.toml`,
`cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings`,
`cd web && node_modules/.bin/tsc -b --noEmit` and
`cargo test --manifest-path loom/Cargo.toml --test maintainability` pass. Do not edit
`loom/maintainability-baseline.txt` (W1 would write it too): report what you shrank and the main
agent lowers the rows. Report each branch you collapsed, each
you left because the modes still differ, and any web file outside your list that reads a
fixture entry you removed or sends a `send` or `confirm_kickoff` without a session. Record mistakes and decisions with `loom memory`; never write
`doc/loom/knowledge/`; never run `git add`, `git commit` or a `loom stage` command.
