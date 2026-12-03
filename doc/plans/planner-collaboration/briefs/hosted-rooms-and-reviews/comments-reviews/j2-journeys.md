# comments-reviews J2: comment, suggestion, review and settle journeys

Read `doc/plans/planner-collaboration/briefs/hosted-rooms-and-reviews/common.md` first, then plan
1's harness (`scripts/hosted-journeys.sh`, `web/scripts/hosted/harness.mjs` and one existing
`web/scripts/hosted/journey-*.mjs`), then section 06. Every `interface-drift:` memory wins. Load
`loom-e2e-testing`.

You own `web/scripts/hosted/journey-comments.mjs` and `web/scripts/hosted/journey-reviews.mjs`,
each `export default async function (h)` in the harness's form. No process outlives a run.

## Journeys

Set roles with `h.grant(feature, personId, role)` and `config: { superowners: "<owner id>" }`;
the superowner grants the feature's owner role first. A person with no grant is a viewer.

1. **`journey-comments.mjs`**: an owner, an editor and a commenter in one feature. The commenter
   comments on a passage; the editor sees the underline and the thread; the editor inserts a
   paragraph above and edits a word inside the passage, and the thread stays on its passage; the
   commenter suggests a replacement; the commenter has no Accept; the editor changes the passage,
   then Accepts and sees "This passage changed", confirms, and the text holds the suggestion; the
   history credits the commenter; the editor deletes the passage and the thread shows "passage
   removed"; resolve, then a commenter reply that leaves it resolved; a thread from a summary
   sentence appears on its source passage.
2. **`journey-reviews.mjs`**: the owner requests reviews from the editor and the commenter; both
   approve; the editor changes the document; the summary reads "1 of 2 approved · 1 stale"; See
   what changed opens the compare view; the editor cannot Mark settled; the owner settles; the
   settle commit's author is the owner and its committer the harness repository's identity
   (`git log -1 --format='%an|%cn'` in `h.repo`); the timeline's settle row shows the snapshot;
   Commit changes by the editor is refused (section 02: owners only); the owner's Commit changes
   commits a second document with the owner as author. The owner requests the commenter's review of a
   second document, then lowers the commenter to viewer: the commenter's row in that document's
   review panel reads "withdrawn: can no longer comment" within 5 seconds.

## Running here

The stage sandbox refuses loopback binds and the browser. Check both files with `node --check`,
then try `scripts/hosted-journeys.sh --only journey-comments loom/target/debug/loom <scratch>` once
and report the exact error if refused.

## Done when

`node --check` passes for both, `oxlint` and `oxfmt --check` pass for your files.
