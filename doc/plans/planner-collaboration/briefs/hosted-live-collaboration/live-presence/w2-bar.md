# live-presence W2: presence bar, tree avatars, follow

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md`,
`doc/product/planner-collaboration/section_03.md` ("The presence bar", "Identity colours",
"Following another person", "Accessibility") and `web/src/plan/ui/DESIGN.md` first. You own
only the files listed for W2. W1 builds the server side; consume its `PresenceList`,
`Following` and pointer/view frames as its brief names them.

## Grounding

- Solo presence today: `web/src/plan/header/presence.tsx` (connected browsers list). It stays
  for solo mode, untouched; hosted mode renders the new bar instead from `header/header.tsx`.
- aurora-ui: the palette helper and avatar menu under `web/src/aurora-ui/` (find them with
  `rg -l "palette|Avatar" web/src/aurora-ui`); use them rather than new primitives.
- Tree entries: `web/src/plan/files/tree-entry-extras.tsx`.

## What to build

- `live/palette.ts`: `PALETTE` (at least 12 entries in W1's order, index 0 Claude's orange),
  each `{ light, dark }` OKLCH values readable on both themes at 3:1 for rings and pointers, and
  chosen apart for the common colour-blindness forms (state the check in a comment);
  `colourOf(index, theme)`. `palette.test.ts` checks count, order and contrast against the theme
  background tokens.
- `live/presence-atoms.ts`: atoms for the feature's presence list, my slot, followers, the two
  toggles (`showOthersPointers`, `shareMyPointer`, remembered per browser through the existing
  `projectPref`/safe storage helpers), `personColour(feature, personId): string` (the colour from
  the presence list, else the hashed palette entry; plan 3's avatars call it), and the
  `PresenceCommand` sender (location on route change
  and input, hidden on `visibilitychange`).
- `live/presence-bar.tsx` + `presence.css`: section 03's bar: own avatar first then arrival
  order, picture or initials on the identity colour with a ring, away dimmed with "away since
  HH:MM", 8 avatars then "+N" opening the full list, hover and focus card (name, role, location
  in the planner's words, editing), avatar menu with Go to and Follow, "N following" beside the
  own avatar with names on hover, the two toggles. A `role="list"` whose items announce name,
  role, location and away; joins and leaves not announced.
- `live/tree-avatars.tsx` + one line in `tree-entry-extras.tsx`: up to 3 small avatars and "+N"
  beside a document someone present is on.
- `live/follow.tsx`: Follow sends `PresenceCommand::Follow`; the follower's view applies the
  followed person's view records (route, mode, chat, scroll anchor as a source offset, concept
  open and folded sentences) and shows a banner "Following <name>" framed in the follower's
  colour with Stop; Stop, Escape, a scroll, a click into the text, typing or opening another
  place ends it; a follower who may edit sees the editor read-only with the followed cursor
  centred. Publishes this tab's own view records only while someone follows it.
- `header/header.tsx`: render `PresenceBar` in hosted mode where the solo presence list sits.
- Roles dialog presence (plan 1 Decision 27): plan 1's `web/src/plan/members/presence.ts`
  exports `presentPeopleAtom` (a writable jotai atom of `ReadonlySet<string>`), and its
  `members/roles-dialog.tsx` shows "Here now" on each row whose `person.id` the set holds. In
  `presence-atoms.ts`, write that atom from the current feature's `PresenceList` on every list
  that arrives: the person ids of its entries, Claude's entry excluded, away people included
  (they are still present). The server keeps a person listed through the 30-second grace, so the
  mark stays through a reload and goes with the next list after the grace. Leaving the feature
  sets it to the empty set. A `PresenceList` for another feature never writes it. Keep
  `presence.ts`'s export and type unchanged; read `roles-dialog.tsx` and never edit it.

## Tests

`presence-bar.test.tsx` (ordering, +N, away, accessible names, keyboard reach of Go to, Follow
and Stop, `presentPeopleAtom` written from each list and cleared on leaving), `follow.test.tsx` (each stop rule; chain front comes from the server). Existing header
and tree tests change only by additions.

## Done when

`cd web && node_modules/.bin/vitest run src/plan/live src/plan/header src/plan/files src/plan/members` passes and
`tsc -b --noEmit` is clean.
