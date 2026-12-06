# W2: the room composer and talking to people in the chat panel

Read `doc/plans/briefs/planner-hosted-review/common.md` first (decisions D11, D12 and "Design
direction"). Load `loom-frontend-design`, `loom-react` and `loom-typescript` through
`Skill(skill="loom-skills", args="loom-frontend-design loom-react loom-typescript")` before
anything else.

You run on the fable model at effort medium: the operator pinned that tier for the chat input.

## Files you own

- `web/src/plan/chat/room-*.ts`, `web/src/plan/chat/room-*.tsx`, `web/src/plan/chat/room.css`
- `web/src/plan/chat/chips.tsx`, `web/src/plan/chat/chat-list.tsx`,
  `web/src/plan/chat/chat-surface.css`
- `web/src/plan/chat/composer-hooks.ts` (shared with the solo composer: solo behaviour must not
  change)
- their non-contract tests (`rooms-composer.test.tsx`, `rooms-panel.test.tsx`, `chips` and
  `file-intake` tests)
- `web/scripts/hosted/journey-rooms.mjs`, `web/scripts/hosted/journey-rooms-prompts.mjs`

Frozen, never edit: `web/src/plan/chat/rooms.contracts.test.tsx`, `web/src/plan/chat/chat.contracts.test.tsx`,
and the new `web/src/plan/chat/room-attach.contracts.test.tsx`. `panel-a11y` pins that `chat.css`
has no box-shadow, opacity or `--tone-`: new rules go in `chat-surface.css` or `room.css`.

## The server interface this stage's codex unit delivers (pinned)

A room post accepts `attachments` entries of either `{kind: "file", id, name}` (an id answered by
`POST /api/attachments`, uploaded by the poster) or the document shape it takes today.

## What the operator said

- "It's not clear how you can attach a document from the computer in the sidebar chat."
- "The input component in the chat sidebar is poor."
- "It's not clear how you can chat with someone in the anonymous hosted mode."

## Where things are

- `room-composer.tsx:106-169` `RoomComposerInput`: `.chat-composer-box` > attached chips
  (`PendingChips documentsOnly`) > `RoomMessageBox` (`:19-82`, textarea "Message", no placeholder,
  `MentionList`) and an actions row: `RoomAttachDocument` (a native `<select>` of project documents,
  capped at 8rem, no icon, renders nothing with no documents), a "to Claude" checkbox (default off),
  and an icon-only round Send. Hint: "Enter to send".
- `room-send.ts:60` filters out `kind === "file"`; `room-posts.ts:89` sends `attachments: []` on one
  path.
- The solo composer (`composer.tsx`) already has `useFileIntake()` (`composer-hooks.ts:298-340`:
  drop, paste, "Drop to attach" cover), `AttachDocument` (paperclip + `DocumentStarter`), and the
  upload limits of `web/src/plan/attachments/upload.ts` (10 MiB; png, jpeg, gif, webp, pdf, txt,
  md).
- `chat-list.tsx`: the collapsed "Chats" disclosure, "New chat", empty text "No chats yet" (`:138`).

## Required outcome

1. A composer that looks deliberate: a bordered field with a placeholder that says who reads the
   message ("Message everyone on this feature — @name to mention someone" when "to Claude" is off;
   "Ask Claude — everyone here sees the reply" when on), auto-grow as today, an actions row with an
   attach button (paperclip) opening a menu "Upload from your computer" (a file picker with the
   upload limits) and "Attach a project document" (a searchable list of project documents), the
   "to Claude" control as a clear toggle with visible state, and Send with a visible label. Keep the
   accessible names "Message", "Send" and "to Claude".
2. Drag and drop and paste of files on the room composer through `useFileIntake`, the same cover
   and limits as solo; file chips show in the attached row (drop `documentsOnly` for rooms);
   `room-send.ts` and `room-posts.ts` send file attachments.
3. Hint line: "Enter to send · Shift+Enter for a new line", plus a one-line note when files are
   attached that everyone in the chat can open them.
4. Chat list and empty panel (D12): say that chats here are shared with everyone on this feature,
   that a message reaches Claude only with "to Claude" on or `@claude`, and that `@name` brings a
   person in (it lands in their inbox); "Start a chat" as the action. Open the Chats disclosure when
   the feature has chats and none is open.
5. Update `journey-rooms*.mjs` only where a selector truly changes.

## Verify

```bash
cd web && node_modules/.bin/vitest run src/plan/chat src/plan/attachments
cd web && node_modules/.bin/tsc -b --noEmit && node_modules/.bin/oxlint --deny-warnings && node_modules/.bin/oxfmt --check
```

Render the chat panel (no chat, open chat, files attached, drag cover) at the skill's widths in a
light and a dark theme. Record design decisions with `loom memory decision`. Report what changed and
anything left.
