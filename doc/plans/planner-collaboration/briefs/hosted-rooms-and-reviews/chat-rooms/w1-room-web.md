# chat-rooms W1: the room in the chat panel

Read `doc/plans/planner-collaboration/briefs/hosted-rooms-and-reviews/common.md` (Wire section)
first, then `doc/product/planner-collaboration/section_05.md` whole: its layout, wording and states
are the acceptance. Knowledge: `architecture/planner-web-shell.md` (Chat home and the chat panel).
Load `loom-typescript`, `loom-react` and `loom-accessibility`.

You own `web/src/plan/chat/**`, `web/src/plan/api/schema-chat.ts` and
`web/src/plan/api/schema-chat.test.ts`. R1 owns the fixtures in
`web/src/plan/api/fixtures/chat-*.json`; mirror the new shapes from common.md and, once R1 has
added them, parse those fixtures in `schema-chat.test.ts`. Use plan 1's hosted flag and person atoms
and plan 2's `personColour(feature, personId)` (`web/src/plan/live/presence-atoms.ts`) for person
colours; read their
landed names first.

Solo is unchanged: every existing chat test passes unedited, and every room element renders only
when the hosted flag is set. CONTRIBUTING.md's web rules (`bun run check`, no new packages) and
CLAUDE.md's 400-line file limit apply.

## Before coding

Read `panel.tsx`, `panel-head.tsx`, `composer.tsx`, `queue-strip.tsx`, `permission-card.tsx`,
`stop-control.tsx`, `end-chat.tsx`, `start-chat.tsx`, `transcript.tsx` and `model.ts`, and
`chat.contracts.test.tsx` with `panel-test-kit.tsx` for how tests mount the panel.

## What to build

1. **zod.** `schema-chat.ts` gains the new `ChatCommand` variants and `RoomFrame` exactly as
   common.md pins them; unknown frames keep today's handling.
2. **Room state.** A jotai atom family keyed by chat id holding the `RoomSnapshot` and applying
   `RoomFrame`s; `Open { chat }` on showing a room and `Close` on leaving it or unmounting.
3. **`<ChatList>`** (wiring check) at the top of the panel in hosted mode: each feature chat with
   name, people avatars, state glyph and last message time; **New chat**; choosing one opens it.
   Starting a chat while one is running for the same plan asks the section 05 join-or-start
   question.
4. **Room head.** Chat name, people in the room, **End chat** for owners and editors (End needs
   `EndChat`), "Ended by <name>" when ended.
5. **Messages.** Each message shows its author's name and avatar; people messages and messages to
   Claude look different as section 05 shows; the commenter note
   `Only editors and owners can address Claude.` renders under that message.
6. **Composer.** A **to Claude** toggle (off by default) for editors and owners only; `@` opens a
   mention list of everyone who has signed in (plan 1's `GET /api/people?q=`, display name and
   email; section 08), with a `claude` entry for editors and owners only; Enter posts
   with a fresh `client_id`; no `Accepted` within 5 s marks the message "Not sent" with **Resend**,
   which reposts the same `client_id`.
7. **Queue.** Queued messages show their author; only the author sees **Withdraw** and **Edit**
   (Reclaim); "Waiting for Claude" when the bridge holds it for a turn slot.
8. **Prompts.** The asker sees Allow and Deny; others see "Waiting for <name> to decide"; when the
   asker has left, editors and owners see "<name> has left. You can answer." with the buttons;
   commenters and viewers see no buttons.
9. **Stop for everyone** while a turn works; after a stop, texts returned to this person refill the
   composer as today's `queue_returned` does.
10. **Typing line**: "Dana is typing", "Dana and Priya are typing", "Several people are typing".

## Tests

`web/src/plan/chat/rooms.contracts.test.tsx` is written by the stage's main agent; make it pass.
Add `rooms-*.test.tsx` for: the list, the join-or-start question, Not sent and Resend reusing the
client id, Withdraw only for the author, the typing line's three forms, End chat hidden for
commenters, and the room elements absent in solo. Accessible names on every control; the typing
line in a polite live region.

## Done when

`cd web && node_modules/.bin/vitest run src/plan/chat src/plan/api`, `tsc -b --noEmit`, `oxlint
--deny-warnings` and `oxfmt --check` pass. Report each component you added and where it mounts.
