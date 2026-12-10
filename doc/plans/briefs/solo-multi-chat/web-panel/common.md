# web-panel: shared context and design brief

Where this brief and the plan differ, the plan is right.

Every worker of the stage reads this file first. The plan's Decisions are in
`doc/plans/PLAN-solo-multi-chat.md` (`IN_PROGRESS-PLAN-solo-multi-chat.md` once the run has
started).

## What the stage delivers

On a solo planner the chat panel of a feature is the four-view panel a hosted planner has (the
feature's chat list, a chat, a new chat, a session that is no room), without the people. The
server already speaks the room protocol in solo: the `solo-rooms` stage merged before this one.

## What the server does in solo now

- A feature's chats are rooms: `chat` commands `list`, `open`, `close`, `post`, `withdraw`,
  `reclaim`, `permission`, `interrupt`, `end` with `chat: <room id>`, and `ChatFrame::Room`
  frames, exactly as hosted.
- A session that is no room (a kickoff, a standalone plan's chat, a chat started off a feature,
  a pressure run's steps) arrives as `session` and `session_snapshot` frames. Its commands name
  it: `send` and `confirm_kickoff` carry `session: <session id>` (a kickoff's own session);
  `withdraw`, `permission`, `allow_session_fetches`, `allow_fetch_host`, `ask_fetches_again`,
  `interrupt` and `end` carry `session: <session id>` and no `chat`. For a room, the same
  controls carry `chat: <room id>` and no `session`; the two fetch commands name the chat or
  session whose prompt drew them. `set_aside_kickoff` routes by its own `session`.
- A solo planner runs one session that is no room at a time: while one is live, the server
  refuses a `start`, a kickoff continue and a kickoff start with `A chat outside a feature is
  already open. End it first.` A feature's chats are not blocked by it.
- A changed file of "What a turn changed" carries `shared: true` when another chat's turn
  overlapped the turn that changed it; the server refuses its Restore with `Another chat's turn
  ran while this file changed. Restore is not available for it.`
- The server sends no `snapshot` and no `delta` frame.
- A post that succeeds is answered by a room frame with `room == "accepted"` and the post's
  `client_id`, never by a `result` frame. A refusal and every other command is answered by a
  `result` frame.
- A new chat's post keeps `chat: null`, as `room-send.ts` sends it and the hosted tests pin.
- A `send` to a session that is no room, and a `send` that names a room's session
  (`Use the room's composer.`), are the server's rules; the panel sends a `send` only for a
  session that is no room.
- Every message of a solo room is for Claude; the server stores no mentions.
- A solo browser has no person: `youAtom.person` is null. Every stored message has the author
  id `local`.
- The authoring holder decides who writes: the holder's browser posts, withdraws, stops, ends
  and answers prompts in every chat; any other browser reads every chat live. The first message
  of a free planner takes authoring. `canAuthorAtom` and `authorBlockReasonAtom`
  (`web/src/plan/state/atoms.ts`) already answer this for solo.
- While a pressure run is live the server refuses a message for Claude with
  `A pressure run is in progress.`

## Design brief (quote this section verbatim into every worker and reviewer prompt)

Design language to keep: `web/src/plan/ui/DESIGN.md` and the tokens of
`web/src/plan/ui/design.css`. The stage sets no new direction and adds no component: the solo
panel is the hosted panel's components with people surfaces absent and words that fit one author.

One atom says who a chat's messages are for, and every difference between the modes reads it:

```ts
// web/src/plan/chat/room-audience.ts
/** "people": a hosted chat, read by everyone on the feature. "claude": a solo chat. */
export const roomAudienceAtom: Atom<"people" | "claude">;
```

`readerIdAtom` in the same file is the only other new mode value (see "The reader" below). No
component takes a `hosted` or `solo` prop and no component is forked. A component that draws
people reads the audience and draws nothing for `claude`.

Absent in solo (`claude` audience): the people stack and "who is here", typing lines, the
mention list and `@name` completion, mention notices, the `@` count on the Chat button and on
the Chats button, the started-by name and avatar on a list row, author names and avatars on
messages, "Everyone on this feature can read it", "Everyone in this chat can open the files you
attach", follow and Go to entries that name a person. Also absent: `Started by` and `Ended by`
(`chat-list-row.tsx`, `room-head.tsx`), `replying to` and `Stopped by` (`room-transcript.tsx`),
and `<name> asked`, `Allowed by <name>` and `Waiting for <name> to decide`
(`room-permission.tsx`).

Words in solo:

| Place | Hosted (unchanged) | Solo |
| --- | --- | --- |
| Composer placeholder | `Message everyone here. @claude asks Claude, @name mentions a person`, or `Message Claude. @name writes to a person instead` while in conversation with Claude | `Message Claude` (the whole placeholder; the hosted one also starts with these words) |
| Send button | `Ask Claude` or `Send` | `Send` |
| Foot line under the box | as today | Send's block reason, else the keys |
| Stop button | `Stop for everyone` | `Stop` |
| New chat guide, point 1 | `Your first message starts the chat. Everyone on this feature can read it.` (the hosted guide is this one line) | `Your first message starts the chat.` |
| New chat guide, point 2 | none | `Every message goes to Claude.` |
| New chat guide, point 3 | none | `Your other chats on this feature keep running.` |
| List with no chat | `No chats yet` | `No chats yet` |

Views in solo:

- The default view (D11). `roomViewAtom` keeps its order: an opened chat, then the reader's own
  choice, then the `session` view when the screen has a session that is no room (live, or
  concluded in this tab), as on a hosted planner. Only the last step differs by audience: for
  `claude` it is `list` when the feature's list holds a chat whose state is not `ended`, `new`
  when the list has arrived and holds none (guide and box, so the first message needs no extra
  press), and `list` while no list frame has arrived, so the new chat never flashes before the
  list loads. Hosted keeps its rule.
- The reader. `room-audience.ts` also exports `readerIdAtom`: the person id on a hosted planner,
  `local` on a solo one. Every room component that compares an author or an asker with the
  reader reads it, so no component compares with `youAtom`'s person id. On a solo planner every
  browser sees a pending prompt; Allow, Deny, withdraw, edit and the returned-text refill are
  drawn when `canAuthorAtom` is true.
- Solo extras in the room views. The room views draw `SuggestionCards` and `ConfigBlockNotice`
  for the `claude` audience, since they replace `ComposerArea` on a feature screen.
- The pressure dialog says `Pauses your open chats while it runs; they stay listed.` when a chat
  of the feature is not ended, in place of the line that names one chat it ends.
- Names that stay. `snapshotAtom` stays exported from `chat/model.ts` and writable: a write
  seeds the session snapshot of the session it names and the read is the screen's session.
  `sendMessage`, `endChat`, `interruptChat` and `startChat` keep their signatures and take the
  session id from the session the panel shows. The 24 files that set `snapshotAtom` and the
  callers outside `chat/` then need no edit for these names.
- New chat never ends a feature's chat and never asks "End the current chat first?" there. On a
  screen whose panel shows a session that is no room, New chat keeps its flow: it asks
  (`confirmEndFirst`), ends the live session (`endCurrentChat`), then starts.
- An ended chat stays in the list under `Ended` and opens read-only, with New chat in the bar.
- A browser that does not hold authoring sees the list and every chat, with the composer's box
  disabled and `authorBlockReasonAtom`'s words as the reason (`<name> holds authoring`,
  `Read-only`, `loom plan is stopping`).
- The Chat button's `N decisions waiting` counts the prompts of the chat the panel shows plus
  one for every other chat of the feature whose row is in state `needs_answer`. The Chats button
  in the bar wears the count of other chats in `needs_answer`.
- One draft per chat (D11). Text, mentions and attachments are one draft, keyed by project and
  target (the feature and the chat, or the feature's new chat), kept in local storage under
  `loom-plan:<project key>:draft:<target key>` in both modes. The chips drawn are the open
  target's; a post takes its own target's attachments and clears only those; a handler that
  awaits before it fills a draft (`suggestion-cards.tsx` Attach, `attachments/add-to-chat.tsx`)
  reads its target before the await. The composer of a session that is no room keeps `draftAtom`
  and its key. A source attachment that carries a thread stays in memory only.
- The open-items pill. The new-chat view keeps `<ContextPrompts room={{ feature, chat: null }}
  />`; a press fills the new chat's draft and no other, and the pill shows while another chat of
  the feature works.
- A file two chats changed at once shows `Another chat's turn ran while this file changed.
  Restore is not available for it.` in place of its Restore button.
- A session that is no room keeps the session body the panel draws today (`SessionBody`,
  `EmptyChat` with "Let's spec!", the pressure feed).

Verify rendered output at the widths `loom-frontend-design` names, docked panel and sheet, in
both themes, on a solo planner and on a hosted one.

## Rules every worker keeps

- Hosted behaviour and hosted tests do not change. Every hosted test file passes untouched
  unless your brief names it.
- No fixture entry under `web/src/plan/api/fixtures` is removed or changed in this stage: Rust
  tests parse the same files. Entries are added.
- No room module enters the `plan.html` entry chunk. `web/scripts/bundle-rules.json` forbids
  `room-composer`, `room-transcript`, `room-controls` and `room-content` there: solo code reaches
  them through the lazy room chunk only (`room-chunk.tsx`). `web/scripts/bundle-check.mjs` runs
  in integration-verify's build.
- A test that renders through the lazy room chunk (`room-chunk.tsx`) awaits `findBy` and preloads
  the chunk in `beforeAll` (`doc/loom/knowledge/mistakes/planner-rooms-and-reviews.md`, "A Lazy
  Boundary Outran findBy Under Load").
- Code that names a chat across browsers names the room (`openChatIdAtom`, `selectRoomAtom`),
  never the bridge session.
- Files under 400 lines, functions under 50. `bun` and `bunx` only.
- Do not rebuild `web/dist`; integration-verify does.
- Record mistakes and decisions with `loom memory`. Never write `doc/loom/knowledge/`, never use
  auto-memory, never run `git add`, `git commit` or a `loom stage` command.

## Frozen contracts

The seven contracts of `web/src/plan/chat/solo-rooms.contracts.test.tsx` are frozen before you
start. Read the file; do not edit it. It mounts `ChatPanel` and reads the labels this file pins.
