# live-writing W3: status line, Ctrl-S, offline store, notices

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md`, the plan's D3
and `doc/product/planner-collaboration/section_04.md` ("Writing to disk", "Plan files while
co-editing", "Disconnecting and reconnecting") first. You own only the files listed for W3.
Server messages come from W1 and W2 (`WritingMessage { Status, Notice, Flash, Moved }`,
`WritingCommand { WriteNow }`, `POST /api/live/return`).

## What to build

- `live/status.tsx`: the toolbar status in hosted mode, one of "Saved", "Saving…", "Offline —
  edits kept in this browser", "Can't write to disk" with the reason in its description; driven
  by the handle's `status` atom (server status frames plus the socket's connection phase); a
  polite live region announcing changes between saved and the two problem states only. Mounted
  from `editor/edit-toolbar-controls.tsx` in place of the Save button in hosted mode.
- Ctrl-S / Cmd-S in hosted mode sends `WriteNow` for the channel instead of the solo save.
- `live/offline-store.ts`: per document `{ base, mine, incarnation, savedAt }` in IndexedDB
  (database `loom-plan-live`, store keyed by project key and path), written on every local
  change while the handle is not confirmed synced (debounced 300 ms), `base` updated whenever the
  tab has no unacknowledged local update; `take(path)` reads and deletes. Wrap every IndexedDB
  call in try/catch; when storage is blocked, keep the texts in memory and show the status with
  "(not kept across reloads)". Export an in-memory store for tests.
- `live/offline-return.ts`: `returnPlan(base, mine, theirs)` (a TypeScript three-way merge with
  the same rule as the server's `merge3`, used to preview and for the contract) and
  `returnOffline(path)`: on an incarnation change or a reload with a stored entry, POST
  `/api/live/return` with `{ path, base, mine }`, then reopen; register it with the provider's
  `setIncarnationChangeHandler`. A failed POST keeps the entry and retries on the next connect.
- `live/notices.tsx`: passage notices ("Claude changed this passage while you were editing",
  "Others changed this passage while you were offline", "This file was removed outside the
  editor") anchored to the range with a Compare link (to the comparison route live-versions
  adds; build the link from its documented query) and a dismiss; the 3-second flash of Claude's
  changed passages in Claude's orange, without animation under reduced motion.
- `editor/validation-panel.tsx`: in hosted mode the document header shows "This plan has
  validation errors" with the count while any remain; no "Save with errors" prompt for typing or
  automatic writes.

- `Moved { channel, to }`: re-key the open handle to the new path and update the route if this
  tab is showing the document.

## Tests

`status.test.tsx`, `offline-store.test.ts`, `offline-return.test.ts`, `notices.test.tsx`; solo
editor tests unchanged. Contract tests in `web/src/plan/live/writing.contracts.test.ts` exist;
never edit them.

## Done when

`cd web && node_modules/.bin/vitest run src/plan/live src/plan/editor` passes and
`tsc -b --noEmit` is clean.
