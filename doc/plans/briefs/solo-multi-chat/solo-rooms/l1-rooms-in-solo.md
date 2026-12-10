# L1: rooms and chat wiring on a solo planner

Where this brief and the plan differ, the plan is right.

Role: `loom-lead-engineer`. Read `common.md` in this directory first. You design this sub-system
and build it with a team of at most three subagents; the split is yours.

## Problem

`loom/src/plan_server/collab/rooms/` and the chat wiring in `loom/src/plan_server/chat/` run
rooms only on a hosted planner. A solo planner has one chat (`bridge.chat_session_id()`,
`ChatFrame::Snapshot` and `ChatFrame::Delta`, `ChatCommand::Send` with no session id). Make the
room path the one path for a feature's chats in both modes, and make sessions that are no room
(kickoff, a standalone plan's chat, a chat started off a feature, a move into a feature) use the
per-session frames in both modes.

## Files you own

```text
loom/src/plan_server/collab/rooms/**
loom/src/plan_server/chat/**
loom/src/plan_server/records/**
loom/src/plan_server/mod.rs
loom/src/plan_server/context.rs
loom/src/plan_server/context_hosted.rs
loom/src/plan_server/context_solo.rs   (new)
loom/src/plan_server/launch.rs
loom/src/plan_server/launch/**         (new)
loom/src/plan_server/hosted/access/**
loom/src/plan_server/wire/**
loom/src/plan_server/ws/hub.rs
loom/src/plan_server/authoring.rs
loom/src/user_config/keys_hosted.rs
loom/tests/plan_chat_operator.rs
loom/tests/plan_chat_operator/**
```

Other workers own `loom/src/plan_session/bridge/**` and the bridge test targets (S1), and
`loom/src/plan_server/pressure/**`, `review/**`, `commands/**`, `live/**`, `files/texts.rs`,
`files/texts/**`, `summaries/rebuilds.rs` and `summaries/rebuilds/**` (W1). Report an edit you
need there; do not make it.

First edit: set both new `BridgeConfig` fields in `chat/config.rs`
(`closing_write_on_recovery: !ctx.is_hosted()`, `standing_host_grants: !ctx.is_hosted()`) and in
`collab/rooms/test_host.rs`, so the four territories compile together. Nobody else sets them from
a hosted flag.

## Where the mode gates are today

Read each before you design:

- `chat/mod.rs`: `install_with` calls `bridge.enable_rooms` only for hosted; `install_rooms`
  returns early on solo; `install_shutdown` flushes the room worker (`rooms::flush`) only when
  hosted; `follow_authoring`, `session_event`, `returned::*` and `with_holder` are solo's
  single-chat wiring. `session_event` calls `release::release_ended` only when `take_starter`
  knows the session; `chat/room_start.rs` records no starter.
- `chat/dispatch.rs` has three mode checks: `dispatch` routes room commands to
  `collab::rooms::handle` only when `ctx.is_hosted() && room_command(&cmd)`; `run` refuses a
  hosted `Send`; `start` refuses a hosted `Start` that names a feature or a plan of a feature.
  Solo `send` uses `bridge.chat_session_id()` and `take_authoring`. For a room command `dispatch`
  sends a `result` frame only when the command is no post or when it failed; a post that
  succeeds is answered by a room frame with `room == "accepted"`.
- `chat/controls.rs`: a control with `chat: None` picks an implicit session
  (`implicit_id`: `bridge.chat_session_id()` in solo, `SessionAccess::running` in hosted, which
  fails with two candidates).
- `chat/publish.rs` and `chat/hosted_publish.rs`: solo subscribes with `bridge.subscribe_chat`
  and sends `Snapshot` and `Delta`; hosted runs one publisher thread on
  `bridge.subscribe_chat_sessions`.
- `chat/access.rs` `running_ids`, `chat/lines.rs`, `chat/draft_continue.rs`,
  `chat/background/mod.rs` and `background/groups.rs`: each picks by mode or reads
  `chat_session_id()`.
- `collab/rooms/mod.rs` `handle`: refuses unless hosted and needs `conn.person`.
  `rooms/worker.rs` `command` and `install`: `conn.person` and `Records::of(ctx)`.
  `rooms/post.rs`: `ctx.access().role_of`, `address::classify`, `person.display_name`,
  `Records::of(ctx)`, `ctx.refuse_if_stopping()`, `ctx.refuse_claude()`; it demotes a message to
  people when Claude is refused.
  `rooms/room.rs`: membership keyed by person, `take_returned(tx, chat, &person.id)`,
  `inbox::read::mark_chat_read`, `inbox::after_commit`; `tick` keeps a tab in a room only while
  `hub().signed_in_connections()` lists it, and `ws/hub.rs` lists only connections that have a
  person. `rooms/list.rs` refreshes a feature's list through `hosted/push.rs` `to_members`, which
  returns at once on a solo planner. `rooms/oplog.rs` writes with no mode check (callers in
  `deliver.rs` and `finish.rs`).
- `rooms/restart.rs`: `on_session_end` maps `Holder`, `GraceExpired`, `Caller`, `Agent` and a
  lost session to `records::end_chat`; `make_dormant` and `clear_sessions` write the end cause
  `planner_restart` whatever happened; `opening.rs` `OpeningBudget::for_chat` replays the earlier
  messages (`compose.rs` `continuation`) only for that cause.
- `hosted/access/enforce.rs`: on a solo planner every role check answers `Owner` and every
  `require` passes, so roles gate nothing there. `hosted/access/commands.rs` `check_chat` refuses
  every `Send`.
- `launch.rs`: `open_hosted` opens `Records::open(&runtime.dir, &schema::all_parts())`; solo opens
  no store.
- `records/schema.rs` `Changes::read`: a stored part missing from the list passed to `open` is
  dropped. Solo and hosted share the default runtime directory. This is why the solo store is its
  own file opened with all parts (`common.md`).

## What solo must do when you are done

1. **The store reaches every reader.** `launch.rs` `prepare_context` calls
   `ctx.open_solo_records()` in its `Mode::Solo` arm, so a failure stops `loom plan` with the
   error, as a hosted open failure does. Every `Records::of` in `collab/rooms/` outside its
   tests, in `chat/scope.rs` `room_feature` and in `records/mod.rs` `on_feature_deleted` becomes
   `ctx.chat_records()`. `install_rooms` reads `ctx.chat_records()` and returns `Ok` without
   installing rooms when there is none (only a test context that never opened a store); the
   `chat::install` callers in `guidance/tests/` and `summaries/` keep working unchanged.
2. **Rooms run in solo.** `install_with` enables rooms mode in both modes (cap from
   `plan.claude_turns`, read with `user_config::keys::spec("plan.claude_turns")` and
   `user_config::load_strict(root, spec)` as `summaries/mod.rs` `solo_auto_enabled` reads its key;
   default 4; an invalid stored value falls back to the default). Read it on the installing
   thread and never pass zero to `Bridge::enable_rooms`: zero or an unreadable value falls back
   to the default. The bridge's zero-cap warning goes to the hosted operations log
   (`hosted::oplog::emit`) and stays a hosted-only path. The cap is the gate's admission limit
   (D8): a message is delivered to an idle session only while fewer turns than the cap run, so
   idle chats cost nothing and a second chat waits its turn at a cap of one; a session that is
   no room takes a slot like a chat, and its message waits in its queue with the cap reached. It
   is no bound on the turns observed: a turn Claude starts itself and a delivery confirmed late
   are counted even at the cap (`gate.rs` `settle`). `install_rooms` runs in both
   modes, including `rooms::restart::recover`.
3. **The mode checks of `chat/dispatch.rs` go.** Room commands reach `collab::rooms::handle` in
   both modes; a `Send` names its session in both modes; a `Start` that names a feature or a
   feature's plan is refused with `Use the room's composer.` in both modes (D2); the hosted test
   in `start` loses its mode check.
   **One session outside a feature (D2).** A solo planner runs one session that is no room at a
   time. While a live `Authoring` session that is no room exists, a `start`, a `continue_kickoff`
   and a kickoff start are refused with `A chat outside a feature is already open. End it first.`
   One check on the solo arm of the acting-person seam (`chat/dispatch.rs`). A feature's chats do
   not count against it and are not blocked by it; hosted keeps its rule (no limit, the latest
   shows).
4. **The acting person.** One seam answers "who acts and may they": hosted returns `conn.person`
   and keeps the role checks; solo checks the authoring holder and returns the local author
   (`LOCAL_AUTHOR`, display name `Author`). Solo rules:
   - reading (`Open`, `Close`, `List`): any browser;
   - `Post`: `ctx.require_authoring(&conn.browser, Take::TakeIfFree)` before it stores anything,
     so the first message of a free planner takes authoring; a post names a feature of the
     project and any other name is refused with `No feature here.` (roles answer `Owner` for
     every name on a solo planner);
   - `Withdraw`, `Reclaim`, `End`, `Interrupt`, `Permission`, `AllowSessionFetches`,
     `AllowFetchHost`, `AskFetchesAgain` and every other room command and session control:
     `require_authoring` with `Take::HolderOnly`. A read-only solo browser may not stop a
     turn.
5. **Addressing.** `address::classify(text, standing, role, audience)` takes an `Audience`:
   `People` (hosted: today's rule) and `ClaudeOnly` (solo: every message is for Claude, one that
   names a person included; `mentions` is stored empty). One function, one value per mode, no
   second classifier.
6. **A solo tab stays in its room and hears its list.** `ws/hub.rs` gains
   `pub fn connections(&self) -> Vec<ConnId>`; `room.rs` `tick` uses it on a solo planner in
   place of `signed_in_connections()`; `list.rs` sends a list refresh to every connection on a
   solo planner. `hosted/push.rs` keeps its rule for hosted.
7. **No hosted side effect.** `rooms/oplog.rs` takes the context and writes nothing on a solo
   planner. Inbox calls, people and typing presence and mentions stay hosted-only. `post.rs`
   demotes a message to people when Claude is refused; on a solo planner it refuses the post with
   the refusal's text instead.
8. **Returned text.** A message returned from the queue is stored for the local author and sent
   only to the holder's connections (a `queue_returned` frame goes to the holder's connections
   and to no other); a read-only browser that opens the chat must not take it.
9. **Session ends (D7).**
   - `restart::on_session_end` keeps its signature. `EndCause::GraceExpired` and
     `EndCause::Paused` leave the chat open and dormant (state idle, no session) with end cause
     `holder_away` and `paused`; `Holder`, `Caller`, `Agent` and a lost session keep today's
     mapping.
   - `make_dormant` and `clear_sessions` take the end cause as an argument. `opening.rs`
     `OpeningBudget::for_chat` treats `planner_restart`, `holder_away` and `paused` alike;
     `compose.rs` `continuation` opens with `continues after a planner restart` for the first
     cause and `continues after a pause` for the other two. Queued messages stay stored and
     queued; the chat's next post delivers them oldest first, then itself; nothing delivers them
     at a run's end or at startup.
   - `recover` returns the bridge session ids of the rooms it made dormant. `install_rooms`
     passes them to `Bridge::skip_closing_write` before `spawn_recovery` and keeps them for the
     solo handler of `BridgeEvent::InputReturned`. The handler reads the event's session id. For
     a session in that set it returns nothing to a composer and reports the texts as saved, so
     the bridge removes the session's directory: recovery has already put its undelivered
     messages back in the room's queue, the one durable place. For every other session it does
     what it does today (the texts go to the prior holder's tabs and to `returned-input.json`;
     when that file cannot be written the bridge keeps the session's directory for the next
     start). Until recovery returns, a message that needs a new session is refused with the
     bridge's busy text.
   - `install_shutdown` calls `rooms::flush` after the drain in both modes, so the room worker
     commits each closing turn before the process exits.
10. **Authoring (D5).** On every `BridgeEvent::Ended` of a session that is not a background
    session, the solo wiring releases the current holder unless another such session is still
    live or a lease is held (`chat/release.rs` `release_unless_open`); it releases whoever holds,
    so it needs no recorded starter. A post that took authoring and is then refused, or whose
    launch fails in the room worker (the hand-off returns the error to the posting connection's
    thread), gives it back through `release::give_back`, which frees only when no session that
    is not a background session is live. A live idle session holds authoring; a dormant chat
    holds nothing. Ending one of two live chats leaves the holder in place. On grace expiry `follow_authoring` ends every live session of kind
    `SessionKind::Authoring` and no other kind, with `EndMode::FinalWrite, EndCause::GraceExpired`
    (a pressure run ends its own sessions and a findings sort is a background session), and
    republishes the holder's name to the view of every live session through `with_holder`.
11. **Publishing (D14).** One publisher in both modes. Solo sends `session` and
    `session_snapshot` frames to every connection, with the text of queued messages blanked in
    every frame sent to a connection that does not hold authoring, at connect and afterwards
    (`Bridge::chat_snapshot_of` always returns the holder's view). A queued message of a room is
    stored and every browser sees it.
12. **Controls (D12).** `implicit_id` and `SessionAccess::running` go. `Send` and every control
    name their session or room, with the refusal texts of `common.md`. `ConfirmKickoff` gains
    `session`, the kickoff's own, and a `confirm_kickoff` that names none is refused with the text
    of `NO_CHAT`; `SetAsideKickoff` routes by the `session` it already carries. `check_chat` allows a
    `Send` that names a session the person may access (`chat/access.rs`
    `session_access(ctx, Some(id))` and its `require` decide on the named session) and keeps
    `Use the room's composer.` for a room's session. This lets a hosted kickoff or
    standalone-plan chat take a second message. The two fetch commands gain `chat` and `session`.
13. **A pressure run (D13).** `ctx.refuse_claude()` answers `A pressure run is in progress.` on a
    solo planner while `pressure::run_active(ctx)` (W1 builds it). Post, the room worker's
    delivery, `start`, `send`, the kickoff commands and offer starts all pass through it; the
    run's own steps and summary rebuilds do not. This check answers the author early; it is no
    lock. W1's run calls `Bridge::pause_authoring` (S1) right after its claim, which closes the
    window between a post's acceptance and its launch. A message accepted just before the run
    has its launch refused by the bridge; the room worker's existing failure path keeps it: the
    message goes back to `Queued`, the chat to `Idle`, both stored and listed, and the author's
    post gets a failed result with `A pressure run is in progress.` (a `Busy` text passes the
    room refusal filter unchanged). The chat's next post after the run delivers it first. A post
    made later is refused by `refuse_claude` before it is stored.
14. **Cost groups (D10).** `chat/background/groups.rs` and `chat/background/mod.rs` group by
    session in both modes; both read `chat_session_id()` today.
15. **Kept as it is.** The returned-input path for sessions that are no room
    (`chat/returned.rs`, `chat-holder.json`, `returned-input.json`), kickoff commands, drafts,
    write grants (hosted only), attachments and thread lines.
16. **Outside the directories.** `loom/tests/plan_chat_operator.rs` moves to the room path: it
    posts to the feature, names its chat on every control and reads `bridge.sessions()` and
    `chat_snapshot_of(id)`. The description of `plan.claude_turns` in
    `loom/src/user_config/keys_hosted.rs` stops saying it is for the hosted planner.
17. **New code in new modules.** `context.rs` is at 375 lines: the two new methods go into
    `context_solo.rs`, declared in `plan_server/mod.rs`. The same holds for every file listed near
    the limit in `common.md`.

After your work no production code under `loom/src/plan_server/` reads the single chat. Your
files read it today in `chat/` (`dispatch.rs`, `publish.rs`, `lines.rs`, `draft_continue.rs`,
`controls.rs`, `access.rs`, `mod.rs`, `background/`): each moves to `bridge.sessions()`,
`chat_snapshot_of(id)` or the per-session stream. The bridge keeps the old functions until
`server-cleanup`.

## Named tests

Function names are pinned; any module of your territory. An acceptance command checks that each
exists. A Rust function with a pinned name that is no test fails `clippy` as dead code.

| Test | Proves |
| --- | --- |
| `a_pressure_run_refuses_every_message_for_claude` | with the run flag set, a post, a `start` and a `send` each answer `A pressure run is in progress.` |
| `a_post_accepted_as_a_run_starts_launches_no_session` | with the bridge paused and the run flag still clear (the window between a post's acceptance and its launch), a solo post is stored, its result is not ok with `A pressure run is in progress.`, its message is `Queued` and its chat `Idle`, `bridge.sessions()` holds no `Authoring` session, and after `resume_authoring` the chat's next post delivers the first message before itself |
| `a_cap_of_one_runs_two_chats_in_turn` | on a solo planner with `plan.claude_turns` 1, two chats post: `turn_slots()` shows one running and one waiting; when the first turn ends the second chat's message is delivered |
| `ending_one_of_two_chats_keeps_authoring` | with two live chats, ending one leaves `is_holder` true for the holder and a second browser's post refused |
| `a_refused_first_post_gives_authoring_back` | on a free planner a post to an unknown feature is refused and takes no authoring: a second browser's post is then accepted |
| `a_failed_room_launch_gives_authoring_back` | on a free planner a post whose launch the bridge refuses leaves authoring free |
| `a_solo_reader_hears_the_holder_without_reopening` | a second solo connection that opened a chat, kept connected past two ticks of the leave window, receives the holder's next message frame, the list frame and the ended frame with no reopen |
| `returned_input_reaches_the_holder_only` | a `queue_returned` frame goes to the holder's connections and to no other |
| `a_kickoff_confirm_names_its_session` | with a kickoff session and a room's session live, `confirm_kickoff` naming the kickoff session changes that kickoff and leaves the room's session untouched; the same command naming no session is refused with the text of `NO_CHAT` |
| `a_send_to_a_rooms_session_is_refused` | in each mode a `send` naming a room's session answers `Use the room's composer.` and the room holds no such message |
| `a_second_solo_session_outside_a_feature_is_refused` | with a live session that is no room, a solo `start` answers `A chat outside a feature is already open. End it first.` and starts none, while a post to a feature is accepted; after that session ends a `start` succeeds |
| `a_chat_left_by_an_away_holder_continues_with_its_history` | a chat made dormant with `GraceExpired` opens its next session with `continues after a pause` and the earlier messages |
| `recovered_room_input_is_not_returned_twice` | a restart with one pending message of a room's session and one of a session that is no room: the room's message is queued in its room once and is in no `queue_returned` frame, the other text is in exactly one, and the room session's bridge directory is gone |
| `a_solo_stop_commits_the_closing_turn` | the shutdown hook flushes the room worker on a solo planner |
| `a_solo_tab_stays_in_its_room_past_the_leave_window` | `tick` keeps a solo connection that has a room open |
| `a_solo_list_reaches_every_tab` | a second solo connection receives the list change after a post |
| `a_read_only_browser_gets_no_queue_text` | a `session_snapshot` sent to a browser that does not hold authoring has its queue text blank |
| `a_fetch_grant_names_its_session` | while two sessions run, `allow_fetch_host` and `ask_fetches_again` naming one of them succeed and change that session's fetch state only; each naming neither is refused with the text of `NO_CHAT` |
| `a_solo_post_to_an_unknown_feature_is_refused` | the post answers `No feature here.` and stores no chat |
| `a_solo_start_naming_a_feature_is_refused` | a solo `start` that names a feature answers `Use the room's composer.` and starts no session |
| `grace_expiry_ends_only_authoring_sessions` | a pressure session survives the grace expiry |

## Tests

- The frozen contracts (`common.md`) pass.
- Each of these gets a solo test beside its hosted one: post and delivery round trip, a second
  chat while the first works, queue and withdraw, permission answer by the holder, End chat,
  restart recovery of a working chat, returned text to the holder only, a `Send` to a kickoff
  session by id, the refusal of a `Send` with no session, the refusal during a pressure run.
- Never remove or weaken a `require_live_profile` or `require_facility` guard you find in a test
  file (`loom/tests/plan_chat_operator.rs` among them); move a guarded test to the per-session
  API with its guard in place.
- A hosted test proves a kickoff or standalone-plan session takes a `Send` that names it.
- Existing tests that pin the single solo chat (`chat/tests.rs`, `tests_returned.rs`,
  `tests_drafts.rs`, `kickoff_tests.rs`, `chat/tests_dispatch/**`,
  `chat/kickoff_fix_contracts.rs`, `chat/returned_contract_tests.rs`,
  `chat/start_contract_tests.rs`, `chat/scope_contract_tests.rs`, `background/tests.rs`,
  `wire/tests_chat.rs`, `loom/tests/plan_chat_operator.rs`) are rewritten to the new rule, never
  deleted without a replacement. Each changed assertion must still assert the session-level fact
  against the per-session API. The one hosted test that changes is the one in
  `hosted/access/commands_tests.rs` that pins the refusal of a hosted `Send`. List each changed
  assertion and the Decision that retires it in your report.
- Focused runs: `cargo test --manifest-path loom/Cargo.toml --lib plan_server::collab::rooms::`,
  `--lib plan_server::chat::`, `--lib plan_server::records::`, `--lib plan_server::wire::`,
  `--lib plan_server::hosted::access::`, `--lib plan_server::launch::`.

## Done

The focused runs, `cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings`
and the maintainability test pass. Your report lists: files changed, each design choice the
brief left open and what you chose, every test whose assertion changed, edits you need from S1
or W1, and anything in the tree that contradicted this brief.
