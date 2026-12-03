# chat-rooms R1: the room server

Read `doc/plans/planner-collaboration/briefs/hosted-rooms-and-reviews/common.md` first (Records,
Shared Rust interfaces, Wire), then the plan's D3, D7, D8 and D9, then every `interface-drift:`
memory; landed names win. Product contract: `doc/product/planner-collaboration/section_05.md`
(read it whole; its rules are the acceptance) and section 09's Claude sessions. Knowledge:
`architecture/planning-session-bridge.md` (Chat model; Guidance slot and dispatch) and
`architecture/planner-web-shell.md` (Chat home and the chat panel). Load `loom-rust` and
`loom-concurrency`.

You own `loom/src/plan_server/collab/rooms/{mod.rs, room.rs, post.rs, queue.rs, deliver.rs,
presence.rs, list.rs, views.rs}`, `collab/rooms/tests/**`, `loom/src/plan_server/chat/**`,
`loom/src/plan_server/wire/chat.rs`, `loom/src/plan_server/wire/tests_chat.rs` and
`web/src/plan/api/fixtures/chat-*.json`. You never edit `hosted/access/frames.rs`: the
`comments-reviews` stage runs beside yours and writes it. R2 owns `compose.rs`, `address.rs`, `prompts.rs`,
`restart.rs`, `oplog.rs` and `turn_tests.rs` in the same directory; your `mod.rs` declares them
(`pub mod compose; pub mod address; pub mod prompts; pub mod restart; mod oplog;` plus
`#[cfg(test)] mod contract_tests; #[cfg(test)] mod turn_tests;`). B1 owns the bridge. While R2's
files are still empty, code against the signatures in the stage's CONTRACT SURFACE and the R2
brief; a compile error in their files is reported, never fixed by you.

CONTRIBUTING.md (anyhow with context, no `unwrap` in production code, `#[serial]`, `TempDir`, no
writes to a real `~/.loom` or `~/.claude`) and CLAUDE.md (400-line files, 50-line functions) bind
this work.

## Before coding

`loom map --outline loom/src/plan_server/chat/dispatch.rs` and read `dispatch`, the holder checks,
`publish.rs`, `returned.rs`, `pins.rs` and `mod.rs` (`install_with`). Read `wire/chat.rs` and
`wire/tests_chat.rs` with the fixtures it loads from `web/src/plan/api/fixtures/chat-*.json`.
Read plan 1's landed `ConnCtx.person`, `ctx.access().require` and `role_of`, `hosted::push`,
`hosted::access::frames::scope_of` (its `Chat(Snapshot)`/`Chat(Delta)` arm and the comment on
Decision 12), the role hook and the stopping flag, and plan 2's `LiveEvents` `TurnEnded` and `TurnPins::before_turn`.

## What to build

1. **Hosted switch.** In `chat/mod.rs` `install_with`, right after `Bridge::new` and before
   recovery is spawned: `if let Some(hosted) = ctx.hosted() { bridge.enable_rooms(hosted.config
   .claude_turns) }` (`.enable_rooms(` is a wiring check). In `chat/dispatch.rs`, when
   `ctx.is_hosted()`, every command goes to `crate::plan_server::collab::rooms::handle(ctx, conn,
   cmd)` (wiring check `collab::rooms::handle(`) and the holder path is not used; solo keeps
   today's path, and the new variants are refused in solo with `UNAVAILABLE`.
