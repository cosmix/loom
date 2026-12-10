# L1: the solo chat panel on the room model

Where this brief and the plan differ, the plan is right.

Role: `loom-lead-engineer`. Read `common.md` in this directory first; its design brief binds you
and every subagent you spawn (load `loom-frontend-design` before any UI code). You design this
sub-system and build it with a team of at most three subagents; the split is yours.

## Files you own

Everything under `web/src/plan/` except W1's two paths there, `web/src/plan/help/**` and
`web/src/plan/ui/DESIGN.md`. The work is in `chat/`, `live/`, `review/`, `state/` and `api/`;
the directories `new/`, `feature/`, `header/`, `home/`, `files/`, `concept/`, `members/`,
`inbox/`, `attachments/`, `findings-chat/` and `run/` hold callers and tests of the single chat,
and they are yours too.

W1 owns `web/src/plan/help/**`, `web/src/plan/ui/DESIGN.md`, `scripts/plan-journeys.sh` and the
scripts under `web/scripts/` that the stage touches (`plan-journeys.mjs`,
`plan-journeys-chat.mjs`, `plan-journeys-kit.mjs`, `plan-chat-screens.mjs`,
`chat-layout-kit.mjs`, `chat-layout-test.mjs`).

## Problem

The web app has two chat models. `web/src/plan/chat/model.ts` picks
`hostedChatSnapshotAtom ?? soloSnapshotAtom`; `room-model.ts`, `room-panel-state.ts`,
`room-send.ts`, `room-composer.tsx` and others return early unless `serverInfoAtom.hosted` is
set. Solo starts a chat with `start`, sends with a sessionless `send`, and ends the running chat
before a new one (`offer-flow.ts` `confirmEndFirst`, `endCurrentChat`, `createOfferStarter`).
Make the room model the one model for a feature's chats in both modes and delete the solo
single-chat model.

## Where the mode gates are today

- `room-panel-state.ts`: `roomFeatureAtom` is null unless hosted. This is the main gate:
  `roomViewAtom`, `useRoomPanel` (which sends `list`) and the panel body follow it. `roomViewAtom`
  shows the `session` view whenever the screen has a session that is no room, live or concluded,
  before it looks at the list.
- `room-model.ts`: `selectRoomAtom`'s setter, `installRoomPresence`, `sendRoomPresence` and
  `hostedChatSnapshotAtom` do nothing unless hosted. `projectRoom(snapshot, live, person id)`
  marks the reader's own messages by person id.
- Room code that knows the reader by person id: `room-projection.ts` keeps a pending prompt only
  when its asker is the reader, `room-permission.tsx` draws Allow and Deny for the asker and
  `room-controls.tsx` shows withdraw, edit and the returned-text refill for the author; all read
  `youAtom.person?.id`, which is null on a solo planner.
- `model.ts`: `soloSnapshotAtom`, the `snapshot` and `delta` arms of `applyChatFrame`, the
  unconfirmed-send machinery for the solo `send`, the `previous` chat. It exports a writable
  `snapshotAtom` backed by `soloSnapshotAtom`; 24 files under `new/`, `feature/`, `header/`,
  `home/`, `files/`, `concept/`, `members/`, `inbox/`, `attachments/` and `findings-chat/` set
  it.
- `session-home.ts`: `canStartChatHereAtom` is true in solo; `elsewhereSessionAtom` says the
  server runs one chat at a time; the server now runs one session that is no room at a time. `screenOfPath` decides which screen a chat belongs to.
- `offer-flow.ts`, `room-offer.tsx` (`chooseRoomOffer`), `panel.tsx` `ChatRegistrations`.
  `SuggestionCards` and `ConfigBlockNotice` render only from `composer.tsx` `ComposerArea`, which
  the room views replace.
- `commands.ts`: `startChat`, `sendMessage`, `withdrawMessage`, `answerPermission` and the other
  controls send no session id. `room-send.ts` sends a new chat's post with `chat: null`.
- `room-send.ts` (needs hosted and a role), `room-composer.tsx`, `room-controls.tsx`,
  `room-attach.tsx`, `stop-control.tsx`, `start-chat.tsx`, `composer-hooks.ts`,
  `suggestion-cards.tsx`, `permission-fetch.tsx`, `pressure/use-pressure.ts`, `chat-bar.tsx`,
  `panel-collapse.tsx`.
- `web/src/plan/live/`: follow and presence publish `openChatIdAtom`; they stay hosted-only.
- Callers outside `chat/`: four production files import `elsewhereRefusal` or
  `elsewhereSessionAtom` (`findings-chat/discuss.ts`, `files/doc-heading-view.tsx`,
  `attachments/add-to-chat.tsx`, `concept/concept-route.tsx`); `new/proposal.tsx`,
  `new/kickoff-start.ts`, `home/move-into-feature.tsx` and `feature/draft-team-panel.tsx` call
  `sendMessage`, `startChat` and `endChat`.

