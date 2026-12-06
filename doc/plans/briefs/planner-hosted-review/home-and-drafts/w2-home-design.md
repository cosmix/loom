# W2: Home page redesign (invitation, Unfinished, Standalone plans)

Read `doc/plans/briefs/planner-hosted-review/common.md` first (decision D3 and "Design direction").
Load `loom-frontend-design` before anything else, through
`Skill(skill="loom-skills", args="loom-frontend-design loom-react loom-typescript")`.

You run as opus at effort high: the operator asked for that tier for this piece.

## Files you own

- `web/src/plan/home/**` (components, CSS, tests), except the frozen contract files
  `web/src/plan/home/features.contracts.test.tsx`, `web/src/plan/home/drafts.contracts.test.tsx`
  and the new contract `web/src/plan/home/home-order.contracts.test.tsx`, which you must not edit.

You may read anything. Do not edit `web/src/plan/ui/DESIGN.md`, `web/src/plan/ui/doodle.*` or
anything under `web/src/plan/new/`.

## What the operator said

- "The 'unfinished' section on the home page looks horrible. It definitely shouldn't be ABOVE the
  start a conversation pane."
- "Beautify the 'start a conversation' pane on the home page. Beautify the 'standalone plans'
  section of the home page too."

## Where things are

- `home.tsx`: `LoadedHome` renders `.home__head`, `<DraftsShelf/>`, `<FeatureCards
  lead={<InvitationCard/>}/>` (the invitation is the first card of `ul.card-grid`, or
  `.card-grid__lead` with no features), then `<StandaloneShelf/>`. `InvitationCard` and
  `StartConversation` live in `home.tsx`; the invitation shows only when
  `serverInfoAtom.hosted.may_create` is not false and renders `DisabledReason` when `canAuthorAtom`
  is false.
- `drafts-shelf.tsx` / `.css`: the Unfinished section (rows link to `/new?session=<id>`; empty list
  renders nothing).
- `standalone-shelf.tsx`, `standalone-table.tsx`, `standalone-order.ts`, `state-filter.tsx`,
  `move-into-feature.tsx` and their CSS: the Standalone plans disclosure, sortable multi-select
  table, state filter, and move dialog.
- `feature-card.css`: feature cards with the six-step strip.

## Required outcome

1. Order: heading, the invitation band, Unfinished, feature cards, Standalone plans. The invitation
   is no longer a card in the grid; it is the page's lead band, composed with the doodle, a title, a
   one-line lead and the primary "Start a conversation" link (keep that accessible name: hosted
   journeys and `web/scripts/plan-journeys-chat.mjs:164` use it), plus the "Nothing is written until
   you say so." note. Keep the `may_create` and `canAuthorAtom` behaviour.
2. Unfinished: a compact, quiet list under the band. Each row: the draft's title (or "Untitled"),
   its first problem line, how long ago it changed, and its state (open / set aside), with the whole
   row the link. Keep the section's `h2` "Unfinished" and the existing ordering and title rules
   (`drafts.contracts.test.tsx`).
3. Standalone plans: a designed table: readable column widths, state shown as a tone chip, the
   multi-select and "Move to feature" bar sticky when rows are selected, an empty state, and
   responsive behaviour down to the skill's narrowest width. Keep the closed start and the count in
   the summary (`features.contracts.test.tsx`).
4. Every new style uses the tokens and scales of `design.css` and the theme tokens: no colour
   literals, no gradients.
5. Update `home.test.tsx` and the shelf tests for the new structure; never weaken an assertion
   about behaviour that still holds.

## Verify

```bash
cd web && node_modules/.bin/vitest run src/plan/home
cd web && node_modules/.bin/tsc -b --noEmit && node_modules/.bin/oxlint --deny-warnings && node_modules/.bin/oxfmt --check
```

Render the page (`scripts/plan-screens.sh` from the repository root, or the solo planner) at the
skill's widths in one light and one dark theme and check the result yourself. Record each design
decision with `loom memory decision`. Report what changed, screenshots' paths, and anything left.
