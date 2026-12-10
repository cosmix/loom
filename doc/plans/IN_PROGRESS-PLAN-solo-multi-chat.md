# Plan: Several chats per feature on a solo planner

Implements: none

This plan is a standalone plan, so it names no feature section on the line above. It changes
`doc/product/feat-planner` sections 02, 07, 08, 11 and 12 and the vision's decision on one
authoring session; the `solo-rooms` stage rewrites them.

## Overview

A hosted planner runs several chats per feature: each is a stored room with its own Claude
session, the panel lists them, and New chat never ends another. A solo planner runs one chat for
the whole project, and New chat ends it. This plan gives solo the hosted model and removes
solo's single-chat path, so the planner has one chat implementation.

Three implementation stages run in sequence:

1. `solo-rooms`: the server runs a feature's chats as rooms on a solo planner, stores them in a
   solo records store, and addresses every session by id. The product spec is rewritten here.
2. `web-panel`: the solo chat panel becomes the four-view panel, without people.
3. `server-cleanup`: the bridge's single-chat half, the single-chat frames and the sessionless
   `send` are deleted.

Integration verification and knowledge distillation follow.

## Goals

- On a solo planner a feature has several chats at the same time. Each has its own Claude
  session and its own transcript.
- The solo panel has hosted's four views: the feature's chat list, a chat, a new chat, a session
  that is no room.
- New chat never ends another chat. An ended chat stays listed and readable.
- Chats survive a restart of `loom plan`.
- One implementation serves both modes. Hosted behaviour does not change, with four exceptions.
  Each fixes a gap the shared code has in both modes today: a session that is no room takes a
  `send` and its controls by id (D12); a file that two overlapping turns changed offers no
  Restore (D9); summary rebuilds wait for every open authoring turn (D8); a draft and its
  attachments belong to one chat (D11).

Non-goals:

- No people, roles, mentions, inbox, followers or nicknames on a solo planner.
- No stored chat list for chats started off a feature (Home, a standalone plan, Files outside a
  feature, a kickoff). They stay sessions that are no room, as on a hosted planner (D2).
- No migration. A solo session running when the new binary first starts is recovered by the
  existing crash recovery and its conversation is not converted into a stored chat.
- No live editing on a solo planner. Solo keeps Save with its hash check.
- No new cost display.
- Pressure runs and `loom run` hand-off stay solo-only.

## What the tree does today

Read from the code; every later section builds on these.

- **The bridge has two modes.** `loom/src/plan_session/bridge/gate.rs` `enable_rooms(turn_cap)`
  turns on rooms mode: any number of sessions that are not summaries, a turn gate, deltas
  published per session (`subscribe_chat_sessions`). Without it `check_capacity` answers
  `Busy("a chat is running")` and the bridge serves one chat through `inner.chat`,
  `subscribe_chat`, `chat_snapshot(for_holder)` and `chat_session_id()`.
  `loom/src/plan_server/chat/mod.rs` `install_with` enables rooms only for a hosted planner, and
  `install_rooms` returns early on a solo one.
- **Rooms need a hosted planner in more places than the command gate.** `collab/rooms/mod.rs`
  `handle` refuses unless `ctx.is_hosted()`; every command needs `conn.person`; rooms read their
  store through `Records::of(ctx)`, which is `ctx.hosted().map(..)`, and so do `chat/scope.rs`
  `room_feature` and `records/mod.rs` `on_feature_deleted`. `chat/dispatch.rs` has three mode
  checks: `dispatch` routes room commands only when hosted, `run` refuses a hosted `Send`, and
  `start` refuses a hosted `Start` that names a feature or a plan of a feature. `chat/mod.rs`
  `install_rooms` returns early on solo and `install_shutdown` flushes the room worker
  (`rooms::flush`) only when hosted. `collab/rooms/room.rs` `tick` keeps a tab in a room only
  while `hub().signed_in_connections()` lists it, and `ws/hub.rs` lists only connections that
  have a person, so a solo tab would drop out of its room 30 seconds after it opened it.
  `collab/rooms/list.rs` refreshes a feature's list through `hosted/push.rs` `to_members`, which
  returns at once on a solo planner. `collab/rooms/oplog.rs` writes with no mode check (called
  from `deliver.rs` and `finish.rs`).
- **A post that succeeds answers with an `accepted` room frame.** `chat/dispatch.rs` `dispatch`
  sends a `result` frame for a room command only when it is no post or when it failed. Tests
  wait for a frame with `room == "accepted"` and the post's `client_id`
  (`collab/rooms/tests/round_trip.rs`).
- **Roles gate nothing on a solo planner.** `hosted/access/enforce.rs` answers
  `FeatureRole::Owner` for every role question and passes every `require` when the planner is not
  hosted. Solo's write gate is the authoring holder (`plan_server/authoring.rs`), one browser for
  the whole planner.
- **Solo has no records store.** `launch.rs` opens `records.sqlite` only in `open_hosted`.
  `records/schema.rs` `Changes::read` drops any stored part that is missing from the list passed
  to `Records::open`. Solo and hosted share the default runtime directory of a project.
- **Addressing is one function.** `collab/rooms/address.rs` `classify(text, standing, role)`
  sends a message to Claude when it says `@claude`, is a slash command, opens an offer, or
  continues a conversation with Claude and names nobody (`Standing::WithClaude`; a new chat's
  first message has that standing). A message that names a person goes to people.
- **A session's end closes its room** for every cause but a drain: `collab/rooms/restart.rs`
  `on_session_end` maps `Holder`, `GraceExpired`, `Caller`, `Agent` and a lost session to
  `records::end_chat`. `plan_server/pressure/driver/chat.rs` `close_chat` ends every open
  authoring session with `EndCause::Holder` before a run's first step, one session at a time:
  it waits for each end before it ends the next and drops the end events of the others.
- **A dormant room is a restart's product today.** `restart.rs` `make_dormant` and
  `clear_sessions` write the end cause `planner_restart` whatever happened, and
  `collab/rooms/opening.rs` `OpeningBudget::for_chat` replays the earlier messages
  (`compose.rs` `continuation`, whose first sentence says the conversation `continues after a
  planner restart`) only for that cause. The next post to a dormant room delivers its queued
  messages oldest first, one per turn, before the new one (`queue_head.rs` `reserve`); nothing
  else delivers them.
- **A stop is one path in both modes.** `plan_session/bridge/stopping.rs` `drain` ends every
  live session at once with a closing write (`EndCause::Draining`; a pressure session is torn
  down) and waits one bound, `final_write_bound` plus slack, about 605 seconds for all of them.
  A closing write takes no turn slot. Hosted's fast stop is the 25 second `HOSTED_DEADLINE` of
  `plan_server/operation`, armed only on a hosted planner. The bridge's one mode test on this
  path is in `recovery.rs`: crash recovery gives a session the closing write only while rooms
  mode is off.
- **Authoring frees at a session's end only for a session the solo `Start` path recorded.**
  `chat/mod.rs` `session_event` calls `release::release_ended` when `take_starter` knows the
  session; `chat/room_start.rs` records no starter, so a room's session frees nothing.
- **A turn's changes are a project-wide diff.** `files/texts.rs` `begin_turn` pins every document
  and `end_turn` reads them all again; `changes()` lists every path whose hash differs, whoever
  wrote it. Pins are keyed by `<session>/<turn>` and the store keeps 64 turns.
  `review/restore.rs` `restore_file` refuses only while a turn runs or when a pin is missing,
  then saves the turn's start text against its end hash. Two turns that overlap therefore both
  list a file only one of them changed, and once both are idle Restore from either writes its
  own start text over the other's work. Hosted has this gap today. No hook event that names a
  written file reaches the bridge (`plan_session/spool.rs` `SPOOL_EVENTS` has no `PostToolUse`).
- **The summary rebuild controller tracks one open turn.** `summaries/rebuilds/session.rs`
  `turn_started` overwrites `open_turn` and `turn_ended` releases the scheduler when the pair
  matches: with turns A and B open, B's end resumes rebuilds while A still writes. The
  controller is installed in both modes (`routes.rs` `install_all`), so hosted has this today.
- **Session kinds.** `plan_session/kind.rs` has `Authoring`, `Summary`, `FindingsSort` and
  `Pressure`; `is_background()` is true for `Summary` and `FindingsSort` only. Production code
  under `plan_server/` already selects by `!kind.is_background()` or by `SessionKind::Authoring`;
  none tests "not a summary".
- **The turn gate bounds admissions.** `bridge/gate.rs` `try_take` admits a fresh delivery only
  while fewer than the cap run. `settle` counts a turn Claude started itself, or a delivery
  confirmed late, with no capacity check, so `TurnSlots.running` can hold more than the cap. A
  pressure session is never counted.
- **Nothing but the single-chat capacity check keeps a chat out of a pressure run.**
  `pressure/install.rs` `claim` sets `PressureRunning`; no chat start path reads it.
  `gate.rs` `check_capacity` runs inside `Bridge::reserve` under the bridge lock, where the
  session is also inserted, and answers at once for a chat kind when rooms mode is on. A room
  post commits, then hands off to the room worker with no lock held, so a run can claim and
  list the live sessions between a post's acceptance and its launch. A launch that fails puts
  the message back to `Queued` and the chat to `Idle`, and the poster gets a failed result
  whose text is the bridge error (`collab/rooms/refusal.rs` passes every `BridgeError` but
  `Io`).
- **Three kickoff and fetch commands reach their session by the implicit pick.**
  `chat/kickoff_cmd.rs` `confirm` calls `implicit_id`; `SetAsideKickoff` carries `session` and
  still routes through `on_chat`; `AllowFetchHost` and `AskFetchesAgain` have no target field.
  The web sends `confirm_kickoff` from `new/proposal.tsx` with no target.
- **Returned input reports whether it was saved.** `bridge/recovery.rs` `clean` returns a
  recovered session's `pending.json` texts through `BridgeEvent::InputReturned { id, texts }`
  and removes the session directory only when a listener saved them. The solo handler
  (`chat/mod.rs` `session_event`) drops the id; hosted forwards no such event.
- **The room path never reads authoring.** `collab/rooms/post.rs` `authorize` asks roles only.
  Solo takes authoring in `start`, `send` and `draft_continue::resume` (`Take::TakeIfFree`) and
  gives it back through `chat/release.rs` `give_back` when the start fails.
- **Drafts are two stores.** The composer of a session that is no room keeps text and
  attachments in local storage under `loom-plan:<project key>:draft` (`chat/drafts.ts`). A
  room's text and mentions sit in an in-memory map keyed by feature and chat
  (`chat/room-drafts.ts`), and a room post takes its attachments from the one shared list
  (`room-send.ts` `prepare`), so an attachment added in one chat leaves with the next post of
  another. `suggestion-cards.tsx` awaits the document before it fills the shared draft.
- **New chat off a feature ends the live session first, in both modes.** `start-chat.tsx`
  `useNewChat` runs `confirmEndFirst` and `endCurrentChat` wherever the panel is no feature
  room. `room-model.ts` shows the latest session that is no room and matches the screen; one
  with no feature and no plan matches every screen, and the panel has no route to an older one.
  `elsewhereSessionAtom` and `ElsewhereBody` (`panel.tsx`) are the route to a live session whose
  home is another screen.
- **The hosted guide is one line** (`room-guide.tsx`): `Your first message starts the chat.
  Everyone on this feature can read it.` The Chat button's count is the pending prompts of the
  chat shown (`panel-collapse.tsx`, `pendingPermissionsAtom`).
- **`BridgeConfig` has no `Default`** and every construction is a full literal:
  `plan_server/chat/config.rs`, `collab/rooms/test_host.rs`, `bridge/harness.rs`,
  `bridge/before_turn_contract_tests.rs`, `plan_server/concept/tests_rebuilds.rs`,
  `plan_server/summaries/rebuilds/tests_bridge.rs`, `loom/tests/plan_session_bridge_e2e.rs` and
  `loom/tests/plan_session_bridge_runtime_contracts/support.rs`. A new field breaks each one.
- **Integration tests outside the bridge targets use the single chat.**
  `loom/tests/plan_chat_operator.rs` builds a `ChatCommand::Permission` literal, starts a chat
  with a `Start` that names a feature, and calls `chat_snapshot(true)` and
  `Bridge::turn_running()`; `loom/tests/planning_guidance_operator.rs` and
  `loom/tests/plan_session_bridge_e2e/diagnose.rs` call `chat_snapshot(true)`. They are
  `#[ignore]` tests that `clippy --all-targets` still compiles.
- **Files near the 400 line limit, with no ledger row to raise:** `collab/rooms/worker.rs` 396,
  `chat/drafts.rs` 398, `plan_session/bridge/mod.rs` 380, `collab/rooms/post.rs` 377,
  `context.rs` 375, `chat/dispatch.rs` 374, `collab/rooms/room.rs` 373, `chat/mod.rs` 371,
  `wire/chat.rs` 361, `summaries/rebuilds.rs` 399, `files/texts.rs` 336. New code goes into new modules.
- **The web has two chat models.** `web/src/plan/chat/model.ts` picks
  `hostedChatSnapshotAtom ?? soloSnapshotAtom`. `room-panel-state.ts` `roomFeatureAtom` is null
  unless `serverInfo.hosted`, and `room-model.ts`, `room-send.ts` and `room-composer.tsx` return
  early on a solo planner. Solo's New chat runs `offer-flow.ts` `confirmEndFirst` and
  `endCurrentChat`. The solo session body (`panel.tsx` `SessionBody`) is also hosted's `session`
  view, so it stays.
- **Code outside `web/src/plan/chat/` reads the single chat.** `chat/model.ts` exports a
  writable `snapshotAtom` backed by `soloSnapshotAtom`; 24 files under `new/`, `feature/`,
  `header/`, `home/`, `files/`, `concept/`, `members/`, `inbox/`, `attachments/` and
  `findings-chat/` (two test kits, the rest tests) and the help scenes set it. Four production
  files import `elsewhereRefusal` or `elsewhereSessionAtom` (`findings-chat/discuss.ts`,
  `files/doc-heading-view.tsx`, `attachments/add-to-chat.tsx`, `concept/concept-route.tsx`).
  `new/proposal.tsx`, `new/kickoff-start.ts`, `home/move-into-feature.tsx` and
  `feature/draft-team-panel.tsx` call `sendMessage`, `startChat` and `endChat`.
  `web/scripts/chat-layout-kit.mjs` (run by `bun run test:browser` in CI) and
  `web/scripts/plan-chat-screens.mjs` send the `snapshot` frame.
- **Room code on the web knows the reader by person id.** `chat/room-projection.ts` keeps a
  pending prompt only when its asker is the reader, `room-permission.tsx` draws Allow and Deny
  for the asker, and `room-controls.tsx` shows withdraw, edit and the returned-text refill for
  the author; all read `youAtom.person?.id`, which is null on a solo planner.
  `SuggestionCards` and `ConfigBlockNotice` render only from `composer.tsx` `ComposerArea`,
  which the room views replace. `room-send.ts` sends a new chat's post with `chat: null`, and
  a hosted test pins that. `room-panel-state.ts` `roomViewAtom` shows the `session` view
  whenever the screen has a session that is no room, live or concluded, before it looks at the
  list.
- **Rust tests read the web's wire fixtures.** `loom/src/plan_server/wire/tests_chat.rs` and
  four other files include `web/src/plan/api/fixtures/chat-*.json`, and more read the other
  fixtures of that directory (`commands/tests.rs` reads `session-commands.json`, the slash
  command list). `tests_chat.rs` compares each parsed fixture, serialised again, with the
  fixture, so an optional wire field needs `skip_serializing_if`. A wire removal has to change
  the Rust types, the fixtures and the web schema in one merge.

Findings that differ from what the request assumed:

- **A hosted session that is no room cannot take a second message.** `ChatCommand::Send` carries
  no session id, `hosted/access/commands.rs` `check_chat` refuses every `Send` with `Use the
  room's composer.`, and `chat/dispatch.rs` does the same. A hosted kickoff or standalone-plan
  chat therefore accepts its opening and nothing after it, and a control with `chat: None`
  fails when two sessions could match (`SessionAccess::running`). Solo's kickoff depends on
  `Send`, so the shared model needs `Send` and the controls to name their session. D12 fixes
  hosted as a consequence.
- **Sharing the hosted file is unsafe**, for the part-drop reason above. D6 gives solo its own
  file.
- **The solo panel's components are not all deleted**: the session body serves both modes.

## Decisions

**D1. Chats on a solo feature are rooms.** A feature has any number of chats. Each is a stored
room with its own Claude session, started by its first message. The panel lists them with the
four views of `roomViewAtom` (`list`, `chat`, `new`, `session`). New chat never ends another
chat. End chat and Claude's own end (`loom-done`) close a chat; a closed chat stays in the list
under Ended and opens read-only. Reason: this is the hosted model the owner asked for, and the
room code already does all of it.

**D2. "Feature" means what it means on a hosted planner.** A chat belongs to a feature when it
starts on the feature's screens: its routes and its documents
(`web/src/plan/chat/session-home.ts` `screenOfPath`). A chat started anywhere else (Home, a
standalone plan, Files outside a feature, a kickoff, a move into a feature) and a pressure run's
steps are sessions that are no room. The panel shows the latest one that belongs to the screen
in its `session` view. They are not stored and are gone after a restart. Solo adopts this split
unchanged. Reason: a stored room needs a home that scopes its frames and its list, and today
only a feature is one (`chats.feature` is `NOT NULL`). Giving standalone plans and the project a
chat list changes the hosted spec too and is a separate plan. Three consequences hold in both
modes. A `start` that names a feature, or a plan that belongs to a feature, is refused with
`Use the room's composer.` (hosted does this today; the hosted test in `start` of
`chat/dispatch.rs` loses its mode check), so nothing starts a feature chat outside the room
path. New chat on a session that is no room keeps today's flow in both modes: it asks, ends the
live session, then starts (`start-chat.tsx` `useNewChat`). Such a session stays readable after
its end in the tabs that were open then and is gone for a tab opened later, because the bridge
keeps an ended chat only in single-chat mode; knowledge-distill records that as a concern.

A solo planner runs one session that is no room at a time, as it does today. A `start`, a
`continue_kickoff` or a kickoff start is refused with `A chat outside a feature is already
open. End it first.` while a live `Authoring` session that is no room exists
(`chat/dispatch.rs`, one check on the solo arm of the acting-person seam). Reason: the panel
shows one such session per screen and a session with no feature and no plan matches every
screen, so a second one would leave the first, and any prompt it waits on, with no route back
while it holds authoring and a turn slot. A feature's chats do not count against this rule and
are not blocked by it. Hosted keeps its rule (no limit, the latest shows). The web keeps
`elsewhereSessionAtom`, `elsewhereRefusal` and `ElsewhereBody` as the route to that one
session from another screen, narrowed to sessions that are no room: they refuse a start or an
attach whose destination is a session that is no room, and never an action on a feature's
chat.