## What must hold when you are done

1. `roomAudienceAtom` and `readerIdAtom` exist (`common.md`) and are the only places the two modes
   differ in the chat panel, beside the role and holder atoms that already exist. Every room
   component that compared an author or an asker with `youAtom.person?.id` reads `readerIdAtom`.
2. On a solo feature screen the panel is the four-view panel; `list` is sent on connect; a
   message in the new chat posts `{ command: "post", feature, client_id, text, .. }` with
   `chat: null` (as `room-send.ts` sends it today); a message in a chat posts with `chat`.
3. The words and absences of the design brief hold in solo, the people words beyond its first list
   included; hosted renders as before. The default view follows D11's rule in `common.md`. The
   room views draw `SuggestionCards` and `ConfigBlockNotice` for the `claude` audience. The
   pressure dialog says `Pauses your open chats while it runs; they stay listed.` when a chat of
   the feature is not ended.
4. Solo write controls follow `canAuthorAtom`; a read-only browser reads and sees a pending
   prompt without Allow and Deny.
5. A session that is no room: `sendMessage` and every control send `session: <id>` in both
   modes, with no `chat`. `snapshotAtom` stays exported and writable (a write seeds the session
   snapshot of the session it names; the read is the screen's session); `sendMessage`,
   `endChat`, `interruptChat` and `startChat` keep their signatures and take the session id from
   the session the panel shows. On a solo planner several such sessions can be live (one per
   place); the panel shows the one that belongs to the screen, as `hostedChatSnapshotAtom` picks
   it today. The server keeps one session that is no room at a time (D2), so `elsewhereRefusal`,
   `elsewhereSessionAtom` and `ElsewhereBody` stay, narrowed, and none is removed:
   `elsewhereSessionAtom` is the live session that is no room whose home is another screen; the
   starts of such a session (`start-chat.tsx`, `new/kickoff-start.ts`) keep the refusal; the
   four importers that attach (`findings-chat/discuss.ts`, `files/doc-heading-view.tsx`,
   `attachments/add-to-chat.tsx`, `concept/concept-route.tsx`) refuse only when their
   destination is a session that is no room, and on a feature screen attach into the open
   target's draft. They never refuse an action on a feature's chat.
6. Offers on a feature (draft-all, write-section and the rest) start a room in both modes
   through `chooseRoomOffer`. `useNewChat` keeps `confirmEndFirst` and `endCurrentChat` where
   the panel is no feature room (New chat on a session that is no room asks, ends the live
   session, then starts); the end-then-start arm of `createOfferStarter` is deleted when no
   caller is left.
7. Send to author (solo only): Attach puts the passage in the draft of the chat the holder has
   open, room or session; with the list showing it opens the new chat and puts it there.
8. Deleted: `soloSnapshotAtom` and the `snapshot` and `delta` arms of `applyChatFrame`, with the
   code only they used. Keep the `snapshot` and `delta` members of the frame schema and their
   fixture entries: `server-cleanup` removes them with the server's types. Tests stop reading
   the `snapshot` and `delta` entries of `web/src/plan/api/fixtures/chat-frames.json`.
   `new/kickoff-route.test.tsx` and `new/kickoff-head-background.test.tsx` send the `snapshot`
   frame through the socket and move to `session_snapshot`.
9. The pressure feed, the run offer and the kickoff flow work in solo as before, in the session
   view.
10. Wire types. `api/schema-chat.ts` gains `session` (a nullish string) on `send`, `withdraw`,
    `permission`, `allow_session_fetches`, `allow_fetch_host`, `ask_fetches_again`, `interrupt`,
    `end` and `confirm_kickoff`, and `chat` on the two fetch commands. Every sender in
    `chat/commands.ts`, `new/proposal.tsx`, `chat/permission-fetch.tsx` and
    `chat/fetch-grant-line.tsx` names its target (D12): `new/proposal.tsx` names the kickoff
    session on `confirm_kickoff` and on the `send` that follows it, and the fetch controls name
    the chat or session whose prompt drew them. `api/fixtures/chat-commands.json` gains
    entries that carry `session`; no fixture entry is removed or changed in this stage, because
    Rust tests parse the same files. `chat-room-commands.json` is unchanged.
11. No room module enters the `plan.html` entry chunk: `web/scripts/bundle-rules.json` forbids
    `room-composer`, `room-transcript`, `room-controls` and `room-content` in it, and solo code
    reaches them through the lazy room chunk only.
12. Drafts. The draft store lives in `room-drafts.ts`, replaces its in-memory map and gives each
    target its own attachments, so the one shared `pendingAttachmentsAtom` list no longer feeds a
    room post; `room-send.ts` `prepare` reads one target's draft. Storage key, chips, post and
    awaiting handlers follow D11 (`common.md`). The composer of a session that is no room keeps
    `draftAtom` and its key; nothing is copied into a room draft. This fixes hosted too.
13. The Chat button's count follows D11: pending prompts of the chat shown plus one for every
    other chat of the feature whose list row says it needs an answer, never counting the chat
    shown through its list row as well; its accessible name carries the same number; answering a
    prompt lowers both.
14. The new-chat view keeps `<ContextPrompts room={{ feature, chat: null }} />`, and a wiring
    entry pins the literal; a press fills the new chat's draft and no other, and the pill shows
    while another chat of the feature works.
15. Restore. "What a turn changed" reads `shared` from the server (`api/` schema, `review/`) and
    shows `Another chat's turn ran while this file changed. Restore is not available for it.` in
    place of the file's Restore button; a file without `shared` keeps the button.
16. People words beyond the design brief's first list are absent for the `claude` audience:
    `Started by` and `Ended by` (`chat-list-row.tsx`, `room-head.tsx`), `replying to` and
    `Stopped by` (`room-transcript.tsx`), and `<name> asked`, `Allowed by <name>` and
    `Waiting for <name> to decide` (`room-permission.tsx`).

## Named tests

Vitest titles are pinned (in `web/src/plan/chat/` unless a row says otherwise); an acceptance
command checks each exists.

| Test title | Proves |
| --- | --- |
| `a read-only solo browser sees a pending prompt and no answer buttons` | the prompt renders for every browser; Allow and Deny follow `canAuthorAtom` |
| `the solo list counts other chats that need an answer` | two chats each hold one pending prompt: with either open the Chat button shows `2 decisions waiting` and its accessible name says so; after the open chat's prompt is answered both say one |
| `an attachment stays with the chat it was added in` | Attach is pressed in chat A and the document arrives after the reader opened chat B: a post in B carries no attachment; after a remount on the same storage, A's draft holds its text and the attachment |
| `a new solo chat shows its prompts while another chat works` | with another chat of the feature working, the new-chat view draws the pill; a press fills the new chat's draft and leaves the other chat's draft empty |
| `confirming a kickoff names its session` (in `web/src/plan/new/`) | the proposal's confirm sends `confirm_kickoff` with the kickoff session's id |
| `a file two chats changed at once offers no restore` (in `web/src/plan/`) | a changed file with `shared` shows D9's line and no Restore button; one without it shows the button |
| `a solo attach on a feature is not refused for a session elsewhere` | with a live session that is no room on another screen, attaching on a feature screen fills the open target's draft, and starting a session that is no room is refused |
| `a suggestion card shows in a solo room view` | `SuggestionCards` is drawn in the room views for the `claude` audience and not on a hosted planner |
| `the pressure dialog says it pauses the open chats` | the dialog's line for a feature with an open chat |
| `a solo screen shows its session before the list` | the `session` view wins over `list` and `new` while the screen has a session that is no room |

## Tests

- The frozen contracts pass.
- Every existing solo chat test either still passes or is rewritten to the new rule; none is
  deleted without a replacement. Tests that pin the single chat
  (`new-chat.contracts.test.tsx`, `chat.contracts.test.tsx`, `hearth.contracts.test.tsx`,
  `context.contracts.test.tsx`, `queue-returned.contract.test.ts`, `panel.test.tsx`,
  `model.test.ts`, `replay.test.tsx`, `commands.test.ts`, and the tests that pin the refusal of a
  second chat for a feature's chats) are the expected ones; list each changed assertion and the Decision
  that retires it in your report. The pill's tests (`context-prompts.test.tsx`,
  `open-items-prompt.contracts.test.tsx`, `composer-concluded.test.tsx`,
  `start-chat-access.test.tsx`, `rooms-composer.test.tsx`) keep their assertions unless they pin
  the single solo chat.
- Each view and each control gets a solo test beside its hosted one: the list, a chat, the new
  chat, the session view, post, withdraw, stop, end, permission answer, a read-only browser.
- A test that renders through the lazy room chunk preloads it and awaits `findBy`.
- Focused runs: `cd web && node_modules/.bin/vitest run src/plan/chat src/plan/live
  src/plan/review src/plan/api`, then `src/plan` for every planner test,
  `node_modules/.bin/tsc -b --noEmit`, `node_modules/.bin/oxlint --deny-warnings`,
  `node_modules/.bin/oxfmt --check`.
- `rg -n 'soloSnapshotAtom' web/src` and `rg -n 'person\?\.id' web/src/plan/chat/room-projection.ts
  web/src/plan/chat/room-permission.tsx web/src/plan/chat/room-controls.tsx` print nothing.

## Done

The focused runs pass. Your report lists files changed, each design choice the brief left open
and what you chose, every test whose assertion changed, the labels W1's journey must press if
any differ from `common.md`, and anything in the tree that contradicted this brief.
