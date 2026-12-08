# W3: the "Address all open items" suggestion pill

Read `doc/plans/briefs/delegation-doctrine-and-agent-tree/chat-guidance/common.md` first: decisions D4 and D5
are binding.

## Files you own

- `web/src/plan/chat/context-prompts.tsx`
- `web/src/plan/chat/context-prompts.test.tsx` (add tests; leave the existing ones as they are)
- `web/src/plan/ui/DESIGN.md` (one sentence)
- `doc/product/feat-planner/section_08.md` (one sentence)

The contract file `web/src/plan/chat/open-items-prompt.contracts.test.tsx` already exists and is
frozen. Read it first and make it pass; never edit it, `context.contracts.test.tsx` or any other
`*.contracts.test.tsx`.

## Design

Load the `loom-frontend-design` skill before starting. The design language to keep is
`web/src/plan/ui/DESIGN.md`. The pill is one more button in the existing "Suggested prompts" row
and takes that row's existing `.hearth-pill` styling, with no new colour, size or icon. Its text,
position and click behaviour are fixed by decision D4 in `common.md`. The pill is on the codex
lane because its design is settled here (existing pill styling, no new visual design).
`ContextPrompts` has exactly one mount, `<ContextPrompts />` in `web/src/plan/chat/composer.tsx`;
leave it there, a wiring check pins it.

## What exists

- `context-prompts.tsx`: `PROMPTS` per `ViewedKind`, `promptsOf(kind)`, and `ContextPrompts`,
  which renders `ul[aria-label="Suggested prompts"]` of `.hearth-pill` buttons while no chat runs
  and the draft is empty. A click fills `draftAtom` and sets `focusComposerAtom`; nothing is
  sent. It reads `contextDocumentAtom` (`{ kind, path, name }`; `path` is a repo-relative source
  path or `null`).
- `web/src/plan/review/live.ts` (line 8): `openQuestionsAtom: Record<string, number>`, keyed by the
  repo-relative path (`repoRel(path)` from `@/plan/files/address`, which returns `doc/...`), kept
  live by the server's `open_questions` review messages. `useOpenQuestionChips` in
  `web/src/plan/files/heading-parts.tsx` (line 121) reads it the same way.
- `web/src/plan/trace/state.ts`: `traceAtom(feature)` returns the feature's `TraceState`
  (`{ trace: TraceView | null, error, status? }`). Reading it does not fetch; `useTrace`
  elsewhere fetches it while a feature page is mounted. `TraceView.documents[]` carries `path`,
  `my_calls` and `open_questions` (`traceDocSchema` in `web/src/plan/api/schema-trace.ts`, about
  line 56).
- `featureOfDocPath(path)` in `web/src/plan/feature/source-href.ts` (line 16) gives the feature
  name or `null`.

## The change in `context-prompts.tsx`

1. Add the pill texts and an exported helper:

   ```ts
   const OPEN_ITEMS_PROMPT: Partial<Record<NonNullable<ViewedKind>, string>> = {
     section: "Address all open items in this section",
     plan: "Address all open items in this plan",
   };

   /** The open-items prompt for a kind of page, or null where the kind has none. */
   export function openItemsPromptOf(kind: ViewedKind): string | null
   ```

2. Add a hook `useOpenItemCount(path: string | null): number` in the same file:
   - `null` path gives 0.
   - Open questions: `openQuestionsAtom[repoRel(path)] ?? 0`.
   - My calls: the `my_calls` of the document in `traceAtom(feature).trace?.documents` whose
     `repoRel(doc.path) === repoRel(path)`, else 0. When `featureOfDocPath(path)` is `null`, read
     a module-level `atom<TraceState>({ trace: null, error: null })` instead, so the hook calls
     `useAtomValue` unconditionally and never creates a trace atom for a missing feature.
   - Returns the sum.
3. In `ContextPrompts`: `const pill = openItemsPromptOf(kind)`; when `pill !== null` and the
   count is above 0, the rendered list is `[pill, ...promptsOf(kind)]`, else `promptsOf(kind)`.
   The visibility rule (`running || !empty || prompts.length === 0`) and `fill` are unchanged.
   `promptsOf` keeps returning the static list. `ContextPrompts` destructures `path` from the
   viewed document (`const { kind, path } = useAtomValue(contextDocumentAtom)`) and calls
   `useOpenItemCount(path)` before the component's early `return null`, so the hook runs on
   every render. The frozen contract also asserts no pill on a vision page (`kind: 'vision'`)
   that has open questions: `openItemsPromptOf('vision')` is `null`. `ViewedKind` is in
   `web/src/plan/chat/viewed-document.ts`.
4. Update the component's doc comment to name the open-items pill.

## Tests in `context-prompts.test.tsx`

Add tests next to the existing ones, mounting with a real path
(`doc/product/alpha/section_01.md` for a section, `doc/plans/alpha/PLAN-alpha.md` for a plan):
`openItemsPromptOf` for every kind; the pill leads the row when open questions are above 0; it
is absent when both counts are 0. Keep the file under 400 lines.

## Design record and product spec

- `web/src/plan/ui/DESIGN.md`, the empty-state bullet ("The empty state is a greeting ... with
  none, the row is absent and nothing moves."): append "On a section or a plan with open items,
  the row starts with Address all open items in this section (or plan)."
- `doc/product/feat-planner/section_08.md`, item 3 **Prompts**, after the table: add "On a
  section or a plan with open items (list items under `## Open questions` or My call markers),
  the row starts with "Address all open items in this section" or "Address all open items in
  this plan"; with none, the row is the table's." Keep the table aligned. Keep "Address all open
  items in this section" on one line in `section_08.md`: an acceptance command greps it with
  `rg -qF`. Write "My call markers" without the parenthesis: common.md D5a forbids the literal
  `(My call` in a product spec, and the trace counts it as a phantom open item.

## Checks you may run

`cd web && node_modules/.bin/tsc -b --noEmit`, `node_modules/.bin/oxlint --deny-warnings`,
`node_modules/.bin/oxfmt --check`, and
`node_modules/.bin/vitest run src/plan/chat/context-prompts.test.tsx src/plan/chat/open-items-prompt.contracts.test.tsx`.
