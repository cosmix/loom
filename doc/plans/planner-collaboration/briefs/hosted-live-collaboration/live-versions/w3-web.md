# live-versions W3: History panel, history page, comparisons, restore

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md`,
`doc/product/planner-collaboration/section_07.md` in full, the knowledge section
`architecture/planner-web-shell.md#diff-view` and `web/src/plan/ui/DESIGN.md` first. You own
only the files listed for W3. The routes are W2's (listed in its brief); code against those
shapes and mirror them in zod inside `web/src/plan/history/api.ts` (the main agent adds the
schema arrays to `api/schema.ts`).

## What to build (`web/src/plan/history/`)

- `api.ts`: fetchers and zod schemas for the five routes.
- `timeline.tsx`: the History action's panel beside the reading column: versions newest first
  with time, kind, contributors (avatars in identity colours from `live/palette.ts`, Claude as
  "Claude" with the chat), added and removed line counts, settle marks; filters by kind and by
  person; 50 per page with more loaded on scroll; select one version (compare with the one
  before) or two; Compare with current; Restore for editors and owners.
- `history-page.tsx` (`HistoryPage`, routed in `router.tsx` as the feature's history page):
  every document's recent versions together, newest first, including removed documents.
- Comparisons open in the existing `diff/diff-view.tsx` with the two texts; `diff-view.tsx`
  takes an optional `passages` prop and marks each changed block with the identity colour of its
  passage's author, naming them on hover and tap (a tooltip and an accessible description).
  `diff/open-diff.ts`: in hosted mode, "What a turn changed" and "Changes since settled" open
  `/api/history/compare` (`from=turn:<key>`, `from=settled`), and "Changed while open" compares
  the version the reader last had on screen; solo mode keeps today's routes.
- `restore-dialog.tsx`: the confirmation naming who has the document open and any running turn
  (from restore-preview, refreshed while open), "Save with errors" for a plan with errors, a
  locked plan shown as not restorable; block revert from a comparison block's menu.

## Tests

`timeline.test.tsx` (paging, filters, kinds), `history-page.test.tsx` (removed documents
listed), `restore-dialog.test.tsx` (names, errors prompt, locked), `diff-view` attribution marks.
Existing diff tests change only by additions.

## Done when

`cd web && node_modules/.bin/vitest run src/plan/history src/plan/diff src/plan/router.test.tsx`
passes and `tsc -b --noEmit` is clean.
