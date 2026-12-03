# comments-reviews W3: reviews, settling and Commit changes in the browser

Read `doc/plans/planner-collaboration/briefs/hosted-rooms-and-reviews/common.md` first, then the
A1 brief's "Pinned shapes" (`comments-reviews/a1-reviews-server.md`), then
`doc/product/planner-collaboration/section_06.md` (Reviews and approvals, Settling) and section
09's Commits. Load `loom-typescript`, `loom-react`, `loom-accessibility`.

You own `web/src/plan/reviews/**`, `web/src/plan/api/schema-reviews.ts`,
`web/src/plan/files/doc-heading-view.tsx`, `web/src/plan/trace/{settle-control.tsx,
settle-confirm.tsx, settle-flow.ts}`, `web/src/plan/history/timeline.tsx` (plan 2's component) and
`web/src/plan/feature/feature-layout.tsx`. W2 adds the `reviews` arm to `api/schema.ts` and
`socket.ts`, importing your `reviewsMessageSchema`; export it first so W2 is not blocked. Mount
W2's `CommentCount` beside your summary in the document header.

Hosted only; solo settle, its dialog and the run dialog's commit are unchanged and their tests pass
unedited. CONTRIBUTING.md and CLAUDE.md (400-line files) bind.

## What to build

1. **zod** (`schema-reviews.ts`): `ReviewsMessage`, `ReviewPanelView`, `ReviewerView`,
   `SettledView`, `SettleSnapshotView` and the settle preview answer, from A1's shapes.
2. **`<ReviewSummary>`** (`reviews/review-summary.tsx`, mounted in `doc-heading-view.tsx`, wiring
   check): "1 of 3 approved · 1 stale" as a button opening the panel; nothing when no reviewer.
3. **Review panel**: each reviewer's state; "Approved on version", "See what changed" (plan 2's
   compare route `from=<version>` to current) for stale approvals; a withdrawn row reads
   "withdrawn" or, with `withdrawn_reason` `cannot_comment`, "withdrawn: can no longer comment";
   **Request review** for owners with a picker fed by `GET /api/reviews/candidates` that shows
   viewers greyed with their role and lets only commenters and above be picked (section 06), and
   a note; **Withdraw**; **Approve** and **Request
   changes** for the signed-in reviewer (Request changes opens a document thread through W2's API
   first and sends its id).
4. **Hosted settle dialog**: owners only; fetches `settle-preview` (wiring check `settle-preview`)
   and lists reviewers, stale approvals, open threads and warnings before **Mark settled**;
   "Settled by <name>" in the header after it.
5. **Timeline**: for a settle version, fetch `/api/reviews/snapshot?version=` (wiring check
   `/api/reviews/snapshot`) and show who approved, who was stale and the open thread count.
6. **Commit changes** (`feature-layout.tsx`): owners (`CommitChanges`; section 02) see
   **Commit changes**, a dialog listing the feature's changed documents with a message box, posting
   `POST /api/feature/commit?feature=` and streaming its output like today's run commit dialog.

## Tests

The stage's main agent writes `reviews/reviews.contracts.test.tsx`. Add tests for: the panel per
role, the picker greying viewers, the "withdrawn: can no longer comment" row, See what changed's link, the settle dialog hidden from editors,
the timeline snapshot, Commit changes hidden from editors and commenters, nothing in solo.

## Done when

`cd web && node_modules/.bin/vitest run src/plan/reviews src/plan/trace src/plan/history
src/plan/feature src/plan/files src/plan/api`, `tsc -b --noEmit`, `oxlint --deny-warnings` and
`oxfmt --check` pass.
