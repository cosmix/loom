# comments-reviews W2: threads in the reading views, the editor and summaries

Read `doc/plans/planner-collaboration/briefs/hosted-rooms-and-reviews/common.md` first, then the
C1 brief's "Pinned shapes" (`comments-reviews/c1-comments-server.md`), then
`doc/product/planner-collaboration/section_06.md` whole (Comments, Suggested edits, Comments on
summaries): its wording and layouts are the acceptance. Knowledge:
`architecture/planner-web-shell.md` (Reading column; File-mode editor). Load `loom-typescript`,
`loom-react`, `loom-accessibility`.

You own `web/src/plan/comments/**`, `web/src/plan/files/{reading-column.tsx, file-mode.tsx,
tree-entry-signals.tsx}`, `web/src/plan/editor/{codemirror.ts, comment-marks.ts}`,
`web/src/plan/concept/**`, `web/src/plan/attachments/**`, `web/src/plan/api/schema-comments.ts`,
`web/src/plan/api/schema.ts` and `web/src/plan/api/socket.ts`. W3 owns
`api/schema-reviews.ts` and exports `reviewsMessageSchema`; you add both message arms
(`comments`, `reviews`) to `schema.ts` and `socket.ts`, importing W3's schema (if W3's file is not
there yet, code against the A1 brief's shapes and report it). Export `CommentCount` from
`comments/` for W3's document header.

Every element here renders only in hosted mode (plan 1's hosted flag); solo reading views and the
editor are unchanged and their tests pass unedited. Comment bodies render with the chat's Markdown
renderer, never raw HTML; quotes and excerpts render as text. CONTRIBUTING.md (`bun run check`, no
new packages) and CLAUDE.md (400-line files) bind.

## Before coding

Read `reading-column.tsx`, `file-mode.tsx`, `editor/codemirror.ts` and `edit-body.tsx`,
`tree-entry-signals.tsx`, `concept/sentence.tsx` and the overview components,
`attachments/add-to-chat.tsx` and `attachments/atoms.ts`, and how the chat renders Markdown.

## What to build

1. **zod** (`schema-comments.ts`): `ThreadView`, `CommentView`, `SuggestionView`, `DocCount` and
   `CommentsMessage` from C1's pinned shapes; parse `/api/comments` answers with them.
2. **State** (`comments/state.ts`): threads per document and counts per feature from the GET and
   the pushed `Thread`, `ThreadGone` and `Counts` messages.
3. **`<CommentMargin>`** (wiring check, mounted by `reading-column.tsx` and `file-mode.tsx`):
   threads beside their passage at 900px and wider; below 900px a sheet opened from the underline
   or a count button. Each thread: quote, comments with author and time, Reply, Edit/Delete for
   own comments, Resolve/Reopen per role, "passage removed" and "document removed" states.
4. **Underlines**: in reading views by wrapping the anchored range; in the editor through
   `comment-marks.ts`, a CodeMirror decoration set rebuilt from thread ranges and mapped through
   local transactions until the next push.
5. **Starting a thread**: select text, **Comment**; document-level from the header; commenters
   and above, per section 02. In the comment and reply boxes `@` opens a mention list of everyone
   who has signed in (plan 1's `GET /api/people?q=`, section 08), viewers included.
6. **Suggestions**: an editor's or commenter's reply may carry a replacement; the thread shows a
   word diff (reuse today's diff helper in `chat/line-diff.ts` or the files diff view, whichever
   renders words), **Accept** and **Reject** for editors and owners only; a `confirm` answer opens
   "This passage changed" with now and then texts; an `invalid` answer offers "Save with errors".
7. **Panels and counts**: a comments panel per document (open and resolved), a feature-wide one;
   open counts in the tree (`tree-entry-signals.tsx`); `CommentCount` for W3's header.
8. **Summaries** (`concept/**`): `<SentenceThreads>` (wiring check) marks each sentence with its
   thread count and opens them; overviews show summed counts; a "Not in the summary" group lists
   threads of that summary no sentence cites; starting a thread from a sentence anchors on its
   cited passage, with a picker when it cites several.
9. **Add to chat**: a thread's **Add to chat** puts its passage and the thread's comments in the
   passage attachment (`thread` entries).

## Tests

The stage's main agent writes no comment contract on the web side; write
`comments/*.test.tsx` for: the margin vs sheet at 899 and 900px, Accept hidden from commenters,
the confirm dialog's texts, "passage removed", sentence counts, "Not in the summary", Add to chat
carrying the thread, and nothing rendered in solo.

## Done when

`cd web && node_modules/.bin/vitest run src/plan/comments src/plan/concept src/plan/files
src/plan/editor src/plan/attachments src/plan/api`, `tsc -b --noEmit`, `oxlint --deny-warnings`
and `oxfmt --check` pass.
