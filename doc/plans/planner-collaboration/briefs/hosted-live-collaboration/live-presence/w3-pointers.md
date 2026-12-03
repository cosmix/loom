# live-presence W3: pointers anchored to text, cursors

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md`,
`doc/product/planner-collaboration/section_03.md` ("Live pointers in reading views", "Cursors
and selections in the editor", "Accessibility") and the knowledge section
`architecture/planner-web-shell.md#diff-view` first. You own only the files listed for W3.

## Grounding

- The Markdown renderer works on mdast with source positions: `web/src/plan/markdown/inline.tsx`
  already uses text-node offsets for word marks; `markdown/render.tsx` renders blocks.
- Concept mode renders summary sentences with ids (`[data-sentence-id]`) and source passages
  (`concept/passage.tsx`); diffs render blocks in `diff/rendered-diff.tsx`.

## What to build

- `markdown/inline.tsx`: every rendered text run carries `data-src="<start>"` (the mdast text
  node's `position.start.offset`) so a DOM point maps to a source offset; no visual change.
- `live/source-map.ts`: `offsetAt(node: Node, offset: number): number | null` (walk up to the
  nearest `[data-src]`, add the character offset within it, accounting for entity and escape
  differences by searching the node text in the source slice) and `pointAt(root, sourceOffset)`
  (the inverse). Concept sentences anchor by sentence id plus character offset.
- `live/pointer-frames.ts`: encode and decode the pointer record of W1's brief (varints), the
  anchor table registration, and a sender limited to one frame per 125 ms per pointer (at least 8
  a second while moving), nothing while still.
- `live/pointers.tsx`: an overlay per reading view (concept column, file-mode rendered document,
  rendered diff) drawing others' pointers as arrows in their colour with a name label that
  fades after 3 s of stillness, hiding after 30 s; selection tints; glide between updates with
  vnkt-style interpolation (`requestAnimationFrame`, about 100 ms ease), jump under
  `prefers-reduced-motion`; edge markers with name and direction when the target is off screen
  or inside a folded concept sentence (then shown on the nearest open sentence), click scrolls
  there; `aria-hidden` on all of it; honours `showOthersPointers`.
- `live/cursors.ts`: the CodeMirror theme for `y-codemirror.next`'s remote carets and selection
  tints in identity colours, name flag shown while moving or typing and faded after 3 s, a caret
  next to a hidden Live preview marker drawn at the nearest drawn character; a person reading the
  rendered view of a document others edit sees their cursors as pointers (map the awareness
  cursor's relative position to a source offset and feed `pointers.tsx`).
- `diff/rendered-diff.tsx`: mount the pointer overlay with anchor kind diff side.

## Tests

`source-map.test.ts` (round trip on headings, emphasis, links, code, tables, a CRLF document),
`pointers.test.tsx` (fade timers with fake timers, edge marker direction, toggle hides others,
reduced motion jumps). Contract tests in `web/src/plan/live/presence.contracts.test.tsx` exist
before you start; never edit them.

## Done when

`cd web && node_modules/.bin/vitest run src/plan/live src/plan/markdown src/plan/diff` passes
and `tsc -b --noEmit` is clean.