A feature's chats are keyed by the feature's name. `No feature here.` (D5) refuses a post to a
feature that is gone. A solo feature that is deleted and later created again under the same
name lists the earlier chats, ended or dormant; nothing clears them, since the solo planner has
no deletion event (`records/mod.rs` `run_feature_deleted` is called from hosted creation only).
Knowledge-distill records this as a concern.

**D3. Every solo message is for Claude.** `classify(text, standing, role, audience)` takes an
audience as its fourth argument: `Audience::People` keeps the hosted rule, `Audience::ClaudeOnly`
sends every message to Claude, a message that names a person included, and stores no mentions.
The composer says `Message Claude`. One rule with a per-mode predicate; no second classifier.
A permission prompt of a solo chat is asked by the local author: every browser sees it and the
holder answers it. What in room
code assumes people, and what solo does with each: the acting person (D5), role checks (the
holder), mentions and the inbox (not written), typing and "who is here" (not shown), the asker
rule for prompts (the holder answers), the operations log (silent).

**D4. One implementation.** Feature chats are rooms and every other chat is a session that is no
room, in both modes. The solo single-chat path is deleted: the bridge's `inner.chat`,
`Out::Delta`, `subscribe_chat`, `chat_snapshot(for_holder)`, `chat_session_id`,
`last_chat_owner` and its busy check; `ChatFrame::Snapshot` and `ChatFrame::Delta`; the
sessionless `Send`; the web's `soloSnapshotAtom` and, for a feature's chats, the end-then-start
flow (D2 keeps it for a session that is no room). No third path is
added: where the modes must differ, one function takes the difference as a value (the audience,
the acting person, a `BridgeConfig` option).

