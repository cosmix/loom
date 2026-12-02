# web / C4: chat phase readers, six fragment merges, the live-preview type import, the unused atom

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. All commands run from `web/`. No git, no `.loom/`, no `bun run build`, no network. Do not run `oxfmt`; keep lines under 100 characters and web production files under 360 lines after a merge. The tsconfig sets `erasableSyntaxOnly`: no constructor parameter properties, no enums.

## Goal

Chat components that need only the connection phase stop re-rendering on every streamed frame. Six tiny chat modules with one caller disappear into their caller. A type workaround in the editor's live preview becomes a real type import. The one atom nobody reads is deleted.

## Files owned

`web/src/plan/chat/**` (this includes its `.css` files). Three more files belong to this unit because no other unit owns them: `web/src/plan/editor/live-preview.ts`, `web/src/aurora-ui/shared/atoms/theme.ts`, `web/src/aurora-ui/README.md`.

## Read only

`web/src/plan/state/atoms.ts` and `web/src/plan/api/socket.ts`: another unit adds `export const connectionPhaseAtom = atom((get) => get(connectionAtom).phase)` to `@/plan/state/atoms` at the same time as you. Import it by that name and path. If `tsc` says the export is missing, check `rg -n connectionPhaseAtom src/plan/state/atoms.ts`: until the other unit finishes that is the expected state; never add the atom yourself, and run the tests that read the phase only after the export exists (see Proof). `connectionAtom` stays for the banner and for the many tests that `store.set(connectionAtom, ...)`; they keep working because the phase atom derives from it.

## Steps

