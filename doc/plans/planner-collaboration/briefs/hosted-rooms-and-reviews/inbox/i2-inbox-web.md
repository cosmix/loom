# inbox I2: the Inbox control, the pill and per-person changed since

Read `doc/plans/planner-collaboration/briefs/hosted-rooms-and-reviews/common.md` first, then the
I1 brief's "Pinned shapes" (`inbox/i1-inbox-server.md`), then
`doc/product/planner-collaboration/section_08.md` whole. Knowledge:
`architecture/planner-web-shell.md` (Header and dock; Changed since and seen text; Home and
kickoff). Load `loom-typescript`, `loom-react`, `loom-accessibility`.

You own `web/src/plan/inbox/**`, `web/src/plan/header/{header.tsx, overflow.tsx, activity.tsx}`,
`web/src/plan/shell.tsx`, `web/src/plan/home/feature-card.tsx`,
`web/src/plan/review/{changed-since.tsx, changed-since-data.ts, changes-page.tsx}`,
`web/src/plan/api/schema-inbox.ts`, `web/src/plan/api/schema.ts` and `web/src/plan/api/socket.ts`.

Hosted only: solo shows no Inbox control and keeps today's per-browser changed since
(`checkpoint.ts`, `seen-text.ts` unchanged). The frozen contracts in `header/*.contracts.test.tsx`
and the changed-since tests pass unedited. CONTRIBUTING.md and CLAUDE.md (400-line files) bind.

## What to build

1. **zod** (`schema-inbox.ts`) from I1's shapes; the `inbox` arm in `schema.ts` and `socket.ts`.
2. **State** (`inbox/state.ts`): `inboxSummaryAtom` from pushed `Summary` messages and the initial
   `GET /api/inbox`; items fetched when the popover opens.
3. **`<InboxControl>`** (`inbox/inbox-control.tsx`, mounted in `header.tsx`, wiring check; in
   `overflow.tsx` at narrow widths): accessible name "Inbox, N unread" or "Inbox"; the number when
   N > 0; count changes announced in a polite live region; `document.title` prefixed `(N) ` from
   `shell.tsx`.
4. **Popover** (`inbox/inbox-popover.tsx`): a **Waiting on you** group first, oldest first, with
   closed states ("Answered", "Withdrawn", "Answered by <name>", "Turn stopped by <name>", "Turn
   ended"); then items newest first with glyph and word, actor, feature, place, excerpt as text,
   time; filters (All, Unread, per feature, and per kind: Mentions, Replies, Reviews, Roles and
   levels, Prompts, grouping `ItemKind` values; a feature filter and a kind filter combine, and
   level change items show only under All features); each item a link that opens its place and marks it
   read; **Mark all read**; Mark unread per item. Fully keyboard usable. A role change item
   ("Role: editor on <feature>") opens the feature; a level change item has no feature
   (`feature: null`), shows "Planner" in the feature slot and opens plan 1's People dialog
   (`members/people-dialog.tsx`, the person menu's People item) through `Place::People`.
5. **Home cards**: "N for you" from `per_feature` (wiring check `for you` in `feature-card.tsx`).
6. **Your turn pill**: `activity.tsx` shows "your turn" when a waiting prompt item is for this
   person.
7. **Changed since, hosted**: `changed-since-data.ts` reads `GET /api/seen?feature=` instead of the
   browser checkpoint and opens each diff with plan 2's compare route
   (`/api/history/compare?path=&from=<last seen>&to=current`); opening a document's diff posts `/api/seen`; **Mark all seen** posts
   `/api/seen/all`.

## Tests

The stage's main agent writes `inbox/inbox.contracts.test.tsx`. Add tests for: the waiting group's
order and closed states, filters (per feature, per kind, and both combined), item link and mark-read, excerpts as text (a `<b>` in an excerpt
shows as text), Home card counts, the pill, hosted changed since calling the routes, and solo
unchanged.

## Done when

`cd web && node_modules/.bin/vitest run src/plan/inbox src/plan/header src/plan/home src/plan/review
src/plan/api src/plan/shell.test.tsx`, `tsc -b --noEmit`, `oxlint --deny-warnings` and `oxfmt
--check` pass.
