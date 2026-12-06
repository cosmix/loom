# b2-web — planner web docs root, settings note on both layouts

Stage `docs-root-surfaces` of `doc/plans/PLAN-docs-root.md`. Read the plan's **Decisions** and
the stage YAML's **PUBLIC SURFACE** first, by line range. Stage 1 added:

- `docs_root: z.string().nullish()` to `serverInfoSchema` (`web/src/plan/api/schema.ts`). The
  value reaches `serverInfoAtom` (`web/src/plan/state/atoms.ts`) from the hello message's
  `server` in `socket.ts` (`applyHello`) and from `use-membership-events.ts`. It is absent
  until hello arrives, so every reader falls back to `"doc"`.
- optional `note` on config entries (`web/src/api/config.ts`).

The frozen contracts `web/src/plan/files/docs-root.contract.test.ts` and
`web/src/components/settings-note.contract.test.tsx` already exist. Never edit them; make them
pass.

## Files you own (write nothing else)

`web/src/plan/main.tsx`, `web/src/plan/files/docs-root.ts` (new), `web/src/plan/files/address.ts`,
`web/src/plan/files/api.ts`, `web/src/plan/chat/**`, `web/src/plan/feature/source-href.ts`,
`web/src/plan/feature/queue.tsx`, `web/src/plan/feature/spine-model.ts`,
`web/src/plan/feature/use-active-team.ts`, `web/src/plan/feature/document-page.tsx`,
`web/src/plan/concept/empty-states.tsx`, `web/src/plan/new/kickoff-landing.ts`,
`web/src/plan/new/kind-control.tsx`, `web/src/plan/home/move-into-feature.tsx`,
`web/src/plan/home/home.tsx`, `web/src/plan/trace/findings-actions.ts`,
`web/src/plan/run/**`, `web/src/plan/settings/reading-sections.tsx`,
`web/src/components/settings-cards.tsx`, `web/src/components/settings-lanes.tsx`, and new unit
test files beside the modules you change. `web/dist` is rebuilt by the stage's main agent, not
by you.

## Reading the root

- Non-React code: `docsRoot()` from `web/src/plan/files/docs-root.ts`.
- Components that render with the root: `useAtomValue(serverInfoAtom)?.docs_root ?? "doc"`,
  so they re-render when hello arrives.
- No module-level constant may capture the root. `chat/items.tsx`'s `CHAT_PATH` becomes a
  function or is computed at render.

## Tasks

0. **`main.tsx`: one planner store.** It builds its own `createStore()` and hands it to
   `initClient`, `connectPlanSocket` and the `<Provider>`, so the socket's hello writes
   `serverInfoAtom` into a store that `editor-mode.ts` (and `docsRoot()`) never read. Replace
   it with `import { store } from "@/state/store"` and pass that same instance everywhere the
   local one went. The stage's after-check fails while `createStore()` remains in `main.tsx`.
1. **`docs-root.ts`**: `export function docsRoot(): string` returns
   `store.get(serverInfoAtom)?.docs_root ?? "doc"`, with `store` from `"@/state/store"` (the
   store `editor-mode.ts` reads).
2. **`address.ts`.** Keep the exported names and signatures (`docRel`, `repoRel`, `toAddress`,
   `parseAddress`, `resolveLink`).
   - `docRel` strips `${docsRoot()}/`; `repoRel` prefixes it.
   - In `resolveLink`, keep the fake base host `doc.invalid`, which is only a URL host. The
     boundary check compares `segments[0]` with `docsRoot()`, and the comment above it names
     the docs root.
3. **Logic sites** use the root in place of `"doc"`. Re-run the locate sweep first, because
   other plans add sites:
   `rg -n 'doc/|doc\\/|"doc"' web/src/plan --glob '!*.test.*' --glob '!**/fixtures/**' --glob '!*-kit.*' --glob '!plan/help/**'`.
   It also finds regex literals (`/^doc\//`) and split joins. Known sites (a starting point):
   - `chat/viewed-document.ts`, `chat/items.tsx`, `chat/turn-footer.tsx`,
     `chat/turn-footer-plans.tsx` (`sectionFile`), `chat/chips.tsx`, `chat/use-turn-texts.ts`,
     `chat/restore.tsx`, `chat/composer-hooks.ts`;
   - `feature/queue.tsx`, `feature/spine-model.ts`, `feature/use-active-team.ts`,
     `feature/document-page.tsx`, `concept/empty-states.tsx`, `new/kickoff-landing.ts`,
     `home/move-into-feature.tsx`, `trace/findings-actions.ts`;
   - `files/api.ts` and `feature/source-href.ts` mention `doc/` only in comments: update the
     comments.

   A site outside your files goes into your report; never edit it.
4. **UI copy that shows a path** (`run/run-dialog.tsx`, `run/abandon-dialog.tsx`,
   `home/home.tsx`, `new/kind-control.tsx`, `settings/reading-sections.tsx`) uses the root.
   Leave `plan/help/*` sample scenes as written: they are illustrations.
5. **Settings note, both layouts.** The settings dialog shows the desktop lanes table
   (`settings-lanes.tsx`, help rendered as `{entry.help && <span className="settings-help">…`)
   unless `(max-width: 699px)` matches, when it shows the phone cards (`settings-cards.tsx`,
   `{help && <span className="settings-help">…`). In both, render the entry's `note`, when
   present, as `<p className="settings-note">` beneath the help text. Colour it with
   `var(--tone-warning)` (defined in `web/src/index.css`); add no new colour. Read
   `doc/loom/knowledge/conventions/web-dashboard-typography.md` first. Neither file may import
   anything from `src/plan/**` (`web/scripts/bundle-rules.json` forbids it in the dashboard
   bundle).

## Rules

- Behaviour with `docs_root` "doc" or absent must not change. Existing tests and fixtures
  stay as they are, so never edit an assertion.
- Add unit tests beside the changed modules for `viewed-document.ts` and `items.tsx` link
  rewriting under a `docs` root. Tests that set `serverInfoAtom` in the shared store reset it
  with `store.set(serverInfoAtom, null)` in `afterEach`.
- From `web/`, run `node_modules/.bin/tsc -b --noEmit`, `node_modules/.bin/oxlint
  --deny-warnings`, `node_modules/.bin/oxfmt --check` (fix with `node_modules/.bin/oxfmt
  <files>`), `node_modules/.bin/vitest run src/plan src/components src/api` and
  `bun run build` (it runs the bundle-rule check). Never use `npm`. The build rewrites
  `web/dist`; leave it, because the stage's main agent rebuilds and commits it.
- Report:
  - files changed;
  - sites left as `doc` and why;
  - sites found outside your files.

  Record surprises with `loom memory note`.