1. Phase readers (each reads only `.phase`; `connectionAtom` is replaced by `connectionPhaseAtom`, and the `connectionAtom` import is removed where nothing else uses it):
   - `web/src/plan/chat/composer.tsx` line 74 in `useBlockReasons` (`connection.phase !== "open"` becomes `phase !== "open"`) and line 283 in the unconfirmed-sends list (same comparison).
   - `web/src/plan/chat/resend-control.tsx` line 140: `const online = useAtomValue(connectionPhaseAtom) === "open";`.
   - `web/src/plan/chat/model.ts` line 370, `web/src/plan/chat/commands.ts` line 127: `store.sub(connectionPhaseAtom, ...)` and `store.get(connectionPhaseAtom)`; the destructured `{ phase }` goes away.
   - `web/src/plan/chat/offer-flow.ts` lines 60 and 66: same replacement.
   - Leave `connection-banner.tsx` unchanged: `useConnectionDim` reads `lastMessageAt` on purpose. The literal `connectionPhaseAtom` must appear in `composer.tsx` and `resend-control.tsx` (the stage's wiring check searches `plan/chat/*.tsx`).
2. Six merges. Move code verbatim, add the imports the host lacks, delete the old file, repoint every importer (tests included, import line only):
   - Delete `footer-extras.tsx`: `TurnFooterExtras` returns `null`. Remove its import and the `<TurnFooterExtras turn={turn} />` line in `turn-footer.tsx`.
   - `empty-chat.tsx` into `panel.tsx` as a module-private `EmptyChat` (add `useId` to the `react` import on line 3); remove the import on line 17.
   - `command-chip.tsx` into `items.tsx` as an exported `CommandChip` (needs the `SquareSlash` import beside `CopyIcon`, `Untrusted`/`visibleControls` from `./visible-controls`, the `./command-menu.css` import, and the `CommandRef` type); remove `items.tsx` line 9; repoint `command-menu.test.tsx` line 12 to `./items`.
   - `offer-handlers.ts` into `offer-flow.ts` (`authoringKinds`, `OfferStart`, `registerAuthoringOffers`; imports `OfferKind` from `@/plan/api/schema` and `registerOfferAction` from `@/plan/offers/actions`). Repoint `panel.tsx` line 22 (fold it into the existing `./offer-flow` import on line 21) and the test imports in `offer-handlers.test.ts`, `review-feature.contracts.test.tsx`, `start-chat-end.test.tsx`, `start-chat.test.tsx`, `follow-ups.contracts.test.tsx`. Keep `offer-handlers.test.ts` where it is; only its import changes.
   - `spawn-tool.ts` into `tool-row.tsx` as an exported `isSpawnTool`; repoint `transcript.tsx` line 13.
   - `patch-view.tsx` into `tool-row.tsx` as an exported `PatchView` with its private `lineTone`; repoint `permission-card.tsx` line 11 and `tool-row.test.tsx` line 6. `tool-row.tsx` already imports `Untrusted` and `JSX`.
   - Two CSS comments name merged files: reword the comment at `command-menu.css` line 2 so `(command-chip.tsx)` reads `(items.tsx)`, and the comment at `chat-surface.css` line 228 so `(empty-chat.tsx)` reads `(panel.tsx)`.
3. `web/src/plan/editor/live-preview.ts`: delete the comment and three type aliases at lines 21-25 and add, with the other imports, `import type { SyntaxNode, SyntaxNodeRef as NodeRef, Tree } from "@lezer/common";`. No other line changes (`NodeRef` keeps its name in the file). `@lezer/common` is installed; the `package.json` entry is added by another unit. The file drops from 400 to about 396 lines.
4. `web/src/aurora-ui/shared/atoms/theme.ts`: delete the comment and the `export const colorSchemeAtom = themeAtom;` line (60-61). `rg -w colorSchemeAtom src` finds no other reference, tests included. In `web/src/aurora-ui/README.md` add the removal of the unused colour-scheme alias of `themeAtom` to its list of local changes. Do not write the identifier `colorSchemeAtom` anywhere under `web/src`: the stage's final check searches that tree for it, README included.

## Traps

- Do not merge these, each for a stated reason: `end-chat.tsx` (`polish.contracts.test.tsx` and `panel-header.test.tsx` call `vi.mock("./end-chat")`; a hook inside `start-chat.tsx` could no longer be mocked on its own), `run-header.tsx` (`vi.mock("./run-header")` in `polish.contracts.test.tsx`), `session-divider.tsx` (`transcript.tsx` is 389 lines, the merge would pass 400), `file-chip.tsx` and `chip-remove.tsx` (`chips.tsx` is 396 lines), `visible-controls.ts` (134 importers), `pressure/file-chip.tsx` (different props from `chat/file-chip.tsx`).
- `vi.mock` of a path that no longer exists silently stops mocking. After each merge run `rg -n 'vi.mock\(.*<old-name>' src` and `rg -n '<old-name>' src`; neither may find the deleted module.
- Moving a whole test file is a test-integrity event; you only change import lines inside tests.
- `store.sub(connectionPhaseAtom, ...)` fires on a phase change only. `commands.ts` and `model.ts` ran their loss handler on every frame while the phase was `reconnecting`; no frames arrive in that phase, so nothing is lost.
- `web/src/plan/editor/load.test.ts` bans static `@lezer/` imports outside five lazy-chunk modules; `live-preview.ts` is one of them, and the import you add is type-only, so no code reaches the entry bundles.

## Done when

- `rg -n connectionPhaseAtom src/plan/chat` finds `composer.tsx`, `resend-control.tsx`, `model.ts`, `commands.ts`, `offer-flow.ts`.
- The six old files are gone and no import, `vi.mock` or comment names them. `colorSchemeAtom` has no reference anywhere under `web/src`, `README.md` included.
- No production file you touched exceeds 400 lines (`composer.tsx` stays at about 372).

## Proof

```bash
node_modules/.bin/vitest run src/plan/chat src/plan/editor src/aurora-ui src/state
node_modules/.bin/oxlint --deny-warnings src/plan/chat src/plan/editor src/state
node_modules/.bin/tsc -b --noEmit
```

Run the vitest line only after `rg -n connectionPhaseAtom src/plan/state/atoms.ts` finds the export: until the other unit writes it, `useAtomValue(connectionPhaseAtom)` throws in every composer and resend test. If it is still absent when you finish steps 1-4, report that the phase-reader tests were not run and the main agent reruns them after the wave. `src/plan/chat` is large; if the run exceeds your time, run `src/plan/chat/composer src/plan/chat/resend src/plan/chat/offer src/plan/chat/start-chat src/plan/chat/panel src/plan/chat/tool-row src/plan/chat/transcript src/plan/chat/command src/plan/chat/turn-footer src/plan/chat/permission-card src/plan/chat/model src/plan/chat/polish src/plan/chat/review-feature src/plan/chat/follow-ups src/plan/editor/live-preview src/aurora-ui` and say so. `tsc -b` also reports errors in files other units are editing; read only the lines that name your files.