**D5. One local author; the holder writes in every chat.** A solo planner has no people. Every
chat and message is stored under one fixed author (`local`). The authoring holder stays solo's
write gate and covers the whole planner: the holder's browser (all its tabs) posts, withdraws,
stops, ends and answers prompts in every chat; every other browser reads every chat live. The
first message of a free planner takes authoring. Authoring frees when no session is live or
after the 10 minute grace period, as today. The trigger is new: on every `BridgeEvent::Ended` of
a session that is not a background session, the solo wiring releases the current holder unless
another such session is still live or a lease is held (`chat/release.rs` `release_unless_open`).
It releases whoever holds, so it needs no recorded starter. The room path takes authoring in
one place: a solo `post` asks `require_authoring` with `Take::TakeIfFree` before it stores
anything, and every other room command and session control asks with `Take::HolderOnly`. A
post that took authoring and is then refused, or whose launch fails in the room worker (the
hand-off returns the error to the posting connection's thread), gives it back through
`release::give_back`, which frees only when no session that is not a background session is
live. A live idle session holds authoring; a dormant chat holds nothing. A read-only solo browser may not stop a turn (on
a hosted planner a viewer may): section 07 gives the holder every command. A solo post names a
feature of the project: any other name is refused with `No feature here.`, since roles answer
`Owner` for every name on a solo planner.

**D6. Solo chats live in their own records file.** Same store code and the same schema as
hosted, opened with every schema part, at `<runtime directory>/solo/records.sqlite` (the runtime
directory is per project, so the file is). `Records::of(ctx)` keeps meaning the hosted store;
rooms read `ctx.chat_records()`. Reasons: opening the hosted file with fewer parts drops hosted
tables; one file for both modes would show solo chats to hosted people under an author nobody
is; and leaving `Records::of` alone keeps comments, reviews, the inbox and live versions off a
solo planner without auditing every caller (28 files call it). A changed schema part is reset with a backup
beside the file, as the store already does; nothing migrates.

**D7. What ends a session and what it does to the chat, on a solo planner.**

| Event | Session | Chat |
| --- | --- | --- |
| End chat; Claude ends the chat | ends as on a hosted planner | ended, listed, readable |
| Holder away past the grace period | closing write for every live authoring session (`EndCause::GraceExpired`) | stays open, dormant, end cause `holder_away` |
| A pressure run starts | closing write for every live authoring session (`EndCause::Paused`) | stays open, dormant, end cause `paused` |
| First Ctrl-C or SIGTERM | closing write for every live session, all at once (`EndCause::Draining`) | stays open; dormant after the restart |
| Crash, then the next `loom plan` | a room's session is torn down; a session that is no room gets the closing write, then teardown | stays open, says it was interrupted by a restart |

A dormant chat has no session. Its next message starts a new Claude session (nothing resumes
Claude's own context) whose opening carries the earlier messages and Claude's final replies,
cut to the opening budget (`collab/rooms/compose.rs` `continuation`). This holds for every
dormant cause: `opening.rs` `OpeningBudget::for_chat` treats `planner_restart`, `holder_away`
and `paused` alike, `make_dormant` and `clear_sessions` take the cause as an argument, and the
opening's first sentence says `continues after a planner restart` for the first cause and
`continues after a pause` for the other two. Messages queued when a chat went dormant stay
stored and queued; the chat's next post delivers them oldest first, then itself. Nothing
delivers them at a run's end or at startup.

Rules the table rests on:

- **A stop.** The bridge's `drain` already ends every live session at once in both modes; this
  plan does not change it. All closing writes share one bound (`final_write_bound` plus slack,
  about 605 seconds), take no turn slot, and a second Ctrl-C exits at once. Solo arms no
  deadline; the 25 second deadline stays hosted-only. `chat/mod.rs` `install_shutdown` calls
  `rooms::flush` after the drain in both modes, so the room worker commits each closing turn
  before the process exits.
- **The grace period.** `follow_authoring` ends every live session of kind
  `SessionKind::Authoring` and no other kind: a pressure run ends its own sessions and a
  findings sort is a background session.
- **Crash recovery.** `rooms::restart::recover` runs before the bridge's recovery, as on a
  hosted planner, and returns the bridge session ids of the rooms it made dormant. Install hands
  them to the bridge (`Bridge::skip_closing_write`), which tears those sessions down. Every
  other recovered session gets the closing write when `BridgeConfig.closing_write_on_recovery`
  is set (solo: set; hosted: clear). Reason: a room's transcript is stored and its chat
  continues with it, while a recovered room session would otherwise run for up to 605 seconds
  attached to no chat, shown in place of the feature's list, with its turn recorded nowhere.
  The solo handler of `BridgeEvent::InputReturned` reads the event's session id. For a session
  in that id set it returns nothing to a composer and reports the texts as saved, so the bridge
  removes the session's directory: recovery has already put its undelivered messages back in
  the room's queue, and the room store is their one durable place. For every other session it
  does what it does today (the texts go to the prior holder's tabs and to
  `returned-input.json`; when that file cannot be written the bridge keeps the session's
  directory for the next start, and the retry again returns no room text). Until recovery
  returns, a message that needs a new session is refused with the bridge's busy text.

The bridge option `closing_write_on_recovery` is the one bridge difference on these paths. It
replaces the `rooms.is_none()` test in `recovery.rs` and touches no stop.

**D8. One turn cap.** Solo reads `plan.claude_turns`, default 4, the hosted key and default. The
cap is the gate's admission limit: a message is delivered to an idle session only while fewer
turns than the cap run, so idle chats cost nothing and a second chat waits its turn at a cap of
one. It is no bound on the turns observed: a turn Claude starts itself and a delivery confirmed
late are counted even at the cap (`gate.rs` `settle`), and this plan keeps that. Summary
sessions stay one at a time and a pressure step takes no slot. A session that is no room takes
a slot like a chat: with the cap reached its message waits in its queue, and the session view
shows it queued. A closing write takes no slot. An invalid stored value falls back to the
default, as `summaries/mod.rs` `solo_auto_enabled` treats its key.

Summary rebuilds wait for every open authoring turn. The rebuild controller keeps the set of
open `(session, turn)` pairs of `Authoring` sessions in place of one `open_turn`: it suspends
the scheduler when the set gains its first member and resumes it when the set empties;
`chat_idle` removes a session's pairs. This fixes hosted too.

Each consumer selects sessions by a positive set of kinds:

| Consumer | Kinds |
| --- | --- |
| Grace expiry (`follow_authoring`), the pressure close and pause (D13), the one-session rule of D2, the hosted write grant, the rebuild suspension | `Authoring` |
| Authoring release (`chat_open`), the turn-running guard of Restore, cost groups, `commands/owner.rs`, session access | `Authoring` and `Pressure` (`!kind.is_background()`) |
| The turn gate | every kind but `Pressure` |
| Rebuild attribution | `Authoring` and `Pressure` |

**D9. Writes.** Section 12's write table is unchanged and holds for every session. Nothing locks
a document between two sessions. What guards against a lost write: each turn's pins record the
hash of every file that changed while it ran, so "What a turn changed" and Restore show an
overwrite; Restore is refused while any turn of an `Authoring` or `Pressure` session runs; Save
keeps its opened-hash check and merge view; and the session brief tells the agent to read a
document again before changing it. The hosted write grant stays hosted-only.

A turn's changes are a project-wide diff, so two turns that overlap both list a file only one
of them wrote. The text store marks such a change and Restore refuses it, in both modes:

- **The mark.** `files/texts.rs` records, for each turn, the turns that were open at any moment
  while it was (`begin_turn` adds the new turn to every open turn's set and theirs to its own).
  A changed path of a turn is `shared` when a turn of that set also lists the path as changed.
  The mark is set at whichever of the two turns ends second, on both, and is kept with the pins.
  A turn whose concurrent turn has fallen out of the 64 kept turns keeps the marks it has.
- **What it does.** `review/turn_routes.rs` reports `shared: true` on such a file of "What a
  turn changed". `review/restore.rs` `restore_file` refuses it, before any write, with `Another
  chat's turn ran while this file changed. Restore is not available for it.` The web shows that
  line in place of the file's Restore button.
- **What stays.** A file changed by a turn that overlapped no other turn that changed it
  restores as today. Telling the two writers apart needs evidence the bridge does not receive
  (no hook event names a written file); knowledge-distill records that as a concern.

**D10. Cost.** No new display. The planner's token pass groups by session in both modes
(`chat/background/groups.rs` `session_groups`), so each chat is its own group.

**D11. One panel.** `roomAudienceAtom` (`people` or `claude`) is the one mode value the chat
panel reads. Solo shows no people stack, typing line, mention list, mention notice or count,
author name, "Everyone ..." line, follower or nickname. Words: `Message Claude`, `Send`, `Stop`,
and a solo guide of three points: `Your first message starts the chat.`, `Every message goes to
Claude.` and `Your other chats on this feature keep running.` The hosted guide keeps its one
line (`room-guide.tsx`) and gains none. A solo
feature with no open chat shows the new chat first; one with an open chat shows the list. Send
to author stays solo-only and attaches into the chat the holder has open. Settled details:

- **The Chat button's count.** `N decisions waiting` is the pending prompts of the chat shown
  plus one for every other chat of the feature whose list row says it needs an answer; the chat
  shown is never counted through its list row as well. The button's accessible name carries the
  same number. Answering a prompt lowers both.
- **One draft per chat.** Text, mentions and attachments are one draft, keyed by project and
  target (the feature and the chat, or the feature's new chat), kept in local storage under
  `loom-plan:<project key>:draft:<target key>`, in both modes. A source attachment that carries
  a thread stays in memory only, as today. The chips drawn are the open target's, a post takes
  its own target's attachments and clears only those, and a handler that awaits before it
  fills a draft (`suggestion-cards.tsx` Attach, `attachments/add-to-chat.tsx`) reads its target
  before the await. The composer of a session that is no room keeps `draftAtom` and its key, so
  a draft stored before this plan is still there on Home; nothing is copied into a room draft.
  This fixes hosted too: an attachment no longer leaves with another chat's post.
- **The open-items pill.** The new-chat view keeps `<ContextPrompts room={{ feature, chat: null
  }} />`. A press fills the new chat's draft and no other, and the pill shows while another chat
  of the feature works.

- **The default view.** `roomViewAtom` keeps its order: an opened chat, then the reader's own
  choice, then the `session` view when the screen has a session that is no room (live, or
  concluded in this tab), as on a hosted planner. Only the last step differs by audience: for
  `claude` it is `list` when the feature's list holds a chat whose state is not `ended`, `new`
  when the list has arrived and holds none, and `list` while no list frame has arrived, so the
  new chat never flashes before the list loads.
- **The reader.** `room-audience.ts` also exports `readerIdAtom`: the person id on a hosted
  planner, `local` on a solo one. Every room component that compares an author or an asker with
  the reader reads it. On a solo planner every browser therefore sees a pending prompt; Allow,
  Deny, withdraw, edit and the returned-text refill are drawn when `canAuthorAtom` is true.
- **Solo extras in the room views.** The room views draw `SuggestionCards` and
  `ConfigBlockNotice` for the `claude` audience, since they replace `ComposerArea` on a feature
  screen.
- **The pressure dialog** says `Pauses your open chats while it runs; they stay listed.` when a
  chat of the feature is not ended, in place of the line that names one chat it ends.
- **Names that stay.** `snapshotAtom` stays exported from `chat/model.ts` and writable: a write
  seeds the session snapshot of the session it names and the read is the screen's session.
  `sendMessage`, `endChat`, `interruptChat` and `startChat` keep their signatures and take the
  session id from the session the panel shows. The 24 files and the callers named in "What the
  tree does today" then need no edit for these names. `confirmEndFirst`, `endCurrentChat`,
  `elsewhereRefusal` and `elsewhereSessionAtom` stay for a session that is no room (D2).

**D12. The wire names every session.** `ChatCommand::Send` carries `session`; `Withdraw`,
`Permission`, `AllowSessionFetches`, `AllowFetchHost`, `AskFetchesAgain`, `Interrupt` and `End`
carry `chat` for a room or `session` for a session that is no room (the two fetch commands have
neither field today and reach their session only through the implicit pick). `ConfirmKickoff`
carries `session`, the kickoff's own session, which is never a room's; `SetAsideKickoff` routes
by the `session` it already carries. The web sends each: `new/proposal.tsx` names the kickoff
session on `confirm_kickoff` and on the `send` that follows it, and the fetch controls name the
chat or session whose prompt drew them. The implicit pick (`chat/controls.rs` `implicit_id`) is
removed. `solo-rooms` adds the fields as optional, each
with `#[serde(default, skip_serializing_if = "Option::is_none")]` so the fixtures still
round-trip, and refuses a `send` without a session with `This message names no session.`, a
control that names neither with the text of `NO_CHAT` in `chat/dispatch.rs`, and a control that
names both with `This command names both a chat and a session.`. A `send` that names a room's
session is refused with `Use the room's composer.` in both modes: a room takes posts. On a
hosted planner the access check of a command that names a session is the named session's own
(`chat/access.rs` `session_access(ctx, Some(id))` and its `require`), so only a person who may
address that session writes into it. `server-cleanup` makes
`session` required on `send` and on `confirm_kickoff`, and removes `ChatFrame::Snapshot` and
`ChatFrame::Delta`. This changes hosted in one way: a hosted session that is no room takes a
`Send` that names it, and its kickoff and fetch controls name it.

**D13. Pressure and run stay solo-only.** A run pauses every open chat (D7) and a message for
Claude is refused with `A pressure run is in progress.` until it ends. Settled details:

- **The close.** `close_chat` ends every open authoring session first
  (`EndMode::FinalWrite, EndCause::Paused`), then waits for the whole set against one deadline
  of the closing write's bound, tracking ends by session id and counting a session that is
  already gone as ended. Waiting for one session at a time would let the others start new turns
  and would cost one bound per chat.
- **Prompts.** `EndCause::Paused` denies pending and new permission prompts with
  `DenyReason::SessionEnded` and the text `the chat is pausing: a pressure run is starting`, so
  a prompt in a chat nobody is looking at cannot hold the run for the whole bound. It never
  uses the holder-away text: the holder is present.
- **The refusal covers every way to reach Claude.** The single-chat capacity check is what
  refuses a chat during a run today, and rooms mode lifts it. `ctx.refuse_claude()` answers
  `A pressure run is in progress.` on a solo planner while `pressure::run_active(ctx)`, and
  post, the room worker's delivery, `start`, `send`, the kickoff commands and offer starts all
  pass through it. The run's own steps and summary rebuilds do not. This check answers the
  author early; it is no lock.
- **The bridge orders a run against a launch.** A post can pass `refuse_claude`, be stored and
  wait for the room worker while a run claims its slot. The bridge closes that window under its
  own lock. `Bridge::pause_authoring(&self, reason: &'static str) -> Vec<String>` sets a pause
  and returns the ids of every `Authoring` session that is neither ended nor failed, one still
  preparing included; while the pause is set `check_capacity`, which `reserve` runs under the
  same lock that inserts a session, answers `BridgeError::Busy(reason)` for an `Authoring`
  start. `Bridge::resume_authoring(&self)` clears it. A run calls `pause_authoring("A pressure
  run is in progress.")` right after its claim and before `close_chat`, which ends exactly the
  returned sessions; it calls `resume_authoring` wherever it releases the claim (the run's end,
  its failure, a refused start). A start is therefore either in the returned set and paused
  with the others, or refused; none launches beside the run. `Pressure`, `Summary` and
  `FindingsSort` starts ignore the pause.
- **A message accepted just before the run.** Its launch is refused by the bridge. The room
  worker's existing failure path keeps it: the message goes back to `Queued`, the chat to
  `Idle`, both stored and listed, and the author's post gets a failed result with `A pressure
  run is in progress.` (a `Busy` text passes the room refusal filter unchanged). The chat's next
  post after the run delivers it first (D7). A post made later is refused by `refuse_claude`
  before it is stored.

**D14. A posted message is part of the chat.** A queued solo message is stored and every browser
sees it, as on a hosted planner; only the holder withdraws it, and a returned text goes to the
holder's tabs only. For a session that is no room, queue text stays with the holder's tabs: the
solo publisher blanks the text of queued messages in every `session` and `session_snapshot`
frame it sends to a connection that does not hold authoring, at connect and afterwards
(`Bridge::chat_snapshot_of` always returns the holder's view).

## What happens to each solo behaviour

| Solo behaviour today | Decision | Spec |
| --- | --- | --- |
| One authoring chat per planner | Removed; one session per open chat (D1, D8) | 07 "Session kinds", vision Decisions |
| New chat ends the live chat after "End the current chat first?" | Removed for a feature's chats (D1); kept for a session that is no room, of which solo runs one at a time (D2) | 08 "Starting a chat", "Ending a chat" |
| Drafts survive a reload | Kept, one draft per chat, attachments included (D11) | 08 "Drafts" |
| The holder rule | Kept, planner-wide over every chat (D5) | 02 "Several people, one author", 07, 12 "Browser identity and the authoring holder" |
| Grace expiry ends the chat with a closing write | Changed: closing write, chats stay open (D7) | 07 "Interrupt and end" |
| Pressure offer and run; the run closes the open chat | Kept solo-only; the run pauses chats, denies their open prompts and refuses every message for Claude until it ends; the dialog says it pauses the open chats (D13, D11) | 11 "The dialog", 08 "Pressure runs" |
| Run offer and hand-off | Kept, unchanged | 11 |
| Kickoff | Kept as a session that is no room; its messages and its confirm name the session; refused while another session that is no room is live, as today (D2, D12) | 07 "Kickoff", 08 |
| Summary rebuild sessions | Kept; rebuilds are attributed per session and wait for every open authoring turn (D8) | 04, 07 |
| Send to author | Kept solo-only; the suggestion cards show in the room views and Attach lands in the open chat (D11) | 10, 12 "Suggestions and restores" |
| Returned input after a restart | Kept for sessions that are no room; a room's queued messages are stored, re-queued and delivered at the chat's next post, and are never also returned to the composer (D7) | 07, 08 "Queued messages" |
| Permission prompts | Changed: answered in the chat that raised them, by the holder; every browser sees a pending prompt; a waiting chat shows in the list and on the Chat button (D3, D11) | 08 "Permission prompts" |
| Turn footer, "What a turn changed", Restore | Kept; Restore refused while any session's turn runs, and for a file that two overlapping turns changed (D9) | 08 "What a turn changed", 12 |
| Background tasks line | Kept; grouped per session (D10) | 08 |
| Slash commands | Kept; a slash line reaches Claude bare, the command list is per session | 08 "Composing and sending" |
| Attachments | Kept; the room `post` carries them | 08 "Attachments", 10 |
| "Always allow <host>" on a fetch prompt | Kept in solo (`standing_host_grants`); the two fetch commands name their chat or session (D12) | 12 |
| Closing write at Ctrl-C and at recovery | Ctrl-C: kept for every live session. Recovery: kept for a session that is no room; a room's session is torn down and its chat continues from the stored messages (D7) | 07 "Interrupt and end", "Crashes and kills" |
| An ended chat is readable until the next chat starts; a restart shows none | Changed: a feature's chats are stored (D1, D6). A session that is no room is readable after its end only in the tabs open at its end (D2) | 07 "Reattaching and resume" |

## Relation to other plans

- **Before the run.** `doc/plans/` is untracked. `loom run` refuses to start until this plan
  and its ten briefs under `doc/plans/briefs/solo-multi-chat/` are committed on the base branch
  (`loom plan verify` lists them); a stage worktree holds committed files only. No sibling plan
  has to run first.
- **The delegation-doctrine plan has run.** Its `chat-guidance` stage is merged, so the tree
  already holds what it built: the open-items pill (`web/src/plan/chat/context-prompts.tsx`,
  mounted by `room-content.tsx` above a new chat's box), the `loom plan refs` and ending
  paragraphs of `loom/src/planning/guidance/text/common_brief.md` (pinned by
  `loom/src/planning/guidance/ending_contract_tests.rs`), and a paragraph of
  `doc/product/feat-planner/section_08.md` that says the pill row stands `On a hosted feature`
  above a new chat's box. After this plan the pill shows on every feature, so the spec worker
  rewrites that sentence, and adds its brief sentence outside the pinned paragraphs. The pill's
  tests (`context-prompts.test.tsx`, `open-items-prompt.contracts.test.tsx`,
  `composer-concluded.test.tsx`, `start-chat-access.test.tsx`, `rooms-composer.test.tsx`) pass
  with their assertions unchanged unless they pin the single solo chat. That plan's archived
  text (`doc/plans/archive/DONE-PLAN-delegation-doctrine-and-agent-tree.md`) puts a blocking
  amendment on this plan's `web-panel` stage, and this plan carries it: the new-chat view keeps
  the mount `<ContextPrompts room={{ feature, chat: null }} />`, a wiring entry pins the
  literal, and a named test proves the pill on a solo feature (D11).
- **`doc/plans/PLAN-live-test-lane.md` edits test files this plan also edits.** Its
  `test-escape-policy` stage adds a `require_live_profile` or `require_facility` guard to single
  functions of `loom/tests/plan_session_bridge_e2e.rs`,
  `loom/tests/plan_session_bridge_e2e/operator.rs`, `loom/tests/plan_chat_operator.rs`,
  `loom/tests/planning_guidance_operator.rs` (where it also deletes `missing_prerequisites`)
  and `loom/src/plan_server/ws/tests.rs`; its `confinement-hardening` stage edits
  `loom/src/plan_session/sandbox/tests.rs` and `tests_kinds_fixture.rs`, which this plan's
  `loom/src/plan_session/**` territory covers and does not edit. Plans run one at a time, so
  the second runs on the first's tree. Whichever plan runs second keeps the other's work: a
  worker of this plan never removes or weakens such a guard, and moves a guarded test to the
  per-session API with its guard in place; that plan's workers guard the tests as this plan
  left them. No contract of either plan changes, so neither needs an amendment.
- **`doc/plans/PLAN-ignored-plan-inputs.md`** changes one sentence each of `common_brief.md`
  (`Later stages read the committed briefs;`), `doc/product/feat-planner/section_11.md` (what
  `loom run` refuses) and `section_09.md` (which briefs a later stage reads). This plan's spec
  worker leaves those three sentences as it finds them. Either order merges.
- No other plan under `doc/plans/` touches the session bridge, rooms or the chat panel. Every
  plan shares `loom/maintainability-baseline.txt` and the knowledge files; plans run one at a
  time.
- The follow-up D2 leaves open (chat lists for standalone plans and the project) would be a plan
  of `planner-collaboration`, since it changes the hosted model.

## Testing in each mode

- **Rule.** Every consumer of the per-session stream and every room command gets a test on a
  solo planner beside its hosted one
  (`doc/loom/knowledge/mistakes/planner-rooms-and-reviews.md`, "A Second Publish Stream Silenced
  One Mode"). The briefs list the cases.
- **Frozen contracts.** `solo-rooms`: fourteen Rust contracts through the room test harness,
  the store and the launch path. `web-panel`: seven web contracts through the mounted panel.
  `server-cleanup`: three Rust contracts on the final wire and the bridge.
- **Named tests.** Behaviour a frozen contract cannot reach from the plan text alone is bound by
  test names this plan pins in each stage section. An acceptance command checks that each name
  exists in the tree, and the module-tree runs below execute them. A Rust function with a
  pinned name that is no test fails `clippy` as dead code.
- **Stage gates run whole module trees.** Every stage that changes Rust runs
  `--lib plan_server::` and `--lib plan_session::`, so hosted tests and the consumers outside a
  worker's own directory (`ws`, `commands`, `live`, `summaries`, `concept`, `guidance`,
  `tests`) run in the stage that could break them. Every stage that changes the web runs every
  planner test (`vitest run src/plan`). The full Rust suite, including `plan_server_cli` and the other
  integration targets, runs in integration-verify.
- **Bridge probes.** `plan_session_bridge_core_contracts`, `plan_session_bridge_runtime_contracts`
  and `plan_session_bridge_e2e` run in both stages that touch the bridge; `server-cleanup` moves
  them off the deleted API. The e2e target skips its tmux tests where tmux cannot run.
- **Hosted journeys.** `scripts/hosted-journeys.sh --only rooms --only rooms-prompts --only
  restart <loom binary> <out dir>` must pass as before. The script prints PASS or FAIL for each
  journey and has no `--strict`; its `restart` journey reconnects a document and restarts no
  chat. Integration-verify runs it and records a FAIL that names a tmux socket or a browser
  launch as refused by the sandbox.
- **A solo journey.** `two chats on one feature` plays operator steps 1 to 5 below.
  `scripts/plan-journeys.sh [--strict] <loom binary> <out dir>` runs it and prints PASS, FAIL or
  PENDING for each journey (`--strict` turns PENDING into a failure). Journeys J1 to J8 keep
  their planner and their fake `claude`, which sleeps and never answers (J8 counts those
  sleeps). The new journey gets its own planner, started by the script after J8 on a fresh copy
  of the project, with the hosted kit's scripted responder on `PATH` in place of the sleeping
  fake (`web/scripts/hosted/fake-claude/`, installed the way `web/scripts/hosted/harness.mjs`
  `startHosted` installs it, with a script of distinct replies). It runs in two phases, since
  only the shell can stop the planner:
  1. `before`: on the feature, a first message gets the first reply; Chats, New chat and a
     second message get the second reply in the second chat; the first chat is listed and takes
     a follow-up that gets the third reply; the second chat is ended and stays listed under
     Ended, read-only; a second, independent browser context (a new context has its own browser
     id) opens the same launch URL, lists and reads both chats and has a disabled box.
  2. The script stops the planner with SIGTERM, waits for its exit, starts it again on the same
     project and runtime directory and reads the new launch URL.
  3. `after`: both chats are listed; the first opens with its three messages and their replies
     and takes a new message, which gets the fourth reply.
  The driver `web/scripts/plan-journeys.mjs` takes `--journey=two-chats --phase=before|after`
  for these runs, and without them runs J1 to J7 as today. The journey is PENDING, with the
  reason, where tmux, a loopback port or a browser is missing, and a PENDING journey is
  outstanding verification, never a pass. Should the scripted responder not drive a solo
  session, the worker reports it; the journey then keeps the observations a silent fake allows
  (two chats listed, neither ended by the other, the second browser read-only) and throws
  `Pending` for the rest, naming what is missing. The contracts
  `a-restarted-solo-planner-keeps-its-chats`, `a-solo-launch-opens-the-solo-store` and
  `ending-the-last-chat-frees-authoring` prove the same behaviour without a browser.
- **The browser layout check.** `cd web && bun run test:browser` runs
  `web/scripts/chat-layout-test.mjs`, which plays chat frames over a mocked socket and presses
  `.chat-composer-send button` on routes that are no feature, where the composer stays. CI runs
  it; `web-panel` runs it after its wave and integration-verify runs it again, each where a
  browser can start, and records a refused launch as refused.

What an operator sees when the plan is done, on `loom plan` without `--hosted`:

1. On a feature, send a message. Claude answers.
2. Press Chats, then New chat, and send another message. Claude answers in the second chat. The
   first chat is still listed and takes a follow-up.
3. End the second chat. It stays in the list under Ended and opens read-only.
4. Stop `loom plan` and start it again. Both chats are listed. The first opens with its
   messages and takes a new message.
5. Open the planner in a second browser. It lists and reads both chats and cannot write.

## Risks

- **`solo-rooms` is the large stage.** Its lead owns the room and chat wiring as one design (the
  acting-person seam runs through every command), so it cannot be split without a half-converted
  tree that fails solo's chat tests. The lead is expected to run past 30 minutes; the bridge,
  consumer and spec workers run beside it on pinned interfaces. Estimate: 90 minutes with one
  review round.
- **Solo behaviour hidden in the bridge's non-rooms branches.** Two are settled as options
  (`closing_write_on_recovery`, `standing_host_grants`). The bridge worker walks every other
  branch and keeps solo's behaviour behind an option where the inventory above keeps it. The
  walk done for this plan found fifteen sites in eleven files and no third behaviour to keep:
  the rest are the capacity check and the kept ended chat (D1, D2), the always-queued send
  (D8), the publish stream (D4) and turn-slot machinery that rooms mode extends.
- **A changed struct or command breaks files far from the change.** `BridgeConfig` literals and
  `ChatCommand` literals sit in test files of other directories and under `loom/tests/`. Each is
  assigned to a worker in the stage tables, and the first step after each wave is
  `cargo clippy --all-targets`, which compiles them; `cargo build` does not.
- **The solo web app does not work between the first and second merge.** After `solo-rooms` the
  server sends room frames the old panel ignores. This lasts only inside the run; the bundle is
  rebuilt in integration-verify.
- **Tests that pin the single chat change.** Both lead briefs name the files; each changed
  assertion is reported with the Decision that retires it and is named on the stage's INTEGRITY
  line for the reviewers.
- **Hosted regression.** Hosted tests keep every assertion in every stage, with two named
  exceptions: the test of `hosted/access/commands_tests.rs` that pins the refusal of a hosted
  `Send` (D12 retires it for a session that is no room), and literals that gain a field.
  `chat/config.rs` sets both bridge options from `ctx.is_hosted()` in the one production
  literal; `Records::of` does not change. The three shared fixes that reach hosted (the
  `shared` mark of D9, the rebuild suspension of D8, one draft per chat of D11) add assertions
  and remove none: a hosted test that pins an attachment leaving with another chat's post, or
  a rebuild resuming under an open turn, pins the defect and is named on the INTEGRITY line.
- **The `shared` mark withholds Restore from the turn that did write the file** whenever another
  turn overlapped the write. That is the safe side; the store cannot tell the writers apart.
- **The room chunk now loads on a solo planner.** It is a lazy chunk; `web/scripts/bundle-check.mjs`
  runs in integration-verify's build.

## Questions for the owner

The plan proceeds with the stated default on each.

1. **Chat lists off a feature.** Home, a standalone plan and Files keep unstored
   conversations with no list (D2). Say so if those should get stored chat lists too; it is a
   follow-up plan that also changes the hosted spec.
2. **Ctrl-C with several chats.** Solo keeps the closing write, now for every live chat. All of
   them run at once inside one bound of about 10 minutes, and a second Ctrl-C exits at once
   (D7). The alternative is to arm hosted's 25 second deadline on a solo planner too.
3. **Implementation lane.** `loom usage --quota` had no fresh data when this plan was written,
   so every stage runs on Claude workers. `server-cleanup` is the one stage whose units would
   suit Codex.
4. **A chat's session after a crash.** Recovery tears a room's session down and the chat
   continues from its stored messages, as on a hosted planner; only a session that is no room
   still gets the closing write (D7). The alternative keeps the closing write for a room's
   session too, which needs the recovered session tied back to its chat and a panel rule for it.
5. **Open prompts when a pressure run starts.** The run denies them, so it never waits on a
   prompt in a chat nobody is looking at (D13). The alternative leaves them answerable, as the
   single chat's prompt is today, and lets the run fail after the bound when one is not
   answered.
6. **One chat at a time outside a feature.** Solo keeps today's rule for a session that is no
   room: one at a time, New chat ends it first, and a kickoff waits for it (D2). The
   alternative lets several run, as hosted does, and needs a list of them in the panel.
7. **A feature deleted and created again under its name** lists the earlier chats (D2). The
   alternative clears a feature's chats when its directory is gone, which needs a deletion
   event the solo planner does not have.
8. **Restore after overlapping turns.** A file that changed while two chats' turns overlapped
   offers no Restore from either turn (D9). The alternative attributes each write to its
   session from a `PostToolUse` hook event, which the bridge does not receive today.

## Execution Diagram

```mermaid
graph LR
    solo-rooms --> web-panel
    web-panel --> server-cleanup
    server-cleanup --> integration-verify
    integration-verify --> knowledge-distill
```

No knowledge-bootstrap: the planner's tier-1 and tier-2 knowledge already describe this code and
`loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt` reports no issue.

## Stages

### 1. solo-rooms

Exists because of Q1 and Q4. Q1: the web stage needs the solo server to speak the room protocol
before it can prove a panel against it. Q4: server, web and cleanup in one stage pass 500,000
tokens. The spec rewrite and the session-brief sentence ride here as a worker, since this stage
settles the server behaviour they describe.

Four rows: a `loom-lead-engineer` for the room and chat wiring, a
`loom-senior-software-engineer` for the bridge options (concurrency, and a judgment call per
branch), and two `loom-software-engineer` workers for the stream consumers with the pressure
run and for the spec. Interfaces are pinned in the stage's `common.md`, so all four start
together.

What each worker builds beyond the Decisions. The briefs repeat these; where a brief and this
plan differ, the plan is right.

L1 (rooms and chat wiring):

- **The store reaches every reader.** Every `Records::of` in `collab/rooms/` outside its tests,
  in `chat/scope.rs` `room_feature` and in `records/mod.rs` `on_feature_deleted` becomes
  `ctx.chat_records()`. `launch.rs` `prepare_context` calls `ctx.open_solo_records()` in its
  `Mode::Solo` arm, so a failure stops `loom plan`. `install_rooms` reads `ctx.chat_records()`
  and returns `Ok` without installing rooms when there is none, which only a test context that
  never opened a store can produce; `chat::install` callers in `guidance/tests/` and
  `summaries/` keep working unchanged.
- **The mode checks of `chat/dispatch.rs` go.** Room commands reach `collab::rooms::handle` in
  both modes, a `Send` names its session in both modes, and a `Start` that names a feature or a
  feature's plan is refused in both modes (D2).
- **A solo tab stays in its room and hears its list.** `ws/hub.rs` gains
  `pub fn connections(&self) -> Vec<ConnId>`; `room.rs` `tick` uses it on a solo planner in
  place of `signed_in_connections()`; `list.rs` sends a list refresh to every connection on a
  solo planner. `hosted/push.rs` keeps its rule for hosted.
- **No hosted side effect.** `rooms/oplog.rs` takes the context and writes nothing on a solo
  planner (its callers are in `deliver.rs` and `finish.rs`). `post.rs` demotes a message to
  people when Claude is refused; on a solo planner it refuses the post with the refusal's text.
- **Session ends.** `make_dormant` and `clear_sessions` take the end cause; `on_session_end`
  keeps its signature; `opening.rs` and `compose.rs` follow D7. `recover` returns the bridge
  session ids of the rooms it made dormant; `install_rooms` passes them to
  `Bridge::skip_closing_write` before `spawn_recovery` and keeps them for the
  `InputReturned` handler (D7). `install_shutdown` flushes rooms in both modes.
- **Authoring.** The take, the give-back and the release trigger of D5; `follow_authoring` ends
  authoring sessions only and republishes the holder's name to the view of every live session,
  through `with_holder`.
- **One session outside a feature.** The solo refusal of D2, on `start`, `continue_kickoff` and
  kickoff starts.
- **Returned input.** The `InputReturned` handler reads the session id and answers as D7 says.
- **A reader stays subscribed.** A solo connection that opened a chat keeps receiving its
  message, queue and ended frames and the feature's list frames for as long as it is connected,
  with no reopen: the tick and the list refresh below are what keep it.
- **Publishing.** One publisher in both modes. Solo sends `session` and `session_snapshot`
  frames to every connection, with queue text blanked for a connection that does not hold
  authoring (D14).
- **Controls.** `implicit_id` goes; the two fetch commands gain their fields, `ConfirmKickoff`
  gains `session` and `SetAsideKickoff` routes by its own (D12). `chat/controls.rs`
  `session_control` answers `UNAVAILABLE` today for every room command on a solo planner; that
  arm goes with the mode checks.
- **Cost groups.** `chat/background/groups.rs` and `chat/background/mod.rs` group by session
  in both modes (D10); both read `chat_session_id()` today.
- **Literals and tests outside the directory.** L1 sets both new `BridgeConfig` fields in
  `chat/config.rs` (`closing_write_on_recovery: !ctx.is_hosted()`,
  `standing_host_grants: !ctx.is_hosted()`) and in `collab/rooms/test_host.rs`, in its first
  edit. `loom/tests/plan_chat_operator.rs` moves to the room path: it posts to the feature,
  names its chat on every control and reads `bridge.sessions()` and `chat_snapshot_of(id)`.
  The description of `plan.claude_turns` in `user_config/keys_hosted.rs` stops saying it is for
  the hosted planner.
- **The turn cap.** The solo install reads `plan.claude_turns` on the installing thread and
  never passes zero to `Bridge::enable_rooms`: zero or an unreadable value falls back to the
  default (D8). The bridge's zero-cap warning goes to the hosted operations log
  (`hosted::oplog::emit`) and stays a hosted-only path.
- **New code in new modules.** `context.rs` is at 375 lines: the two new methods go into a new
  sibling module. The same holds for every file listed near the limit in "What the tree does
  today".

S1 (bridge):

- The option is `closing_write_on_recovery` and its one site is the `final_write` line of
  `recovery.rs`; no stop reads it. `Bridge::skip_closing_write(&self, sessions: Vec<String>)`
  names sessions that recovery tears down whatever the option says.
- `EndCause::Paused` gets its own arm where `Session::end` chooses what to deny (D13); every
  other bridge branch treats it as it treats `Holder`.
- `Bridge::pause_authoring` and `Bridge::resume_authoring` (D13). The pause is a field of the
  bridge's inner state, read by `check_capacity` and set and listed under one lock hold. Ending
  a session that is still preparing works as ending a live one.
- A summary rebuild is attributed to its own session (`bridge/rebuilding.rs`), as the inventory
  table says, and never to the single chat.
- `enable_rooms` keeps its signature and its zero-cap warning in this stage; L1 never passes it
  zero on a solo planner.
- A struct literal has no default: S1 adds both fields to the literals in
  `bridge/harness.rs`, `bridge/before_turn_contract_tests.rs`,
  `loom/tests/plan_session_bridge_e2e.rs`, `loom/tests/plan_session_bridge_*/**` and
  `plan_server/concept/tests_rebuilds.rs`, each with solo's value (`true`). W1 does the same in
  `plan_server/summaries/rebuilds/tests_bridge.rs`, which is in its territory.

W1 (consumers, the pressure run, Restore and rebuilds):

- Each consumer selects sessions by the kinds D8's table gives it. The predicates in
  `commands/owner.rs` and `review/turn_routes.rs` are already `!kind.is_background()`; what
  moves is the solo arm of `turn_routes.rs`, which reads `Bridge::turn_running()`, onto the
  arm hosted uses.
- `close_chat` follows D13 and ends the sessions `pause_authoring` returned. The run pauses the
  bridge after its claim and resumes it wherever it releases the claim (`pressure/driver.rs`
  `accept`, `pressure/install.rs` `end` and `unclaim`, and `pressure/recover.rs` where a run
  is taken up again). W1 exposes `pub(crate) fn run_active(ctx: &PlanContext) -> bool` from
  `pressure` (the `PressureRunning` flag: true from the claim until the run ends or fails);
  L1's `refuse_claude` calls it. `live/presence/install.rs` `chat_name` reads the per-session
  API. After `review/turn_routes.rs` moves, `Bridge::turn_running` has no production caller;
  `server-cleanup` deletes it.
- **The `shared` mark of D9**: the concurrent-turn sets and the mark in `files/texts.rs` (new
  code in a new module under `files/texts/`), `shared` on the files of
  `review/turn_routes.rs`, and the refusal in `review/restore.rs`.
- **The rebuild suspension of D8**: the open set in `summaries/rebuilds.rs` and
  `summaries/rebuilds/session.rs`. `summaries/scheduler.rs` does not change.

W2 (spec): also `doc/product/feat-planner/section_01.md`, `section_09.md` and `section_10.md`,
which cite the single authoring session (every hit of `one authoring session` under
`doc/product/feat-planner/` is rewritten: `index.md`, sections 01, 07, 08, 09 and 11), and the
pill sentence of section 08 named in "Relation to other plans". Section 08 "Drafts" says a
draft and its attachments belong to one chat; sections 08 and 12 say what the `shared` mark
does to Restore. `doc/product/planner-collaboration/section_05.md` "Starting a chat" is stale
against `collab/rooms/address.rs` today: it says a first message without `@claude` says
nothing to Claude and that only `@claude` starts Claude's session. W2 rewrites it to the rule
the code has and this plan keeps for hosted: a message reaches Claude when it says `@claude`,
is a slash command, opens an offer, or continues the sender's conversation with Claude and
names nobody; a message that names a person goes to people; a commenter's `@claude` goes to
people with the note.

Named tests of this stage (function names, any module of the worker's territory):

| Test | Worker | Proves |
| --- | --- | --- |
| `close_chat_pauses_every_open_session` | W1 | two open sessions are ended with `Paused` before either is awaited, and both ends are awaited against one deadline |
| `a_pressure_run_refuses_every_message_for_claude` | L1 | with the run flag set, a post, a `start` and a `send` each answer `A pressure run is in progress.` |
| `paused_denies_open_prompts` | S1 | an end with `Paused` denies a pending prompt with the pausing text |
| `recovery_tears_down_a_skipped_session` | S1 | with `closing_write_on_recovery` set, a session named to `skip_closing_write` gets no closing write and another session gets one |
| `a_paused_bridge_refuses_an_authoring_start` | S1 | `pause_authoring` returns the live authoring sessions, one still preparing included; an `Authoring` start then answers `Busy` with the reason while a `Pressure` start succeeds; after `resume_authoring` an `Authoring` start succeeds |
| `a_post_accepted_as_a_run_starts_launches_no_session` | L1 | with the bridge paused and the run flag still clear (the window between a post's acceptance and its launch), a solo post is stored, its result is not ok with `A pressure run is in progress.`, its message is `Queued` and its chat `Idle`, `bridge.sessions()` holds no `Authoring` session, and after `resume_authoring` the chat's next post delivers the first message before itself |
| `restore_is_refused_for_a_file_two_turns_overlapped` | W1 | turns A and B of two sessions are open together and the file changes once while both are; both turns list it with `shared`, `restore_file` from A answers the refusal text of D9 and the file on disk still holds the new text; a file changed in a turn no other turn overlapped restores |
| `rebuilds_wait_for_every_open_authoring_turn` | W1 | with turns A and B open the scheduler stays suspended after B ends and resumes after A ends, and the same in the other order |
| `a_cap_of_one_runs_two_chats_in_turn` | L1 | on a solo planner with `plan.claude_turns` 1, two chats post: `turn_slots()` shows one running and one waiting; when the first turn ends the second chat's message is delivered |
| `ending_one_of_two_chats_keeps_authoring` | L1 | with two live chats, ending one leaves `is_holder` true for the holder and a second browser's post refused |
| `a_refused_first_post_gives_authoring_back` | L1 | on a free planner a post to an unknown feature is refused and takes no authoring: a second browser's post is then accepted |
| `a_failed_room_launch_gives_authoring_back` | L1 | on a free planner a post whose launch the bridge refuses leaves authoring free |
| `a_solo_reader_hears_the_holder_without_reopening` | L1 | a second solo connection that opened a chat, kept connected past two ticks of the leave window, receives the holder's next message frame, the list frame and the ended frame with no reopen |
| `returned_input_reaches_the_holder_only` | L1 | a `queue_returned` frame goes to the holder's connections and to no other |
| `a_kickoff_confirm_names_its_session` | L1 | with a kickoff session and a room's session live, `confirm_kickoff` naming the kickoff session changes that kickoff and leaves the room's session untouched; the same command naming no session is refused with the text of `NO_CHAT` |
| `a_send_to_a_rooms_session_is_refused` | L1 | in each mode a `send` naming a room's session answers `Use the room's composer.` and the room holds no such message |
| `a_second_solo_session_outside_a_feature_is_refused` | L1 | with a live session that is no room, a solo `start` answers `A chat outside a feature is already open. End it first.` and starts none, while a post to a feature is accepted; after that session ends a `start` succeeds |
| `a_chat_left_by_an_away_holder_continues_with_its_history` | L1 | a chat made dormant with `GraceExpired` opens its next session with `continues after a pause` and the earlier messages |
| `recovered_room_input_is_not_returned_twice` | L1 | a restart with one pending message of a room's session and one of a session that is no room: the room's message is queued in its room once and is in no `queue_returned` frame, the other text is in exactly one, and the room session's bridge directory is gone |
| `a_solo_stop_commits_the_closing_turn` | L1 | the shutdown hook flushes the room worker on a solo planner |
| `a_solo_tab_stays_in_its_room_past_the_leave_window` | L1 | `tick` keeps a solo connection that has a room open |
| `a_solo_list_reaches_every_tab` | L1 | a second solo connection receives the list change after a post |
| `a_read_only_browser_gets_no_queue_text` | L1 | a `session_snapshot` sent to a browser that does not hold authoring has its queue text blank |
| `a_fetch_grant_names_its_session` | L1 | while two sessions run, `allow_fetch_host` and `ask_fetches_again` naming one of them succeed and change that session's fetch state only; each naming neither is refused with the text of `NO_CHAT` |
| `a_solo_post_to_an_unknown_feature_is_refused` | L1 | the post answers `No feature here.` and stores no chat |
| `a_solo_start_naming_a_feature_is_refused` | L1 | a solo `start` that names a feature answers `Use the room's composer.` and starts no session |
| `grace_expiry_ends_only_authoring_sessions` | L1 | a pressure session survives the grace expiry |

The stage also ends with no production read of the single chat under `loom/src/plan_server/`:
`chat_session_id()`, `chat_snapshot(..)`, `last_chat_owner()`, `subscribe_chat(..)` and
`turn_running()` answer for a chat that never exists once rooms mode is on. Today's readers are
in `chat/` (`dispatch.rs`, `publish.rs`, `lines.rs`, `draft_continue.rs`, `controls.rs`,
`access.rs`, `mod.rs`, `background/`), which are L1's, and in `pressure/driver.rs`,
`pressure/driver/step.rs` (a step's usage), `commands/owner.rs`, `review/turn_routes.rs`,
`live/disk/install.rs` and `live/presence/install.rs`, which are W1's. Each moves to
`bridge.sessions()`, `chat_snapshot_of(id)` or the per-session stream; an acceptance command
checks that none is left. The bridge keeps the functions until `server-cleanup`.

Risk walk:

- Untrusted input: none new; room posts already sanitise text and attachments.
- Filesystem paths: the solo store directory. Contract `the-solo-store-refuses-a-symlinked-directory`.
- Configuration propagation: `plan.claude_turns` on a solo planner. Contract `solo-reads-the-turn-cap`.
- Lifecycle and concurrency: restart, a second chat, the holder away, a pressure run, a chat's
  end. Contracts `a-second-chat-leaves-the-first-running`,
  `an-away-holder-or-a-pressure-run-leaves-chats-open`,
  `a-paused-chat-continues-with-its-history`, `a-restarted-solo-planner-keeps-its-chats`,
  `ending-the-last-chat-frees-authoring`, `a-solo-chat-survives-a-reopen`,
  `the-solo-store-is-its-own-file`, and the named tests on the stop, the pressure close and
  recovery.
- Reachability: the contracts dispatch through `ws::dispatch::dispatch`;
  `a-solo-launch-opens-the-solo-store` calls `prepare_context`, the function `start_owned`
  builds every planner's context with.
- Check-then-use and rule scope: the hosted role rule applied to solo, and the implicit session.
  Contracts `a-read-only-browser-reads-and-cannot-write`, `a-send-names-its-session`,
  `a-plain-solo-message-starts-claude`.
- Process I/O volume and external data: not touched.

### 2. web-panel

Exists because of Q1 and Q2: it needs `solo-rooms` merged, and `server-cleanup` rewrites the
wire fixtures its tests read, so the two cannot run side by side. A `loom-lead-engineer` owns
the panel and model; a `loom-software-engineer` owns help, the solo journey and the design
record, pressing the labels the design brief pins.

What each worker builds beyond the Decisions. The briefs repeat these; where a brief and this
plan differ, the plan is right.

L1 (panel and model) owns everything under `web/src/plan/` that W1 does not:

- **The wire types.** `api/schema-chat.ts` gains `session` (a nullish string) on `send`,
  `withdraw`, `permission`, `allow_session_fetches`, `allow_fetch_host`, `ask_fetches_again`,
  `interrupt`, `end` and `confirm_kickoff`, and `chat` on the two fetch commands; every sender
  in `chat/commands.ts`, `new/proposal.tsx`, `chat/permission-fetch.tsx` and
  `chat/fetch-grant-line.tsx` names its target (D12). `api/fixtures/chat-commands.json`
  gains entries that carry `session`; no fixture entry is removed or changed in this stage,
  because Rust tests parse the same files. `chat-room-commands.json` is unchanged.
- **A new chat's post keeps `chat: null`**, as `room-send.ts` sends it and the hosted tests pin.
- **The reader, the solo extras, the pressure dialog, the default view and the names that
  stay** are D11's settled details.
- **Callers outside `chat/`.** `elsewhereRefusal`, `elsewhereSessionAtom`, `ElsewhereBody` and
  the client-side refusal of `new/kickoff-start.ts` exist because the server ran one chat. D2
  keeps one session that is no room at a time, so L1 narrows them and removes none:
  `elsewhereSessionAtom` is the live session that is no room whose home is another screen; the
  starts of such a session (`start-chat.tsx`, `new/kickoff-start.ts`) keep the refusal; the
  four importers that attach (`findings-chat/discuss.ts`, `files/doc-heading-view.tsx`,
  `attachments/add-to-chat.tsx`, `concept/concept-route.tsx`) refuse only when their destination
  is a session that is no room, and on a feature screen attach into the open target's draft.
  `useNewChat` keeps `confirmEndFirst` and `endCurrentChat` where the panel is no feature room.
  `new/kickoff-route.test.tsx` and `new/kickoff-head-background.test.tsx` send the `snapshot`
  frame through the socket and move to `session_snapshot`.
- **Drafts, the Chat button's count and the open-items pill** are D11's settled details. The
  draft store lives in `room-drafts.ts`, replaces its in-memory map and gives each target its
  own attachments, so the one shared `pendingAttachmentsAtom` list no longer feeds a room post; `room-send.ts` `prepare` reads one target's draft.
- **Restore.** "What a turn changed" reads `shared` from the server and shows D9's line in
  place of the Restore button (`api/` schema, `review/`).
- **The lazy chunk.** `web/scripts/bundle-rules.json` forbids `room-composer`,
  `room-transcript`, `room-controls` and `room-content` in the `plan.html` entry: solo code
  reaches them through the lazy room chunk only.
- **People words beyond the brief's list** are absent for the `claude` audience: `Started by`
  and `Ended by` (`chat-list-row.tsx`, `room-head.tsx`), `replying to` and `Stopped by`
  (`room-transcript.tsx`), and `<name> asked`, `Allowed by <name>` and
  `Waiting for <name> to decide` (`room-permission.tsx`).

W1 (help, journeys, design record) also owns `scripts/plan-journeys.sh`,
`web/scripts/plan-journeys.mjs`, `web/scripts/chat-layout-kit.mjs` and
`web/scripts/chat-layout-test.mjs`, and reads `web/scripts/hosted/**` without editing it:

- The journey and its planner lifecycle are what "Testing in each mode" says: the shell starts
  the journey's own planner with the scripted responder, runs the driver's `before` phase,
  restarts the planner, and runs `after`. The journey's steps live in
  `web/scripts/plan-journeys-chat.mjs` and the driver registers them. The existing J4 pins the
  single chat in two places: it expects the page path in `attachments` where a room post
  carries it in `viewed`, and the kit's `chatEnded` reads a top-level `session` no frame has
  any more.
- `chat-layout-kit.mjs` and `plan-chat-screens.mjs` play a `session_snapshot` frame with a
  `session_id` in place of the `snapshot` frame; the solo list and new-chat screens play room
  list frames on a feature route.
- `ui/DESIGN.md` describes the room composer and guide as hosted-only in three places; W1
  rewrites those lines as well as adding the audience rule.

Named tests of this stage (vitest titles, in `web/src/plan/chat/`):

| Test title | Proves |
| --- | --- |
| `a read-only solo browser sees a pending prompt and no answer buttons` | the prompt renders for every browser; Allow and Deny follow `canAuthorAtom` |
| `the solo list counts other chats that need an answer` | two chats each hold one pending prompt: with either open the Chat button shows `2 decisions waiting` and its accessible name says so; after the open chat's prompt is answered both say one |
| `an attachment stays with the chat it was added in` | Attach is pressed in chat A and the document arrives after the reader opened chat B: a post in B carries no attachment; after a remount on the same storage, A's draft holds its text and the attachment |
| `a new solo chat shows its prompts while another chat works` | with another chat of the feature working, the new-chat view draws the pill; a press fills the new chat's draft and leaves the other chat's draft empty |
| `confirming a kickoff names its session` | the proposal's confirm sends `confirm_kickoff` with the kickoff session's id (in `web/src/plan/new/`) |
| `a file two chats changed at once offers no restore` | a changed file with `shared` shows D9's line and no Restore button; one without it shows the button (in `web/src/plan/`) |
| `a solo attach on a feature is not refused for a session elsewhere` | with a live session that is no room on another screen, attaching on a feature screen fills the open target's draft, and starting a session that is no room is refused |
| `a suggestion card shows in a solo room view` | `SuggestionCards` is drawn in the room views for the `claude` audience and not on a hosted planner |
| `the pressure dialog says it pauses the open chats` | the dialog's line for a feature with an open chat |
| `a solo screen shows its session before the list` | the `session` view wins over `list` and `new` while the screen has a session that is no room |

Risk walk:

- Reachability: the contracts mount `ChatPanel`, the real render root of the panel.
- Check-then-use and rule scope: a hosted rule applied to solo (the role as the write gate, the
  person as the reader, the hosted default view, the hosted words). Contracts
  `a-read-only-solo-browser-reads-chats`, `a-solo-holder-answers-a-prompt-in-a-chat`,
  `a-solo-feature-with-no-open-chat-shows-the-new-chat`, `the-solo-composer-addresses-claude`.
- Lifecycle: a chat that ends, a second chat. Contracts `an-ended-solo-chat-stays-readable`,
  `the-solo-panel-lists-chats-and-new-chat-ends-none`.
- External data: the server's frames. Contract `a-session-that-is-no-room-sends-by-id` builds its
  frame from the fixture the Rust tests share.
- Untrusted input, paths, process I/O, configuration: not touched.

### 3. server-cleanup

Exists because of Q1 and Q2: the single-chat frames can be removed only after the web stops
reading them, and it rewrites files both earlier stages wrote. Two `loom-software-engineer`
workers: the bridge, and the server with the wire, the fixtures and the web schema.

What each worker builds beyond the Decisions. The briefs repeat these; where a brief and this
plan differ, the plan is right.

- **W1 (bridge)** also deletes `Bridge::turn_running`, which reads the single chat and has no
  production caller after `solo-rooms`. It owns the bridge test directories
  (`loom/tests/plan_session_bridge_*/**`) and `loom/tests/planning_guidance_operator.rs`, whose
  `chat_snapshot(true)` reads move to `bridge.sessions()` and `chat_snapshot_of(id)`.
  `TurnSlots.cap` keeps its type, `Option<u32>`, and is always `Some`: a frozen `solo-rooms`
  contract and `live/disk/install.rs` read it. Only the `Option` around `RoomsMode` goes.
- **W2 (server and wire)** adds `turn_cap` to the literals in `chat/config.rs`,
  `collab/rooms/test_host.rs`, `concept/tests_rebuilds.rs` and
  `summaries/rebuilds/tests_bridge.rs` (W1 adds it to the bridge's own and to the ones under
  `loom/tests/`). Tests that call `enable_rooms(n)` after building a bridge
  (`collab/rooms/test_host.rs`, `collab/rooms/tests/isolation.rs`,
  `collab/rooms/tests/recovery_delivery.rs`, `chat/scope_contract_tests.rs`) set the cap through
  the config they build. `session-commands.json` is the slash command list and holds no `send`:
  only `chat-commands.json` gains a required `session`, on `send` and on `confirm_kickoff`. W2
  also owns
  `loom/tests/plan_chat_operator.rs` for any single-chat read `solo-rooms` left in it.
- **The frozen `solo-rooms` contracts stay green without an edit.** `a-send-names-its-session`
  builds its sessionless send as JSON and accepts a parse failure as the refusal, and
  `solo-reads-the-turn-cap` reads `TurnSlots.cap` as `Some(1)`.

Risk walk:

- Check-then-use and rule scope: a default mode left behind. Contract
  `the-bridge-runs-several-sessions-with-no-mode-call`.
- External data: the wire both sides parse. Contracts `a-send-without-a-session-does-not-parse`,
  `the-single-chat-frames-are-gone`.
- Lifecycle and concurrency: the turn gate is untouched in behaviour; the brief lists its
  invariants for the reviewers.
- The other areas: not touched.

### 4. Integration Verification

Rebuilds the web bundle, runs the full Rust and web suites, reviews the three stages, checks the
rewritten spec sections against the build, and runs the solo journey, the hosted journeys and
the browser layout check where the sandbox lets them run. A stage sandbox has no tmux socket,
so the journeys that need a session are recorded as refused by the sandbox. The run review
lists every operator step the solo journey did not pass (PENDING, FAIL or refused) as still to
be confirmed by a person; when the journey printed PASS it lists none.

Two rules keep the bundle gates honest. The committed `web/dist` must match the final sources:
after the first build, every later change to a file under `web/` that is no test is followed by
`cd web && bun run build` and `cargo build --manifest-path loom/Cargo.toml` (the binary embeds
`web/dist`, and `loom/tests/web_bundle_fresh.rs` compares the bundle's `.source-hash` stamp with
the sources). And the bundle comparison leaves that stamp out, since only `bun run build`
writes it.

### 5. Knowledge Distillation

Rewrites the planner knowledge to the one-mode truth and records the mistakes and decisions of
the run.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: "web"
      command: "test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile --ignore-scripts --backend=copyfile --config=/dev/null"
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read: ["~/.ssh/**", "~/.aws/**", "~/.config/gcloud/**", "~/.gnupg/**"]
    network:
      allowed_domains: ["crates.io", "index.crates.io", "static.crates.io", "registry.npmjs.org"]
      allow_local_binding: true
      allow_unix_sockets: []
  stages:
    - id: solo-rooms
      name: "Rooms on a solo planner"
      summary: "A solo planner's server runs a feature's chats as stored rooms, several at once, each with its own Claude session; the holder writes in every chat and other browsers read. The product spec is rewritten to match. The web panel follows in the next stage."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["claude"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: []
      description: |
        Make the room path the one path for a feature's chats on a solo planner, per Decisions D1 to D14 of the plan (doc/plans/IN_PROGRESS-PLAN-solo-multi-chat.md once loom run has started, doc/plans/PLAN-solo-multi-chat.md before). doc/plans/briefs/solo-multi-chat/solo-rooms/common.md holds the pinned interfaces and the rules every worker keeps; every worker reads it first.
        Use parallel subagents and skills to maximize performance.
        WHERE A BRIEF AND THE PLAN DIFFER, THE PLAN IS RIGHT: the plan's Decisions and its "Stage solo-rooms" section (what each worker builds, the named tests) bind every worker; tell each worker so in its prompt, and paste the worker's bullet list and its rows of the named-tests table from that section into the prompt.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml. No file under web/ changes in this stage. Between this stage's merge and web-panel's, the solo chat panel of the built app shows no chat (the server stops sending the frames the old panel reads); nothing is released in between.
        SIZE: this stage cannot be split. The acting-person seam runs through every room command and the chat wiring, so a half-converted tree fails solo's chat tests. L1 is expected to run past 30 minutes; S1, W1 and W2 run beside it on the interfaces common.md pins. Estimate 90 minutes with one review round.
        Territories below are DISJOINT. Workers NEVER spawn subagents, except L1, a loom-lead-engineer that designs its sub-system and builds it with a team of at most 3 subagents; its team gets no rows here. Spawn every row BY AGENT TYPE, ALL in ONE message, each with the fixed prompt plus "Your brief: <path>. Read it in full before anything else."

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | L1 | rooms and chat wiring on solo, solo store, wire fields | lead (opus) | loom/src/plan_server/collab/rooms/**; loom/src/plan_server/chat/**; loom/src/plan_server/records/**; loom/src/plan_server/mod.rs; loom/src/plan_server/context.rs; loom/src/plan_server/context_hosted.rs; loom/src/plan_server/context_solo.rs (new); loom/src/plan_server/launch.rs; loom/src/plan_server/launch/** (new); loom/src/plan_server/hosted/access/**; loom/src/plan_server/wire/**; loom/src/plan_server/ws/hub.rs; loom/src/plan_server/authoring.rs; loom/src/user_config/keys_hosted.rs; loom/tests/plan_chat_operator.rs; loom/tests/plan_chat_operator/** | common.md | doc/plans/briefs/solo-multi-chat/solo-rooms/l1-rooms-in-solo.md |
        | S1 | bridge options for solo in rooms mode, the authoring pause | opus | loom/src/plan_session/bridge/**; loom/tests/plan_session_bridge_core_contracts.rs; loom/tests/plan_session_bridge_core_contracts/**; loom/tests/plan_session_bridge_runtime_contracts.rs; loom/tests/plan_session_bridge_runtime_contracts/**; loom/tests/plan_session_bridge_e2e.rs; loom/tests/plan_session_bridge_e2e/**; loom/src/plan_server/concept/tests_rebuilds.rs | common.md | doc/plans/briefs/solo-multi-chat/solo-rooms/s1-bridge-options.md |
        | W1 | stream consumers, the pressure run, the shared mark of Restore, the rebuild suspension | sonnet | loom/src/plan_server/pressure/**; loom/src/plan_server/review/**; loom/src/plan_server/commands/**; loom/src/plan_server/live/**; loom/src/plan_server/files/texts.rs; loom/src/plan_server/files/texts/** (new); loom/src/plan_server/summaries/rebuilds.rs; loom/src/plan_server/summaries/rebuilds/** | common.md | doc/plans/briefs/solo-multi-chat/solo-rooms/w1-consumers-and-pressure.md |
        | W2 | product spec and the session brief sentence | sonnet | doc/product/feat-planner/index.md; doc/product/feat-planner/section_01.md; doc/product/feat-planner/section_02.md; doc/product/feat-planner/section_07.md; doc/product/feat-planner/section_08.md; doc/product/feat-planner/section_09.md; doc/product/feat-planner/section_10.md; doc/product/feat-planner/section_11.md; doc/product/feat-planner/section_12.md; doc/product/planner-collaboration/section_05.md; loom/src/planning/guidance/text/common_brief.md | common.md | doc/plans/briefs/solo-multi-chat/solo-rooms/w2-spec.md |

        FIRST EDITS (so the four territories compile together): S1 adds the two BridgeConfig fields, EndCause::Paused, Bridge::skip_closing_write, Bridge::pause_authoring and Bridge::resume_authoring before anything else and sets the fields in every literal it owns; L1 sets them in chat/config.rs and collab/rooms/test_host.rs, and W1 in summaries/rebuilds/tests_bridge.rs, each in its first edit. A struct literal has no default, so a worker's own cargo check fails until both have done this; that is expected during the wave and is no reason for a worker to edit another territory.
        AFTER THE WAVE (main agent, in order): apply any cross-territory edit a worker reported, through ONE loom-software-engineer fix worker when it is more than a small change; cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings (it compiles the test targets under loom/tests/, which cargo build does not); run the test commands of this stage's acceptance. Send every failure, with its output, to ONE fix worker of the tier that wrote the code (a second failure of the same test goes one tier up, briefed with both attempts). Then cargo fmt --manifest-path loom/Cargo.toml --all; cargo test --manifest-path loom/Cargo.toml --test maintainability; one loom check beside the final review round (loom-code-reviewer). Nobody edits loom/maintainability-baseline.txt by hand: the commit hook tightens its rows and stages it, and a file that grew past a limit is split.
        INVARIANTS: (1) hosted behaviour is unchanged except that a hosted session that is no room takes a Send naming it, that the fetch and kickoff-confirm commands name their chat or session, that a file two overlapping turns changed is marked shared and refuses Restore, and that summary rebuilds wait for every open authoring turn; hosted tests keep every assertion, apart from the test of hosted/access/commands_tests.rs that pins the refusal of a hosted Send, a test that pins a rebuild resuming under an open turn, and literals that gain a field. (2) Records::of(ctx) is None on a solo planner; no hosted-only feature runs there. (3) A solo connection's person stays None. (4) Only the holder's browser writes into a solo chat or controls its session; a returned text and the queue text of a session that is no room reach the holder's connections only. (5) The solo store never opens or changes the runtime directory's records.sqlite. (6) Nothing on a solo planner writes to the hosted operations log. (7) The turn gate admits a delivery only while fewer turns than the cap run (a turn Claude starts itself or a delivery confirmed late is counted even at the cap, as today); a pressure session and a closing write take no slot. (8) No bridge listener runs under the bridge lock and no listener runs SQL. (9) A pressure run starts only after every open authoring session has ended, and no Authoring session starts between the run's pause_authoring and its resume_authoring: the pause and the list of live sessions are taken in one hold of the bridge lock, the lock reserve inserts a session under. (10) Authoring is free whenever no session that is not a background session is live and no lease is held. (11) A room's undelivered message is in exactly one place after a restart: the room's queue. (12) A stop commits every room's closing turn before the process exits, in both modes. (13) Restore never writes a file that changed while two turns overlapped. (14) A solo planner runs at most one live Authoring session that is no room; a feature's chats are not counted. (15) Summary rebuilds stay suspended while any Authoring turn is open. (16) A post that took authoring and stored no running chat leaves authoring free.
        REVIEW FOCUS (paste into the reviewer prompt, with the INVARIANTS and INTEGRITY lines): each consumer selects sessions by the kinds of the plan's D8 table; every path that sets the pressure claim pauses the bridge and every path that releases it resumes; the InputReturned handler reports a room session's texts as saved and returns none of them; the acting-person seam is one function and no call site checks the mode itself; every room command is covered by it; no Records::of remains in collab/rooms outside tests or in chat/scope.rs; no ctx.is_hosted() test remains in chat/dispatch.rs for room commands, Send or Start; the solo store path and symlink refusal; each bridge option has a test at both values and S1's branch table is complete; every named test of the plan's "Stage solo-rooms" table exists and asserts what its row says; every consumer of the per-session stream has a solo test; ctx.refuse_claude() is on every path that starts or feeds a Claude session; the spec states current truth with no history words; judge each frozen contract against its rejects text.
        INTEGRITY: edits to existing tests are expected in loom/src/plan_server/chat/ (tests.rs, tests_returned.rs, tests_drafts.rs, kickoff_tests.rs, tests_dispatch/**, kickoff_fix_contracts.rs, returned_contract_tests.rs, start_contract_tests.rs, scope_contract_tests.rs, background/tests.rs), loom/src/plan_server/hosted/access/commands_tests.rs (the hosted Send refusal), loom/src/plan_server/wire/tests_chat.rs, loom/tests/plan_chat_operator.rs and the pressure, review, commands, live, files, summaries/rebuilds and bridge tests that pin one solo chat, a rebuild resuming under an open turn, the single-chat frames on a solo planner or EndCause::Holder at a run's start. Reason: Decisions D1, D7, D12 and D13 retire the single chat, the chat-ending pressure start and the sessionless send. Each changed assertion must still assert the session-level fact (a session started, a message delivered, a queue returned) against the per-session API. Any other lost assertion is a defect. The test-integrity events these edits raise are filed together in ONE loom stage dispute-integrity solo-rooms after the final review (copy the ids from loom stage review integrity solo-rooms), with this paragraph as the reason.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER auto-memory. A knowledge file the tree contradicts is recorded as loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>".

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests and their private helpers; each test fn at most 50 lines, each file at most 400 lines and rustfmt-clean):
        - loom/src/plan_server/collab/rooms/tests/solo_contracts.rs is a child module of the existing rooms test module (loom/src/plan_server/collab/rooms/tests/mod.rs), so it can call super::harness::{context, project_with_alpha} and super::super::test_host::{until, Host}. Build the solo planner with every step harness.rs Fixture::install_config takes for the hosted one (the redirected user config file, ctx.services().set_text_store(Default::default()), chat::install_with with the same closure, the wait on bridge.on_recovered), with these differences: context(root, false); ctx.open_solo_records() (new: PlanContext method taking &self, anyhow::Result<()>) before the install; no FrameFilter and no role grants; the store is ctx.chat_records().unwrap() (new: PlanContext method, Option<Arc<Records>>). context(root, false) keeps its runtime directory under root, so a second planner built on the same root after the first is dropped reads the same solo store. A solo connection is ctx.conn_ctx(BrowserId::mint().unwrap()) with person left None, registered with ctx.hub().register(&conn), which returns the receiver of its frames; commands go through crate::plan_server::ws::dispatch::dispatch(&ctx, &conn, ClientMessage::Chat(cmd)) and frames are read as harness.rs Tab::frame reads them. A post that succeeds is answered by a frame with room == "accepted" and the post's client_id and by no result frame; a refusal, and every other command, is answered by a frame with frame == "result" whose ok is false and whose error holds the text. Take the JSON shape of post, open and end from the post helper in tests/mod.rs and from tests/round_trip.rs, and of start and send from loom/src/plan_server/chat/tests_dispatch/, never from memory; post, start and send each carry "attachments": []; a new chat is a post with a feature, a client_id and chat null. Stored rows are read with the helpers of collab/rooms/records.rs (chat, turns) or plain SQL on chats and chat_messages (columns feature, started_by, state, session, end_cause; author, to_claude, mentions_json). A chat's session column is set after the post is accepted: wait for it with until. Helpers private to another test file (seed_running_chat, new_chat and fresh_records of collab/rooms/contract_tests.rs) are copied into the contract file, never imported. A hook event reaches a session as harness.rs Fixture::event sends one, and the text the fake host delivered to Claude is read from Host.0, as tests/recovery_delivery.rs resume_with does both.
        - New names the contracts use: crate::plan_server::collab::rooms::local::LOCAL_AUTHOR (&str, "local", in the new file collab/rooms/local.rs; the solo store's module is the file records/solo.rs); crate::plan_session::bridge::EndCause::Paused; ChatCommand::Send with an optional session field ("session" in JSON) whose absence is refused with the message "This message names no session."; restart::on_session_end(tx, chat, cause, stopping, now) keeps its signature; Bridge::sessions() and Bridge::chat_snapshot_of(id) exist today.
        - loom/src/plan_server/records/solo_contract_tests.rs tests crate::plan_server::records::solo::open(runtime_dir: &Path) -> anyhow::Result<Records> (new module), beside Records::open(dir, &schema::all_parts()) and collab::rooms::records::insert_chat with a NewChat built as collab/rooms/contract_tests.rs new_chat builds one.
        - loom/src/plan_server/launch/solo_contract_tests.rs is a child module of loom/src/plan_server/launch.rs (declared there as #[cfg(test)] mod solo_contract_tests;), so it calls super::prepare_context and super::Mode. Build the arguments as the test module of launch.rs builds them for test_hosted_authoring_when_claude_is_unavailable_and_stopping: its project(), a TempDir home, runtime_paths_under(home.path(), &root), create_runtime_dir(&runtime), and for the hosted call HostedConfig::for_tests(root) with its listen address; the solo call passes "127.0.0.1:0" parsed as a SocketAddr.
        - loom/src/plan_server/collab/rooms/tests/session_send_contracts.rs is a second child module of the rooms test module and uses the hosted harness unchanged: Fixture::new(), Tab::new(&f.ctx, name), f.bridge. It starts a hosted session that is no room as tests/isolation.rs test_interleaved_kickoff_deltas_only_reach_starter does (a start with offer "kickoff-small", answered by a result frame that carries the start's client_id).
        The contracts are red at freeze: open_solo_records, chat_records, records::solo, EndCause::Paused and the session field do not exist (a build failure counts as red).
      files:
        - "loom/src/plan_server/collab/rooms/**"
        - "loom/src/plan_server/chat/**"
        - "loom/src/plan_server/records/**"
        - "loom/src/plan_server/mod.rs"
        - "loom/src/plan_server/context.rs"
        - "loom/src/plan_server/context_hosted.rs"
        - "loom/src/plan_server/context_solo.rs"
        - "loom/src/plan_server/launch.rs"
        - "loom/src/plan_server/launch/**"
        - "loom/src/plan_server/hosted/access/**"
        - "loom/src/plan_server/wire/**"
        - "loom/src/plan_server/ws/hub.rs"
        - "loom/src/plan_server/authoring.rs"
        - "loom/src/user_config/keys_hosted.rs"
        - "loom/tests/plan_chat_operator.rs"
        - "loom/tests/plan_chat_operator/**"
        - "loom/src/plan_session/bridge/**"
        - "loom/tests/plan_session_bridge_core_contracts.rs"
        - "loom/tests/plan_session_bridge_core_contracts/**"
        - "loom/tests/plan_session_bridge_runtime_contracts.rs"
        - "loom/tests/plan_session_bridge_runtime_contracts/**"
        - "loom/tests/plan_session_bridge_e2e.rs"
        - "loom/tests/plan_session_bridge_e2e/**"
        - "loom/src/plan_server/concept/tests_rebuilds.rs"
        - "loom/src/plan_server/summaries/rebuilds.rs"
        - "loom/src/plan_server/summaries/rebuilds/**"
        - "loom/src/plan_server/files/texts.rs"
        - "loom/src/plan_server/files/texts/**"
        - "loom/src/plan_server/pressure/**"
        - "loom/src/plan_server/review/**"
        - "loom/src/plan_server/commands/**"
        - "loom/src/plan_server/live/**"
        - "doc/product/feat-planner/index.md"
        - "doc/product/feat-planner/section_01.md"
        - "doc/product/feat-planner/section_02.md"
        - "doc/product/feat-planner/section_07.md"
        - "doc/product/feat-planner/section_08.md"
        - "doc/product/feat-planner/section_09.md"
        - "doc/product/feat-planner/section_10.md"
        - "doc/product/feat-planner/section_11.md"
        - "doc/product/feat-planner/section_12.md"
        - "doc/product/planner-collaboration/section_05.md"
        - "loom/src/planning/guidance/text/common_brief.md"
        - "loom/maintainability-baseline.txt"
      before_stage:
        - command: "rg -q 'fn implicit_id' loom/src/plan_server/chat/controls.rs"
          description: "the implicit session pick this stage removes is still there"
        - command: "rg -q 'open_turn' loom/src/plan_server/summaries/rebuilds/session.rs"
          description: "the rebuild controller still tracks one open turn"
        - command: "rg -q 'fn check_capacity' loom/src/plan_session/bridge/gate.rs"
          description: "the capacity check the authoring pause extends is where the plan read it"
      after_stage:
        - command: "rg -q 'fn pause_authoring' loom/src/plan_session/bridge && rg -q 'fn resume_authoring' loom/src/plan_session/bridge"
          description: "the bridge orders a pressure run against an authoring start"
        - command: "rg -q 'fn implicit_id' loom/src/plan_server/chat; test $? -eq 1"
          description: "no command reaches a session by the implicit pick"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::"
          timeout_secs: 3600
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib user_config::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test planning_guidance_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_session_bridge_core_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_session_bridge_runtime_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_session_bridge_e2e"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_server_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - "for t in close_chat_pauses_every_open_session a_pressure_run_refuses_every_message_for_claude paused_denies_open_prompts recovery_tears_down_a_skipped_session recovered_room_input_is_not_returned_twice a_solo_stop_commits_the_closing_turn a_solo_tab_stays_in_its_room_past_the_leave_window a_solo_list_reaches_every_tab a_read_only_browser_gets_no_queue_text a_fetch_grant_names_its_session a_solo_post_to_an_unknown_feature_is_refused a_solo_start_naming_a_feature_is_refused grace_expiry_ends_only_authoring_sessions a_paused_bridge_refuses_an_authoring_start a_post_accepted_as_a_run_starts_launches_no_session restore_is_refused_for_a_file_two_turns_overlapped rebuilds_wait_for_every_open_authoring_turn a_cap_of_one_runs_two_chats_in_turn ending_one_of_two_chats_keeps_authoring a_refused_first_post_gives_authoring_back a_failed_room_launch_gives_authoring_back a_solo_reader_hears_the_holder_without_reopening returned_input_reaches_the_holder_only a_kickoff_confirm_names_its_session a_send_to_a_rooms_session_is_refused a_second_solo_session_outside_a_feature_is_refused a_chat_left_by_an_away_holder_continues_with_its_history; do rg -q \"fn $t\\(\" loom/src || { echo \"missing test: $t\"; exit 1; }; done"
        - "rg -n 'Records::of' loom/src/plan_server/collab/rooms loom/src/plan_server/chat/scope.rs -g '!*test*' -g '!tests/**'; test $? -eq 1"
        - "rg -n 'EndCause::Holder' loom/src/plan_server/pressure/driver/chat.rs; test $? -eq 1"
        - "rg -n 'implicit_id' loom/src/plan_server/chat -g '*.rs'; test $? -eq 1"
        - "rg -n '\\.chat_session_id\\(|\\.chat_snapshot\\(|Bridge::chat_snapshot\\(|\\.last_chat_owner\\(|\\.subscribe_chat\\(|\\.turn_running\\(' loom/src/plan_server -g '*.rs' -g '!*test*' -g '!tests/**' -g '!*contract*'; test $? -eq 1"
        - "rg -n -i 'one authoring session (per project|at a time)' doc/product/feat-planner; test $? -eq 1"
        - "rg -n 'open_turn\\b' loom/src/plan_server/summaries -g '*.rs'; test $? -eq 1"
        - "rg -qF 'Restore is not available for it.' loom/src/plan_server/review && rg -qF 'A chat outside a feature is already open. End it first.' loom/src/plan_server/chat"
        - "rg -n 'says nothing to Claude' doc/product/planner-collaboration/section_05.md; test $? -eq 1"
        - "web/node_modules/.bin/markdownlint-cli2 doc/product/feat-planner/index.md doc/product/feat-planner/section_01.md doc/product/feat-planner/section_02.md doc/product/feat-planner/section_07.md doc/product/feat-planner/section_08.md doc/product/feat-planner/section_09.md doc/product/feat-planner/section_10.md doc/product/feat-planner/section_11.md doc/product/feat-planner/section_12.md doc/product/planner-collaboration/section_05.md loom/src/planning/guidance/text/common_brief.md"
        - "rg -qF 'solo/records.sqlite' doc/product/feat-planner/section_02.md"
        - "rg -qF 'plan.claude_turns' doc/product/feat-planner/section_07.md"
        - "rg -qF 'On a hosted feature' doc/product/feat-planner/section_08.md; test $? -eq 1"
      artifacts:
        - "loom/src/plan_server/records/solo.rs"
        - "loom/src/plan_server/collab/rooms/local.rs"
        - "loom/src/plan_server/context_solo.rs"
        - "loom/src/plan_server/files/texts/*.rs"
      wiring:
        - source: "loom/src/plan_server/pressure/driver.rs"
          pattern: ".pause_authoring("
          literal: true
          description: "a pressure run pauses authoring starts in the bridge right after its claim (the named test a_post_accepted_as_a_run_starts_launches_no_session proves the refusal)"
        - source: "loom/src/plan_server/pressure/**/*.rs"
          pattern: ".resume_authoring("
          literal: true
          description: "the run resumes authoring starts where it releases its claim"
        - source: "loom/src/plan_server/review/restore.rs"
          pattern: "shared"
          literal: true
          description: "Restore reads the shared mark of the text store before it writes"
        - source: "loom/src/plan_server/launch.rs"
          pattern: ".open_solo_records()"
          literal: true
          description: "a solo launch opens the solo chat store (the contract a-solo-launch-opens-the-solo-store proves the call runs)"
        - source: "loom/src/plan_server/collab/rooms/*.rs"
          pattern: ".chat_records()"
          literal: true
          description: "rooms read their store through the accessor that serves both modes"
        - source: "loom/src/plan_server/pressure/driver/chat.rs"
          pattern: "EndCause::Paused"
          literal: true
          description: "a pressure run pauses the open chats instead of ending them"
        - source: "loom/src/plan_server/context_hosted.rs"
          pattern: "run_active("
          literal: true
          description: "refuse_claude answers for a pressure run on a solo planner"
        - source: "loom/src/plan_server/chat/*.rs"
          pattern: ".skip_closing_write("
          literal: true
          description: "install hands the bridge the recovered room sessions it tears down"
      contracts:
        - id: a-plain-solo-message-starts-claude
          file: loom/src/plan_server/collab/rooms/tests/solo_contracts.rs
          test: plan_server::collab::rooms::tests::solo_contracts::a_plain_solo_message_starts_claude
          scenario: "the solo planner of the contract surface on project_with_alpha(); one solo connection dispatches a post for feature alpha with chat null, a client_id and the text 'ask @dana about section 3' (it names a person and says no @claude): the connection receives a frame with room 'accepted' and that client_id, the store holds one chat of feature alpha with started_by 'local' and (waited for with until) a non-null session, and its one message has author 'local', to_claude true and mentions_json '[]'"
          rejects: "a solo post path that still reads the address from the words (the hosted rule sends a message that names a person to people, so on a solo planner it would be stored for people who do not exist and never reach Claude), or one that still answers 'Chat rooms require a hosted planner.'"
        - id: a-second-chat-leaves-the-first-running
          file: loom/src/plan_server/collab/rooms/tests/solo_contracts.rs
          test: plan_server::collab::rooms::tests::solo_contracts::a_second_chat_leaves_the_first_running
          scenario: "same solo planner; the connection posts 'first' as a new chat, then posts 'second' as another new chat with a different client_id: each post is answered by an accepted frame with its client_id, the store holds two chats of feature alpha with (waited for with until) two different non-null sessions, neither chat's state is ended, and bridge.sessions() lists both session ids"
          rejects: "a solo planner that keeps the one-chat capacity check (the second start fails with 'a chat is running') or that ends the running chat when another one starts"
        - id: a-read-only-browser-reads-and-cannot-write
          file: loom/src/plan_server/collab/rooms/tests/solo_contracts.rs
          test: plan_server::collab::rooms::tests::solo_contracts::a_read_only_browser_reads_and_cannot_write
          scenario: "same solo planner; connection A posts 'first' as a new chat (accepted) and so holds authoring; connection B, minted with another BrowserId, sends open for that chat and receives a room snapshot frame for it that holds the text 'first'; B then posts 'me too' to that chat: B receives a result frame that is not ok whose error contains 'Another browser holds authoring', and the store still holds exactly one message; B sends end for the chat: the result is not ok with an error that contains the same text, and the chat's state is not ended; A then posts 'again' to the chat: it is accepted and the store holds two messages"
          rejects: "a solo room path that authorises through feature roles alone (every solo browser reads as owner there), so a browser that does not hold authoring writes into and ends the holder's chats; and a path that refuses every solo post for a reason other than authoring, which a bare 'not ok' could not tell apart"
        - id: an-away-holder-or-a-pressure-run-leaves-chats-open
          file: loom/src/plan_server/collab/rooms/tests/solo_contracts.rs
          test: plan_server::collab::rooms::tests::solo_contracts::an_away_holder_or_a_pressure_run_leaves_chats_open
          scenario: "a Records opened in a TempDir with schema::all_parts() holding one chat with a session and a running turn, seeded as collab/rooms/contract_tests.rs seed_running_chat seeds one; restart::on_session_end(tx, chat, Some(EndCause::GraceExpired), false, now) leaves the chat with state idle, session NULL and end_cause 'holder_away'; on a fresh store Some(EndCause::Paused) gives end_cause 'paused' and state idle; on a fresh store Some(EndCause::Holder) gives state ended"
          rejects: "a mapping that ends every open chat for good when the holder is away past the grace period or a pressure run starts, which is what GraceExpired does before this stage"
        - id: a-send-names-its-session
          file: loom/src/plan_server/collab/rooms/tests/solo_contracts.rs
          test: plan_server::collab::rooms::tests::solo_contracts::a_send_names_its_session
          scenario: "same solo planner; the connection dispatches a start with a client_id, the text 'plan a login page' and no feature, plan or offer: bridge.sessions() lists one session S (wait for it with until) and the store holds no chat; the connection then posts 'in a room' as a new chat of feature alpha, so a second session R runs (wait until bridge.sessions() lists two); a send with session S and the text 'more' gets an ok result, and bridge.chat_snapshot_of(S), serialised with serde_json, holds the text 'more' while chat_snapshot_of(R) does not; a send built as JSON with the text 'again' and no session field either does not parse as a ChatCommand or gets a result that is not ok with the error 'This message names no session.', and afterwards neither snapshot holds 'again'"
          rejects: "a send that picks its session implicitly (bridge.chat_session_id(), which is empty once several sessions may run, or the single running session), so with two sessions running the message reaches no session or the wrong one"
        - id: solo-reads-the-turn-cap
          file: loom/src/plan_server/collab/rooms/tests/solo_contracts.rs
          test: plan_server::collab::rooms::tests::solo_contracts::solo_reads_the_turn_cap
          scenario: "the user config is redirected with crate::user_config::redirect_user_config (the redirect holds for the calling thread, so the planner is built on the test's own thread while the guard lives) to a file whose text is '[plan]' and, on the next line, 'claude_turns = 1'; the solo planner is then built: the TurnSlots that bridge.turn_slots() returns (loom/src/plan_session/bridge/gate.rs) has cap == Some(1)"
          rejects: "a solo install that enables rooms with a fixed cap or the default and never reads plan.claude_turns, which a test at the default value cannot tell apart"
        - id: ending-the-last-chat-frees-authoring
          file: loom/src/plan_server/collab/rooms/tests/solo_contracts.rs
          test: plan_server::collab::rooms::tests::solo_contracts::ending_the_last_chat_frees_authoring
          scenario: "same solo planner; connection A posts 'first' as a new chat (accepted) and its chat has a session S (until); ctx.authoring().is_holder(&A.browser) is true; the test ends the session with bridge.end(&S, EndMode::Teardown, EndCause::Caller) and waits with until for bridge.sessions() to list no session that is neither Ended nor Failed; then, waited for with until, ctx.authoring().is_holder(&A.browser) is false, and connection B (another BrowserId) posts 'mine now' as a new chat and receives an accepted frame"
          rejects: "a solo planner that frees authoring only for a session the solo Start path recorded a starter for: a room's session records none, so the browser that wrote the first message would hold authoring for the rest of the process and every other browser would stay read-only"
        - id: a-paused-chat-continues-with-its-history
          file: loom/src/plan_server/collab/rooms/tests/solo_contracts.rs
          test: plan_server::collab::rooms::tests::solo_contracts::a_paused_chat_continues_with_its_history
          scenario: "on project_with_alpha(), before any planner is installed: context(root, false), ctx.open_solo_records(), and into ctx.chat_records() the rows tests/sessions.rs interrupted_session writes into the hosted store (chat 'room' of feature alpha with a session, the delivered message 'pending' with its turn, the queued message 'keep me'), written here with the local author in place of both people; the chat is then made dormant by restart::on_session_end(tx, \"room\", Some(EndCause::Paused), false, now); that context is dropped and the solo planner is built on the same root; a solo connection posts 'new request' to the chat (accepted), the chat gets a session (until), the test sends that session a SessionStart event and waits until the fake host holds a delivered text: the first delivered text contains 'continues after a pause' and 'pending', and does not contain 'continues after a planner restart'"
          rejects: "an opening that replays the earlier messages only for the end cause planner_restart, so a chat paused by a pressure run or by the holder's absence resumes with a Claude that has seen none of it, while the stored transcript still shows everything to the reader"
        - id: a-restarted-solo-planner-keeps-its-chats
          file: loom/src/plan_server/collab/rooms/tests/solo_contracts.rs
          test: plan_server::collab::rooms::tests::solo_contracts::a_restarted_solo_planner_keeps_its_chats
          scenario: "on project_with_alpha(), before any planner is installed: context(root, false), ctx.open_solo_records(), and into ctx.chat_records() one chat of feature alpha with started_by 'local', the session id 'lost' and one queued message 'pending' (as test_host.rs seed writes them, with the local author); that context is dropped and the solo planner is built on the same root: after its recovery the chat's state is not ended, its session is NULL and its end_cause is 'planner_restart'; a solo connection sends list for feature alpha and receives a frame with room 'list' that holds the chat; it sends open and receives a snapshot that holds the message 'pending'; it posts 'after restart' to the chat and receives an accepted frame, and the chat gets a non-null session again (until)"
          rejects: "a solo install that never runs the rooms' restart recovery or never lists stored chats (the chat keeps the dead planner's session id and every post to it fails), or a solo store that is created fresh at each start"
        - id: a-solo-launch-opens-the-solo-store
          file: loom/src/plan_server/launch/solo_contract_tests.rs
          test: plan_server::launch::solo_contract_tests::a_solo_launch_opens_the_solo_store
          scenario: "prepare_context(Mode::Solo, root, runtime, local) with the arguments of the contract surface returns a context whose chat_records() is Some, for which Records::of(&ctx) is None, and the file runtime.dir/solo/records.sqlite exists; prepare_context(Mode::Hosted(config), ..) on a second project and runtime returns a context whose chat_records() is Some and creates no 'solo' entry in its runtime.dir"
          rejects: "a launch that never opens the solo store (every test harness opens it by hand, so every other contract passes while loom plan itself starts with no store and no chat can be stored), and a hosted launch that creates the solo store too"
        - id: a-hosted-session-takes-a-send-that-names-it
          file: loom/src/plan_server/collab/rooms/tests/session_send_contracts.rs
          test: plan_server::collab::rooms::tests::session_send_contracts::a_hosted_session_takes_a_send_that_names_it
          scenario: "the hosted harness (Fixture::new()); tab ada starts a session that is no room as the contract surface says and S is the one session bridge.sessions() lists; ada dispatches a send with session S, client_id 'm1' and the text 'more': the result frame for 'm1' is ok and f.bridge.chat_snapshot_of(&S), serialised with serde_json, holds 'more'; tab bo, who has no role, dispatches a send with session S, client_id 'm2' and the text 'intruder': the result is not ok and the snapshot does not hold 'intruder'"
          rejects: "a hosted command check that still refuses every Send with \"Use the room's composer.\", which leaves a hosted session that is no room with no way to take a second message once the implicit pick is gone; and a check that lets any signed-in person write into another person's session"
        - id: the-solo-store-is-its-own-file
          file: loom/src/plan_server/records/solo_contract_tests.rs
          test: plan_server::records::solo_contract_tests::the_solo_store_is_its_own_file
          scenario: "a TempDir runtime directory in which Records::open(dir, &schema::all_parts()) wrote one chats row and was dropped; records::solo::open(dir) succeeds, the file dir/solo/records.sqlite exists and the solo store's chats table is empty; a chat written through the solo store is absent from a reopened Records::open(dir, &schema::all_parts()), which still holds its own row"
          rejects: "a solo store that opens the hosted planner's records.sqlite, so solo chats appear to hosted people, or opens it with fewer parts, which Changes::read answers by dropping the tables of the missing parts"
        - id: the-solo-store-refuses-a-symlinked-directory
          file: loom/src/plan_server/records/solo_contract_tests.rs
          test: plan_server::records::solo_contract_tests::the_solo_store_refuses_a_symlinked_directory
          scenario: "a TempDir runtime directory whose 'solo' entry is a symlink (std::os::unix::fs::symlink) to a second TempDir; records::solo::open(dir) returns an error and the second TempDir stays empty"
          rejects: "an open that canonicalises the path and follows the link, creating the chat store outside the runtime directory"
        - id: a-solo-chat-survives-a-reopen
          file: loom/src/plan_server/records/solo_contract_tests.rs
          test: plan_server::records::solo_contract_tests::a_solo_chat_survives_a_reopen
          scenario: "records::solo::open(dir) on a TempDir, one chat inserted with insert_chat, the store dropped, records::solo::open(dir) again: the chat is read back with its id, feature and started_by"
          rejects: "a solo store created fresh on every start (a temporary directory, an in-memory database or a reset on open), so loom plan forgets every chat when it restarts"

    - id: web-panel
      name: "The solo chat panel"
      summary: "The solo chat panel becomes the four-view panel hosted has: a feature's chat list, a chat, a new chat and the session view, with no people surfaces and words for one author. New chat no longer ends the running chat. Help text and a solo journey cover the new flow."
      stage_type: standard
      skills: ["loom-typescript", "loom-react", "loom-frontend-design"]
      implementers: ["claude"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: ["solo-rooms"]
      description: |
        Move the solo chat panel onto the room model, per Decisions D1 to D5, D9, D11, D12 and D14 of the plan (doc/plans/IN_PROGRESS-PLAN-solo-multi-chat.md). doc/plans/briefs/solo-multi-chat/web-panel/common.md holds what the server does in solo now, the design brief and the rules every worker keeps; every worker reads it first.
        Use parallel subagents and skills to maximize performance.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the section "Design brief" of common.md; it keeps the design language of web/src/plan/ui/DESIGN.md and web/src/plan/ui/design.css and sets no new direction. Verify rendered output at the skill's viewport widths, docked panel and sheet, both themes, with scripts/plan-screens.sh where the session can run it.
        WHERE A BRIEF AND THE PLAN DIFFER, THE PLAN IS RIGHT: the plan's Decisions (D11's settled details above all) and its "Stage web-panel" section (what each worker builds, the named tests) bind every worker; tell each worker so in its prompt, and paste the worker's bullet list and the named-tests table from that section into the prompt.
        PATHS: working_dir is the repository root; web commands run through cd web. No file under loom/ changes in this stage; a server gap a worker finds is reported, fixed by ONE loom-software-engineer fix worker in the server file, and recorded with loom memory.
        Territories below are DISJOINT. Workers NEVER spawn subagents, except L1, a loom-lead-engineer that designs its sub-system and builds it with a team of at most 3 subagents; its team gets no rows here. Spawn every row BY AGENT TYPE, ALL in ONE message, each with the fixed prompt plus "Your brief: <path>. Read it in full before anything else." L1 is expected to run past 30 minutes; W1 runs beside it on the labels common.md pins.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | L1 | solo panel on the room model, session ids on commands, every caller of the single chat | lead (opus) | web/src/plan/** | common.md | doc/plans/briefs/solo-multi-chat/web-panel/l1-solo-panel.md |
        | W1 | help text, the solo journey and its planner lifecycle, the browser kits, the design record | sonnet | web/src/plan/help/**; web/src/plan/ui/DESIGN.md; scripts/plan-journeys.sh; web/scripts/plan-journeys.mjs; web/scripts/plan-journeys-chat.mjs; web/scripts/plan-journeys-kit.mjs; web/scripts/plan-chat-screens.mjs; web/scripts/chat-layout-kit.mjs; web/scripts/chat-layout-test.mjs | common.md | doc/plans/briefs/solo-multi-chat/web-panel/w1-help-and-journeys.md |

        L1's row covers everything under web/src/plan/ except W1's two paths there (web/src/plan/help/** and web/src/plan/ui/DESIGN.md): the work is in chat, live, review, state and api, and the directories new, feature, header, home, files, concept, members, inbox, attachments, findings-chat and run hold callers and tests of the single chat.
        AFTER THE WAVE (main agent, in order): cd web && node_modules/.bin/tsc -b --noEmit; node_modules/.bin/vitest run src/plan (every planner test: 24 files outside chat/ set the chat's atoms). Send every failure, with its output, to ONE loom-software-engineer fix worker (a second failure of the same test goes to loom-senior-software-engineer, briefed with both attempts; never for a visual or CSS fix). Then cd web && node_modules/.bin/oxfmt; cd web && bun run test:browser (the layout check CI runs; where no browser can launch, record its output line with loom memory as refused by the sandbox, never as passed); one loom check beside the final review round (loom-code-reviewer). Do NOT rebuild web/dist; integration-verify does.
        INVARIANTS: (1) hosted rendering does not change, except that a draft and its attachments belong to one chat and survive a reload and that a shared file offers no Restore; hosted tests keep every assertion, apart from one that pins an attachment leaving with another chat's post. (2) roomAudienceAtom and readerIdAtom are the only new mode values; no component takes a hosted or solo prop and none is forked. (3) Solo write controls follow canAuthorAtom; a browser that does not hold authoring sends no post, withdraw, interrupt, end or permission command. (4) Code that names a chat across browsers names the room, never the bridge session. (5) New chat sends no end command. (6) A pending prompt of a solo chat is visible in every browser and answerable in the holder's. (7) No room module enters the plan.html entry chunk (web/scripts/bundle-rules.json). (8) No fixture entry under web/src/plan/api/fixtures is removed or changed; entries are added. (9) A post carries the attachments of its own target's draft and no other; a handler that awaits reads its target before the await. (10) Every chat command that reaches a session names its chat or its session. (11) New chat ends nothing on a feature and still asks and ends first on a session that is no room.
        REVIEW FOCUS (paste into the reviewer prompt, with the design brief, the INVARIANTS and INTEGRITY lines): the hosted guide is its one line and the solo guide the plan's three points; the draft store is one module keyed by project and target with no second attachment list; elsewhereSessionAtom and the end-first flow serve only a session that is no room; the journey runs both phases through scripts/plan-journeys.sh and throws Pending, never passes, for what it could not observe; every people surface is absent in solo and present in hosted, the ones the plan's "Stage web-panel" section adds to the design brief's list included; the words of the design brief's table; no leftover reader of the snapshot and delta frames; no comparison with youAtom's person id is left in a room component (readerIdAtom replaces each); every control of a session that is no room sends its session id; the default view rule of D11; every named test of the plan's "Stage web-panel" table exists and asserts what its row says; tests through the lazy room chunk await findBy and preload it; judge each frozen contract against its rejects text.
        INTEGRITY: edits to existing tests are expected in web/src/plan/chat/ (every test that seeds the snapshot atom or plays snapshot and delta frames, among them new-chat.contracts.test.tsx, chat.contracts.test.tsx, hearth.contracts.test.tsx, context.contracts.test.tsx, queue-returned.contract.test.ts, panel.test.tsx, model.test.ts, replay.test.tsx and commands.test.ts), in web/src/plan/new/kickoff-route.test.tsx and kickoff-head-background.test.tsx (they play the snapshot frame through the socket), in tests that pin the refusal of an attach or a feature chat while a session runs elsewhere, in tests that pin one attachment list for the whole panel, and in web/src/plan/help/chat-scene.test.tsx and hosted-help.contracts.test.tsx where the help text changed. Reason: Decisions D1, D4 and D12 retire the single solo chat, its snapshot and delta frames, the end-then-start flow and the sessionless send. Each changed assertion must still assert what the reader sees or what is sent, on the room model. Any other lost assertion is a defect. The test-integrity events these edits raise are filed together in ONE loom stage dispute-integrity web-panel after the final review (copy the ids from loom stage review integrity web-panel), with this paragraph as the reason.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; the contract file holds only contract tests and their private helpers; each test at most 50 lines, the file at most 400 lines and oxfmt-clean):
        - web/src/plan/chat/solo-rooms.contracts.test.tsx mounts ChatPanel the way seat() of web/src/plan/chat/rooms-panel.test.tsx does: storeFor() of panel-test-kit.tsx, the panel rendered inside a MemoryRouter whose initialEntries name the screen (the feature route of that test for a feature, "/" for no feature; the kit's own mount has no router and cannot place the panel on a feature), roomOf and bridgeSession of room-test-kit.ts, the room chunk preloaded in beforeAll, every query through findBy. It captures sent commands the way rooms-composer.test.tsx does. Every contract is a top-level it() whose title is exactly its test string; no describe wraps them, because the contract runs as vitest run <file> -t '^<title>$'. A solo store has serverInfoAtom with hosted unset and read_only empty, youAtom with a public_id and person null, and authoringAtom whose holder carries a public_id and a name (web/src/plan/state/atoms.ts); the reader holds authoring when the two public ids match. Frames reach the store through applyChatFrame (web/src/plan/chat/model.ts): a room list, a room snapshot and a session_snapshot, in the shapes of web/src/plan/api/schema-rooms.ts and schema-chat.ts. On a solo planner a chat's and a message's author id and a prompt's asker id are "local". A pending prompt is built as promptBy of rooms.contracts.test.tsx builds one, and answer buttons are found as its answerButtons finds them (buttons whose name matches /allow|deny/i).
        - web/src/plan/api/fixtures/chat-snapshot.json holds one session whose id is 00000000-0000-4000-8000-000000000001 and whose state is "permission"; the text "Please update the bridge plan." occurs in it more than once, so it is found with findAllByText. A session_snapshot frame built from it carries that id both as the frame's session_id and as snapshot.session.id.
        - Labels the contracts read: the box's placeholder "Message Claude" (the hosted placeholder also starts with these words, so the contracts compare the whole placeholder); buttons named "New chat", "Chats", "Send", "Stop"; the list heading that starts with "Ended"; the guide point "Every message goes to Claude."; the block reason "<holder name> holds authoring".
        - Commands the contracts expect: a new chat sends { type: "chat", command: "post", feature, client_id, text } whose chat is null or absent; a session that is no room sends { command: "send", session, client_id, text } and { command: "interrupt", session }.
        The contracts are red at freeze: on a solo planner roomFeatureAtom is null, so the panel draws the single-chat body. The hosted half of a-solo-feature-with-no-open-chat-shows-the-new-chat passes today and guards the hosted default view; its solo half is red.
      files:
        - "web/src/plan/chat/**"
        - "web/src/plan/live/**"
        - "web/src/plan/review/**"
        - "web/src/plan/state/**"
        - "web/src/plan/api/**"
        - "web/src/plan/help/**"
        - "scripts/plan-journeys.sh"
        - "web/scripts/plan-journeys.mjs"
        - "web/scripts/plan-journeys-chat.mjs"
        - "web/scripts/plan-journeys-kit.mjs"
        - "web/scripts/plan-chat-screens.mjs"
        - "web/scripts/chat-layout-kit.mjs"
        - "web/scripts/chat-layout-test.mjs"
        - "web/src/plan/ui/DESIGN.md"
        - "web/src/plan/**"
        - "loom/src/plan_server/**"
      before_stage:
        - command: "rg -qF 'ContextPrompts room={{ feature, chat: null }}' web/src/plan/chat/room-content.tsx"
          description: "the open-items pill mount this stage must keep is in the tree"
        - command: "test -d web/scripts/hosted/fake-claude"
          description: "the scripted responder the solo journey reuses exists"
        - command: "rg -q 'chat_records' loom/src/plan_server/collab/rooms"
          description: "solo-rooms is merged: rooms read the store that serves both modes"
      after_stage:
        - command: "rg -q 'readerIdAtom' web/src/plan/chat/room-audience.ts"
          description: "the audience module exports the reader the room components compare with"
        - command: "rg -q 'roomFeatureAtom' web/src/plan/chat/room-panel-state.ts"
          description: "the panel state still names the feature whose chats it lists"
      acceptance:
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan"
          timeout_secs: 3600
        - "for f in plan-journeys plan-journeys-chat plan-journeys-kit plan-chat-screens chat-layout-kit chat-layout-test; do node --check web/scripts/$f.mjs || exit 1; done"
        - "bash -n scripts/plan-journeys.sh && rg -qF -- '--phase=after' scripts/plan-journeys.sh && rg -qF 'fake-claude' scripts/plan-journeys.sh"
        - "web/node_modules/.bin/markdownlint-cli2 web/src/plan/ui/DESIGN.md"
        - "rg -qF 'two chats on one feature' web/scripts/plan-journeys-chat.mjs"
        - "rg -qF 'two chats on one feature' web/scripts/plan-journeys.mjs"
        - "rg -n 'frame: ?\"snapshot\"' web/scripts; test $? -eq 1"
        - "rg -n 'soloSnapshotAtom' web/src; test $? -eq 1"
        - "rg -n 'person\\?\\.id' web/src/plan/chat/room-projection.ts web/src/plan/chat/room-permission.tsx web/src/plan/chat/room-controls.tsx; test $? -eq 1"
        - "rg -qF 'a read-only solo browser sees a pending prompt and no answer buttons' web/src/plan/chat && rg -qF 'the solo list counts other chats that need an answer' web/src/plan/chat && rg -qF 'a suggestion card shows in a solo room view' web/src/plan/chat && rg -qF 'the pressure dialog says it pauses the open chats' web/src/plan && rg -qF 'a solo screen shows its session before the list' web/src/plan/chat"
        - "for t in 'an attachment stays with the chat it was added in' 'a new solo chat shows its prompts while another chat works' 'confirming a kickoff names its session' 'a file two chats changed at once offers no restore' 'a solo attach on a feature is not refused for a session elsewhere'; do rg -qF \"$t\" web/src/plan || { echo \"missing test: $t\"; exit 1; }; done"
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::"
          timeout_secs: 3600
      artifacts:
        - "web/src/plan/chat/room-audience.ts"
        - "web/src/plan/chat/room-drafts.ts"
      wiring:
        - source: "web/src/plan/chat/*.tsx"
          pattern: "<ContextPrompts room={{ feature, chat: null }} />"
          literal: true
          description: "the new-chat view keeps the open-items pill mount the delegation-doctrine plan's blocking amendment requires (the named test a new solo chat shows its prompts while another chat works proves it on solo)"
        - source: "web/src/plan/new/proposal.tsx"
          pattern: "session"
          literal: true
          description: "the kickoff confirm names its session"
        - source: "web/src/plan/chat/room-composer.tsx"
          pattern: "roomAudienceAtom"
          literal: true
          description: "the room composer takes its words and its people surfaces from the audience"
        - source: "web/src/plan/chat/room-panel-state.ts"
          pattern: "roomAudienceAtom"
          literal: true
          description: "the panel's view rule reads the audience for the solo default view"
      contracts:
        - id: the-solo-panel-lists-chats-and-new-chat-ends-none
          file: web/src/plan/chat/solo-rooms.contracts.test.tsx
          test: "a solo feature panel lists its chats and New chat starts one beside them"
          scenario: "a solo store whose reader holds authoring, the screen on feature alpha, and a room list for alpha with one working chat and one ended chat: the list shows a row for each, the ended one under the heading that starts with Ended; pressing New chat shows a box with the placeholder 'Message Claude'; typing 'second' and pressing Send sends one chat command with command 'post', feature 'alpha', text 'second' and a chat that is null or absent, and no command 'end', 'start' or 'send' is sent"
          rejects: "a solo panel that still starts a chat with start and send, or that ends the running chat before a new one (the 'End the current chat first?' flow)"
        - id: the-solo-composer-addresses-claude
          file: web/src/plan/chat/solo-rooms.contracts.test.tsx
          test: "a solo chat's composer sends every message to Claude and offers no people"
          scenario: "the same solo store with the working chat opened and its room snapshot applied: the box's whole placeholder is 'Message Claude'; the send button's name is 'Send' for the draft 'thanks' and for the draft '@claude thanks'; with the draft 'ask @dana' no list of people is offered (no element with role listbox or option) and pressing Send sends one chat command with command 'post', the chat's id and the text 'ask @dana'; no text containing 'Everyone' or 'everyone' is in the panel; while the chat's turn runs the stop control's name is 'Stop'"
          rejects: "a solo composer that keeps the hosted words (the placeholder that goes on after 'Message Claude', 'Ask Claude', 'Stop for everyone') or the hosted mention menu, or that renders nothing because it draws only on a hosted planner"
        - id: a-read-only-solo-browser-reads-chats
          file: web/src/plan/chat/solo-rooms.contracts.test.tsx
          test: "a solo browser that does not hold authoring reads a chat and cannot write"
          scenario: "a solo store whose authoringAtom holder is another public_id named Dana, feature alpha, the room list with one working chat, that chat opened and its snapshot with the message 'first' applied: the row and the text 'first' render, the message box is disabled, the text 'Dana holds authoring' is shown, and pressing Enter in the box sends no chat command with command 'post'; while the chat's turn runs, a button named 'Stop' is absent or disabled, and pressing it where it exists sends no command 'interrupt'"
          rejects: "a panel that hides chats from a read-only browser, or whose solo write gate is the feature role (always owner on a solo planner), so the box or Stop stay enabled for a browser the server will refuse"
        - id: an-ended-solo-chat-stays-readable
          file: web/src/plan/chat/solo-rooms.contracts.test.tsx
          test: "an ended solo chat opens read-only from the list"
          scenario: "the solo store whose reader holds authoring, a room list with one ended chat and one working chat; pressing the ended chat's row and applying its room snapshot (state ended, messages 'one' and 'two') shows both texts and no message box, and the bar has a button named 'New chat'"
          rejects: "a panel that drops a chat from the list when it ends or replaces its transcript with the empty greeting, as the single solo chat did once the next chat started"
        - id: a-session-that-is-no-room-sends-by-id
          file: web/src/plan/chat/solo-rooms.contracts.test.tsx
          test: "a solo session that is no room sends to its session id"
          scenario: "the solo store whose reader holds authoring, the screen on no feature, and a session_snapshot frame built from web/src/plan/api/fixtures/chat-snapshot.json as the contract surface says (the fixture's own session id S, feature and plan null, state working): the text 'Please update the bridge plan.' renders; pressing the stop control sends a chat command with command 'interrupt', session S and a chat that is null or absent; with the state idle, typing 'more' and sending sends a chat command with command 'send', session S and text 'more'"
          rejects: "a solo panel that still waits for snapshot and delta frames (it shows the empty greeting for a session the server sent as session_snapshot) or that sends a send with no session"
        - id: a-solo-holder-answers-a-prompt-in-a-chat
          file: web/src/plan/chat/solo-rooms.contracts.test.tsx
          test: "a solo holder sees and answers a prompt in a chat"
          scenario: "the solo store whose reader holds authoring, feature alpha, a working chat opened, and its room snapshot holding one pending prompt whose asker id is 'local': a button whose name matches /allow/i and one whose name matches /deny/i render; pressing the allow button sends a chat command with command 'permission' and chat equal to the chat's id; on a solo store whose authoring holder is another public_id, the same snapshot renders the prompt (an element whose accessible name starts with 'Permission:') and no button whose name matches /allow|deny/i"
          rejects: "room code that shows and answers a prompt only when the asker's id equals the signed-in person's id: a solo reader has no person, so the prompt never appears and the turn waits until it times out"
        - id: a-solo-feature-with-no-open-chat-shows-the-new-chat
          file: web/src/plan/chat/solo-rooms.contracts.test.tsx
          test: "a solo feature with no open chat shows the new chat first"
          scenario: "the solo store whose reader holds authoring, feature alpha, and a room list holding only an ended chat: with no press the panel shows the text 'Every message goes to Claude.' and a message box; the same list on a hosted store whose reader is an editor of alpha (set up as rooms-panel.test.tsx sets one up) shows the ended chat's row and no message box"
          rejects: "a view rule that sends a solo author to a list with nothing to open before they can type, or one that changes the hosted default view"

    - id: server-cleanup
      name: "One chat implementation on the server"
      summary: "Deletes the session bridge's single-chat half, the single-chat frames and the sessionless send, now that both modes use rooms and per-session frames. Nothing a user sees changes."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript"]
      implementers: ["claude"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: ["web-panel"]
      description: |
        Delete the solo single-chat code that the two earlier stages left without a caller, per Decisions D4 and D12 of the plan (doc/plans/IN_PROGRESS-PLAN-solo-multi-chat.md). Behaviour does not change in either mode.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust runs through --manifest-path loom/Cargo.toml, web commands through cd web.
        WHERE A BRIEF AND THE PLAN DIFFER, THE PLAN IS RIGHT: the plan's Decisions and its "Stage server-cleanup" section bind both workers; tell each so in its prompt and paste the worker's bullet from that section into it.
        Territories below are DISJOINT. Workers NEVER spawn subagents. Spawn both BY AGENT TYPE in ONE message, each with the fixed prompt plus "Your brief: <path>. Read it in full before anything else." Each brief lists what the other deletes, so both compile against the end state; the crate builds only once both have finished.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | one mode in the session bridge | sonnet | loom/src/plan_session/**; loom/tests/plan_session_bridge_core_contracts.rs; loom/tests/plan_session_bridge_core_contracts/**; loom/tests/plan_session_bridge_runtime_contracts.rs; loom/tests/plan_session_bridge_runtime_contracts/**; loom/tests/plan_session_bridge_e2e.rs; loom/tests/plan_session_bridge_e2e/**; loom/tests/planning_guidance_operator.rs; loom/tests/planning_guidance_operator/** | the plan's D4 and D12 | doc/plans/briefs/solo-multi-chat/server-cleanup/w1-bridge-single-mode.md |
        | W2 | server leftovers, the final wire, fixtures and web schema | sonnet | loom/src/plan_server/**; loom/tests/plan_chat_operator.rs; loom/tests/plan_chat_operator/**; web/src/plan/api/schema-chat.ts; web/src/plan/api/schema-chat.test.ts; web/src/plan/api/fixtures/chat-frames.json; web/src/plan/api/fixtures/chat-commands.json | the plan's D4 and D12 | doc/plans/briefs/solo-multi-chat/server-cleanup/w2-server-and-wire.md |

        AFTER THE WAVE (main agent, in order): cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings (it compiles the test targets under loom/tests/, which cargo build does not); the test commands of this stage's acceptance; cd web && node_modules/.bin/tsc -b --noEmit and node_modules/.bin/vitest run src/plan. A web file outside W2's list that still reads a removed fixture entry or sends a send without a session is fixed by ONE loom-software-engineer fix worker. Send every other failure, with its output, to ONE loom-software-engineer fix worker (a second failure of the same test goes to loom-senior-software-engineer, briefed with both attempts). Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; cargo test --manifest-path loom/Cargo.toml --test maintainability; one loom check beside the final review round (loom-code-reviewer). Nobody edits loom/maintainability-baseline.txt by hand: the commit hook tightens its rows and stages it.
        INVARIANTS: (1) no behaviour changes in either mode: only code without a caller goes. (2) The turn gate admits a delivery only while fewer turns than the cap run; a pressure session and a closing write take no slot. (3) No bridge listener runs under the bridge lock. (4) Every branch that still differs by mode stays (roles against the holder, the audience, the operations log, the inbox, write grants, pressure and run install, the bridge options). (5) The frozen contracts of solo-rooms pass without an edit.
        REVIEW FOCUS (paste into the reviewer prompt, with the INVARIANTS and INTEGRITY lines): the acceptance command that searches for the deleted names finds none, and no comment still describes the single chat; RoomsMode has no Option around it while TurnSlots.cap stays Option<u32> and is always Some; fixtures, Rust wire types and the web schema agree, and the web schema no longer parses the snapshot and delta frames; no test deleted whose subject still exists; judge each frozen contract against its rejects text.
        INTEGRITY: deletions of tests are expected only where the subject is deleted code: the busy refusal for a running chat, the single-chat frames' wire tests, and tests of chat_snapshot(for_holder) privacy for the one chat. Tests that used the deleted API as a helper (enable_rooms after construction, chat_snapshot(true), chat_session_id()) are rewritten against the config's turn_cap, bridge.sessions() and chat_snapshot_of(id) with the same assertions. Reason: Decision D4. Any other lost assertion is a defect. The test-integrity events these edits raise are filed together in ONE loom stage dispute-integrity server-cleanup after the final review (copy the ids from loom stage review integrity server-cleanup), with this paragraph as the reason.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER auto-memory.

        CONTRACT SURFACE (the contract session writes these before any code; a contract file holds only contract tests; each test fn at most 50 lines and rustfmt-clean):
        - loom/src/plan_server/wire/single_mode_contract_tests.rs parses JSON with serde_json into crate::plan_server::wire::chat::ChatCommand and ChatFrame. After this stage ChatCommand::Send and ChatCommand::ConfirmKickoff each have a required String field session, and ChatFrame has no snapshot and no delta variant. The snapshot JSON is include_str! of web/src/plan/api/fixtures/chat-snapshot.json (the relative path loom/src/plan_server/wire/tests_chat.rs uses) with a "frame": "snapshot" member added; the delta JSON is the first entry of web/src/plan/api/fixtures/chat-deltas.json with a "frame": "delta" member added.
        - loom/src/plan_session/bridge/single_mode_contract_tests.rs builds a bridge the way loom/src/plan_session/bridge/rooms_contract_tests.rs does, without calling enable_rooms (it no longer exists) and with the new field BridgeConfig.turn_cap: u32 set to 2. bridge.turn_slots() returns the TurnSlots of loom/src/plan_session/bridge/gate.rs, whose cap field is an Option<u32>.
        The contracts are red at freeze: a send without a session parses, both frames parse, and BridgeConfig has no turn_cap.
      files:
        - "loom/src/plan_session/**"
        - "loom/tests/plan_session_bridge_core_contracts.rs"
        - "loom/tests/plan_session_bridge_core_contracts/**"
        - "loom/tests/plan_session_bridge_runtime_contracts.rs"
        - "loom/tests/plan_session_bridge_runtime_contracts/**"
        - "loom/tests/plan_session_bridge_e2e.rs"
        - "loom/tests/plan_session_bridge_e2e/**"
        - "loom/tests/planning_guidance_operator.rs"
        - "loom/tests/planning_guidance_operator/**"
        - "loom/tests/plan_chat_operator.rs"
        - "loom/tests/plan_chat_operator/**"
        - "loom/src/plan_server/**"
        - "web/src/plan/api/schema-chat.ts"
        - "web/src/plan/api/schema-chat.test.ts"
        - "web/src/plan/api/fixtures/chat-frames.json"
        - "web/src/plan/api/fixtures/chat-commands.json"
        - "web/src/plan/**"
        - "loom/maintainability-baseline.txt"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::"
          timeout_secs: 3600
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_session_bridge_core_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_session_bridge_runtime_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_session_bridge_e2e"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_server_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - "rg -n 'chat_session_id|last_chat_owner|enable_rooms|\\.subscribe_chat\\(|\\.chat_snapshot\\(|fn chat_snapshot\\(|\\.turn_running\\(|Out::Delta|ChatFrame::Snapshot|ChatFrame::Delta' loom/src/plan_session loom/src/plan_server loom/tests -g '*.rs'; test $? -eq 1"
        - "rg -n '\"frame\": ?\"(snapshot|delta)\"' web/src/plan/api/fixtures; test $? -eq 1"
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan"
          timeout_secs: 3600
      wiring:
        - source: "loom/src/plan_server/chat/mod.rs"
          pattern: "turn_cap"
          literal: true
          description: "chat install passes the turn cap to the bridge through its config"
      contracts:
        - id: a-send-without-a-session-does-not-parse
          file: loom/src/plan_server/wire/single_mode_contract_tests.rs
          test: plan_server::wire::single_mode_contract_tests::a_send_without_a_session_does_not_parse
          scenario: "serde_json::from_value::<ChatCommand> of {command: 'send', client_id: 'c', text: 't', attachments: []} is an error; the same object with session: 's-1' parses to a Send whose session is 's-1'"
          rejects: "a wire that keeps the sessionless send as an optional field, which a server running several sessions can only refuse at run time or route by guessing"
        - id: the-single-chat-frames-are-gone
          file: loom/src/plan_server/wire/single_mode_contract_tests.rs
          test: plan_server::wire::single_mode_contract_tests::the_single_chat_frames_are_gone
          scenario: "serde_json::from_value::<ChatFrame> of the chat-snapshot.json fixture object with frame 'snapshot' added is an error, and of the first chat-deltas.json entry with frame 'delta' added is an error; the same snapshot wrapped as {frame: 'session_snapshot', session_id: 's-1', snapshot: <fixture>} parses"
          rejects: "a server that still defines the frames of the single chat, so a consumer can be written against a stream that nothing publishes"
        - id: the-bridge-runs-several-sessions-with-no-mode-call
          file: loom/src/plan_session/bridge/single_mode_contract_tests.rs
          test: plan_session::bridge::single_mode_contract_tests::the_bridge_runs_several_sessions_with_no_mode_call
          scenario: "a bridge built as rooms_contract_tests.rs builds one, with BridgeConfig.turn_cap 2 and no mode call; two authoring starts both succeed, bridge.sessions() lists both, and bridge.turn_slots().cap is Some(2)"
          rejects: "a bridge that keeps the single-chat capacity check as its default, so a caller that forgets a mode call gets 'a chat is running' on the second start; and a bridge that takes turn_cap in its config and runs with another cap"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Rebuilds the web bundle, runs the full Rust and web suites, reviews the three stages, checks the rewritten spec against the build, and runs the solo journey, the hosted journeys and the browser layout check where the sandbox allows; what a person still has to confirm on a real planner is listed in the run review."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-frontend-design", "loom-security-audit"]
      working_dir: "."
      dependencies: ["server-cleanup"]
      description: |
        Final verification of the plan (doc/plans/IN_PROGRESS-PLAN-solo-multi-chat.md). Verify FUNCTIONAL INTEGRATION; passing tests alone do not prove it. NEVER auto-memory.
        Use parallel subagents and skills to maximize performance.
        UI WORK: every agent and subagent that writes, fixes or reviews UI code loads loom-frontend-design before starting; one design brief is written first and quoted verbatim into every worker and codex brief. The design brief is the section "Design brief" of doc/plans/briefs/solo-multi-chat/web-panel/common.md; it keeps the design language of web/src/plan/ui/DESIGN.md and web/src/plan/ui/design.css.
        CONTEXT: read the plan's Decisions, "What happens to each solo behaviour" and "Testing in each mode", the three common.md files under doc/plans/briefs/solo-multi-chat/, loom memory show --all, doc/loom/knowledge/INDEX.md and only the planner sections it points to.
        FIRST: cd web && bun run build, so web/dist matches the merged sources, then cargo build --manifest-path loom/Cargo.toml (the binary embeds web/dist); then run loom check integration-verify once. Zero tolerance; nothing is pre-existing. AFTER ANY LATER CHANGE to a file under web/ that is no test, run both builds again before the next check: loom/tests/web_bundle_fresh.rs compares the stamp web/dist/.source-hash, which only bun run build writes, with the sources, and the bundle comparison in this stage's acceptance compares everything else.
        CODE REVIEW: spawn parallel loom-code-reviewer subagents: security (the holder gate on every solo room command and session control, the solo store path and symlink refusal, returned text to the holder only, Restore refused for a shared file before any write, no Authoring start between a run's pause and its resume, no hosted-only feature reachable on a solo planner), architecture (one acting-person seam, one audience value, no mode check that two arms answer alike, Records::of unchanged), test coverage in each mode (every consumer of the per-session stream and every room command has a solo test and a hosted test), and the UI (the design brief's absences and words on solo, hosted unchanged). Fix every finding with an engineer agent of the tier the fix needs; every finding is fixed or disputed, never deferred. Weigh every pending reviewer suggestion; resolve each implemented one with loom memory resolve <id> --outcome implemented --reason <what changed>.
        SPEC CONFORMANCE: compare doc/product/feat-planner index.md and sections 01, 02, 07, 08, 09, 10, 11 and 12, and doc/product/planner-collaboration section 05, with the build, heading by heading for the rows of the plan's inventory table and for the settled details of Decisions D2, D5, D7, D8, D9, D11, D12 and D13. Fix the code for a gap, or the section when the build is right, and record each as loom memory note "spec-conformance: ...".
        FUNCTIONAL (from this session's shell, after the builds; every script takes the loom binary and an output directory, here loom/target/debug/loom and a directory made with mktemp -d under $TMPDIR): (1) scripts/plan-journeys.sh <binary> <out>, without --strict: it prints PASS, FAIL or PENDING for each journey; "two chats on one feature" starts its own planner with the scripted responder, restarts it between its two phases, and prints PASS, or PENDING with what is missing; a PENDING journey is outstanding verification, never a pass. (2) scripts/hosted-journeys.sh --only rooms --only rooms-prompts --only restart <binary> <out>: it prints PASS or FAIL for each journey and has no pending state. (3) scripts/plan-screens.sh --driver=web/scripts/plan-chat-screens.mjs <binary> <out> <route>... (run from the repository root, since a relative --driver is read from where the script is called; its usage is [--worktree-doc] [--driver=<path>] [--themes=<id>,<id>] [--browser=chromium|firefox] <loom-binary> <out-dir> <route>...; the routes are a feature's route for the list, new chat and chat, and /files for the session view): look at the solo list, new chat and chat at the widths it captures, in both themes. (4) cd web && bun run test:browser, the browser layout check. A stage sandbox has no tmux socket and may have no browser: a script that fails because tmux cannot bind its socket or the browser cannot launch is recorded as refused by the sandbox with its output line, never as passed, and never fixed by changing the script. Any other failure is a defect to fix. The run review lists, as still to be confirmed by a person, every operator step of the plan's "Testing in each mode" that the solo journey did not pass: all five when it was PENDING, failed or was refused by the sandbox, none when it printed PASS.
        Record discoveries to loom memory for knowledge-distill, including every knowledge file contradicted by the tree: loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml && loom/target/debug/loom --version"
          timeout_secs: 1800
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run"
          timeout_secs: 2400
        - command: 'cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/planner-dist.XXXXXX") && node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error && diff -r -x .source-hash "$d" dist && LOOM_BUNDLE_CHECK_DIST="$d" node scripts/bundle-check.mjs'
          timeout_secs: 900
        - "git ls-files '*.md' | rg -v '^doc/plans/' | rg -v '^loom/tests/fixtures/' | xargs web/node_modules/.bin/markdownlint-cli2"
      files:
        - "web/dist/**"
        - "loom/**"
        - "web/src/**"
        - "web/scripts/**"
        - "doc/product/feat-planner/**"
        - "doc/product/planner-collaboration/**"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Rewrites the planner knowledge to the one chat implementation: rooms and per-session frames in both modes, the solo store, the holder as solo's write gate, and the mistakes and decisions of the run."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; update user docs. NEVER auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries; lean on them and keep code spot-reads narrow.
        START with loom memory pending --group; read the plan's Decisions and the knowledge sections they touch: architecture/planning-session-bridge.md (Chat model, Rooms mode: the bridge has one mode now), architecture/planner-rooms-and-reviews.md (rooms run in both modes; the acting person; the audience), architecture/planner-hosted-mode.md (what stays hosted-only; Records::of and chat_records), architecture/planner-web-shell.md (Chat home and the chat panel) and architecture/planner-room-panel-and-inbox-ui.md (the composer's words per audience), plus mistakes/planner-rooms-and-reviews.md.
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; confirm no heading got duplicated. Every sentence that says a solo planner has one chat, that a stream or function "serves solo only", or that a consumer "picks the stream by mode" is stale after this plan: rewrite its section to the current truth, with no history words outside the mistakes files.
        Then curate mistakes (prevention rules), patterns, decisions and conventions via loom knowledge update. Record as concerns, each with the condition that would justify it: chat lists for standalone plans and the project (Decision D2); a session that is no room is unreadable after its end in a tab opened later, and on a hosted planner nothing refuses a second such session in one place (D2); a fast stop without closing writes on a solo planner (D7); a paused or recovered chat's queued messages wait for its next post (D7); a recovered room session gets no closing write (D7); a pressure run denies open prompts (D13); a message accepted as a run starts stays queued until the chat's next post (D13); Restore is withheld from both turns when two overlap on a file, until a PostToolUse event attributes writes per session (D9); a solo feature created again under a deleted feature's name lists the earlier chats (D2); one session that is no room at a time on a solo planner (D2); the turn cap bounds admissions, so observed turns can exceed it (D8); the operator steps the solo journey left PENDING; and auto-opening a feature's only open chat. The description of plan.claude_turns in the user documentation covers both modes. TIER ROUTING: about 40 lines or fewer inline in the tier-1 file; larger via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link.
        Update the README sections that describe loom plan chats if integration-verify left a gap; if nothing user-facing changed there, record why in memory.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
      files: ["doc/loom/knowledge/**", "README.md", "CONTRIBUTING.md"]
```

<!-- END loom METADATA -->