2. **Wire.** Extend `wire/chat.rs` exactly as common.md's Wire section pins it; add the new
   variants and frames to the fixtures and `tests_chat.rs` (W1 mirrors them in zod and reads the
   same fixtures).
   **Frame scope by session (plan 1's required amendment 2).** Plan 1 scopes a chat delta by the
   running chat read at send time, which is wrong once several sessions run. In hosted mode every
   `ChatFrame::Snapshot` and `ChatFrame::Delta` carries `session` (common.md's Wire section), set
   by `chat/publish.rs` from the bridge session that produced it, and every `RoomFrame` carries
   its `chat`. Build `chat/scope.rs` with `pub fn chat_scope(ctx: &PlanContext, frame:
   &ChatFrame) -> FrameScope` (the stage's CONTRACT SURFACE; the `inbox` stage replaces plan 1's
   chat arm of `scope_of` with a call to it): a frame with a `session` takes that session's
   scope (`FrameScope::Feature(feature)` for a session of a feature or of a plan in one; the
   starter's `FrameScope::Person` for a session with no feature and no plan, or whose
   feature is pending creation by its starter, as plan 1's Decision 12 rules); a `RoomFrame`
   takes its chat's feature from the `chats` row; a hosted chat frame with neither reaches nobody
   (`FrameScope::Direct`). Never read the running chat at send time. Solo frames carry no
   session and keep today's path.
3. **`handle`.** One function per command, each first calling plan 1's role check with the
   section 02 action (common.md's mapping): `Open`/`Close`/`List`/`Typing` need `JoinChat`; `Post`
   needs `PostToPeople` and, when R2's `address::classify` returns `ToClaude`, `AddressClaude`;
   `Post` creating a new chat needs `StartChat`; `Withdraw` and `Reclaim` need `AddressClaude` with
   `own = true` and the handler also checks the message's author is the person; `Interrupt`
   (Stop) needs `StopTurn` (every role); `End` needs `EndChat`; `Permission` and
   `AllowSessionFetches` go through R2's `prompts::answerer`. A refusal answers that connection
   with today's `result` frame and plan 1's refusal text; nothing is written. While
   `ctx.read_only().is_read_only()`, starting a chat and addressing Claude are refused with plan 1's
   read-only text; talking to people still works.
4. **Posting (D7).** In one records transaction: `insert_message` (unique on `(chat, author,
   client_id)`: a repeat returns the stored row, so Resend never doubles), set its state from the
   addressing (`Posted` for people; `Queued` when the session is busy or the chat has messages
   ahead; delivered at once when idle), commit, then push `Message` to the room and `Accepted` to
   the author's tab, then emit `CollabKind::ChatMessage`. A new chat (`Post` with no chat id but a
   feature): `insert_chat`, then start the bridge session with `StartRequest` for that feature or
   plan; the first message is its opening's addressed message.
5. **Queue and hand-off (D3).** `queue.rs`: the room's queue is the records; `deliver.rs` hands
   exactly one addressed message to the bridge when the room's session is idle (on `BridgeEvent`
   state changes and after each post), builds the text with R2's
   `compose::conversation_block` over every message since Claude's last turn plus today's
   attachment formatting for that message, marks it `Delivered` and inserts its `chat_turns` row
   (`Running`, asker = author). When the bridge reports `Waiting { waiting: true }` the head
   message becomes `WaitingForClaude` ("Waiting for Claude"). `return_on_stop` (contract) and
   `Reclaim` live here.
6. **Turn events.** On each turn end, update the turn row (`Finished`, `Stopped`, `Failed`) with
   its items (at most every 2 s while running, D7), close its open prompts as `TurnEnded`, and
   fill plan 2's `asker` in `TurnEnded`/`ClaudeTurn` from the turn row (D9).
7. **Stop and End.** Stop interrupts the bridge session, then `return_on_stop` and sends each
   person their own texts with `Returned` (to that person's tabs only) and `Stopped { by,
   returned }` to the room. End chat: section 05's End chat (closing write, ended with its cause,
   "Ended by <name>").
8. **Presence and typing (D8).** `presence.rs` keeps tab membership per chat in memory (it is not
   a record): join on `Open`, leave on `Close` or a dropped connection after 30 s; typing names
   expire after 5 s; `People` and `Typing` frames go to the room. Nobody is closed out of a
   room by a role change: every signed-in person may join and read every chat of an existing
   feature (section 02, `JoinChat` for viewers). A lowered role takes effect on the person's
   next command, since each command checks the role at that moment (a group's change included,
   which arrives as one event with no per-person entry); the person's own controls follow plan
   1's `membership_changed` frame in the web. The room needs no role hook.
9. **List.** `list.rs` builds `ChatRow`s for `List { feature }` and pushes `List` through
   `push::to_members` (every signed-in connection while the feature exists) on every
   `RoomChanged`.
10. **Pushes.** Room frames go to the tabs in the room; list frames through `push::to_members`,
    always through plan 1's push and its read filter (which hides a missing feature's chats). Never hold the room's lock while calling
    the bridge or pushing.

## Tests (`collab/rooms/tests/**`, `chat/tests_dispatch/rooms.rs`)

Every command's refusal for the roles section 02 refuses; a repeated `client_id` returns the first
message; queue order across three authors; Withdraw by another person refused; the asker filled
on `TurnEnded`; a viewer with no grant joins and reads a room but is refused `Post`; a person
lowered from editor to commenter while in a room stays in it, and their next `Post` with
`to_claude` is stored as a message to people with the commenter note; a delta of a kickoff
session interleaved with a feature session's deltas reaches only the kickoff's starter; solo
refuses `Post`. Names
`test_<action>_<condition>`, `#[serial]` where they touch shared state.

## Done when

`cargo test --manifest-path loom/Cargo.toml --lib plan_server::collab::rooms::`,
`--lib plan_server::chat::` and `--lib plan_server::wire::` pass and clippy is clean. Report the
public items you added and any landed name that differed from common.md.
