# live-documents W4: editor binding and live rendered views

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md` ("Web
interfaces"), section 04's "Nobody holds a document" and "What everyone sees"
(`doc/product/planner-collaboration/section_04.md`) and the knowledge section
`architecture/planner-web-shell.md#file-mode-editor` first. You own only the files listed for
W4. W3 builds `openLiveDoc` in parallel; code against `LiveDocHandle` as pinned.

## Grounding

- `web/src/plan/editor/codemirror.ts`: `baseExtensions(label)` loads `history()` and
  `historyKeymap` (lines 160-172); `modeCompartment` switches Live preview and Source without a
  rebuild; `changeListener` reports `sliceDoc()`.
- `web/src/plan/editor/source-editor.tsx`, `edit-mode.tsx`, `edit-session.ts`, `save-flow.ts`:
  the solo edit flow with Save, drafts and the hash check. Solo keeps all of it unchanged.
- Rendered views: `web/src/plan/files/reading-column.tsx` renders `<Markdown` from the fetched
  document text; `web/src/plan/concept/passage.tsx` renders source passages in concept mode.

## What to build

- `live/editor-binding.ts`: `liveBinding(handle: LiveDocHandle): Extension` returning
  `yCollab(handle.ytext, handle.awareness, { undoManager })` from `y-codemirror.next` with a
  `Y.UndoManager` tracking only `ORIGIN_LOCAL`, plus `keymap.of(yUndoManagerKeymap)`.
- `codemirror.ts`: a `live?: LiveDocHandle` option; with it, `baseExtensions` omits `history()`
  and `historyKeymap` and adds `liveBinding(live)`. Without it, nothing changes.
- `source-editor.tsx` / `edit-mode.tsx`: in hosted mode open the live document for the path and
  pass it; no Save button, no draft writer, no leave guard for unsaved text (the status line
  comes in live-writing); the editor starts with the live text after `synced`. Each person keeps
  their own mode choice (unchanged store key).
- `live/keep-place.ts`: `keepPlace(scroller: HTMLElement, handle: LiveDocHandle): () => void`:
  before each remote update records the first visible block's source offset as a
  `Y.RelativePosition` and its pixel offset from the scroller top; after re-render resolves the
  position, finds the block whose `data-src-start` covers it, and restores the pixel offset.
  (`data-src-start` on block elements: add it in `reading-column.tsx` from the mdast node
  positions only if the Markdown renderer does not already expose them; live-presence adds
  run-level attributes in `markdown/inline.tsx`.)
- `reading-column.tsx` and `concept/passage.tsx`: in hosted mode the rendered text comes from
  the live document's `ytext` (open on mount, close on unmount) and re-renders on change, with
  `keepPlace`. Solo unchanged.
- `live/role-drop.tsx`: on `LiveMessage::RoleChanged` to a role below editor for this feature,
  leave editing mode for the rendered view and show "Your role in this feature changed to
  <role>" as a polite live region notice.

## Tests

`editor-binding.test.ts` (history omitted for live, kept for solo), `keep-place.test.ts`
(position math over fake blocks; jsdom has no layout, so stub `getBoundingClientRect`), and
additions to existing editor tests only where hosted mode needs them. Contract tests in
`web/src/plan/live/live.contracts.test.ts` exist before you start; never edit them.

## Done when

`cd web && node_modules/.bin/vitest run src/plan/live src/plan/editor src/plan/files
src/plan/concept` passes and `tsc -b --noEmit` is clean. Report hosted-mode detection used.
