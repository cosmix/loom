# W5: the Findings page and every web consumer (lead engineer)

Read `doc/plans/briefs/findings-rethink/common.md` first: D7, D8, D10, D13, D15, "Pinned wire
shape" and "Design direction" are your spec; `doc/plans/findings-rethink.md` sections 4.3 and 4.3a
describe the page. Load `loom-frontend-design`, `loom-react` and `loom-typescript` through
`Skill(skill="loom-skills", args="loom-frontend-design loom-react loom-typescript")` before
anything else. You are a `loom-lead-engineer`: design the page, split the web work into at most 3
narrow pieces for your team (each member loads the same skills), and validate the result yourself.
Start at once against the pinned wire shape; the Rust units run beside you.

## Files you own

- `web/src/plan/trace/**`
- `web/src/plan/api/schema-trace.ts`, `web/src/plan/api/schema.ts` (`OfferKind` loses
  `review_feature` and `address_findings`; `candidateViewSchema`), `web/src/plan/api/schema-chat.ts`
  (the `findings` attachment kind), `web/src/plan/api/fixtures/trace.json`, `web/src/plan/api/*.test.ts`
- `web/src/plan/attachments/types.ts`, `web/src/plan/chat/drafts.ts`, `web/src/plan/chat/chip-label.ts`,
  `web/src/plan/chat/offer-flow.ts`, `web/src/plan/chat/offer-handlers.test.ts`,
  `web/src/plan/chat/review-feature.contracts.test.tsx` (delete), `web/src/plan/findings-chat/**` (new)
- `web/src/plan/feature/{run-panel.tsx,team-model.ts,spine-instrument.tsx,spine-instruments.ts,spine-model.ts}`
  and their tests, `web/src/plan/feature/{draft-team-panel,queue}.test.tsx`
- `web/src/plan/home/{attention.ts,feature-status.tsx,feature-card.tsx}` and their tests
- `web/src/plan/new/{kickoff-starters.tsx,follow-up-features.ts}` and the tests that pin finding
  pills (`threshold.contracts.test.tsx`, `feature-picker.test.tsx`, `empty-kickoff-threshold.test.tsx`)
- `web/src/plan/help/{finding-specimen.tsx,maps-help.tsx,sample-trace.ts,legend-entries.tsx}` and
  `help/{maps-help,legend,topics}.test.tsx` (only what the schema change forces: the findings
  topic gets its final text in the docs stage)
- `web/src/plan/members/role-controls.test.tsx` (its import of `Actions`/`Reopen`)
- `web/src/plan/ui/glyphs.tsx` (importance glyphs), `web/scripts/plan-journeys-kit.mjs`

## Where things are

The web survey: findings files and importers in `web/src/plan/trace/` (`findings-model.ts` is also
imported by `coverage-model.ts`, `doc-model.ts`, `feature/run-panel.tsx`, `feature/spine-instruments.ts`,
`feature/team-model.ts`, `help/finding-specimen.tsx`; it shrinks, never disappears). Chat preload
precedent: `files/doc-heading-view.tsx:187-199` `discussDoc`; `addAttachmentAtom`,
`draftAtom` (`chat/drafts.ts`), `revealChat` (`chat/sheet-state.ts`), `focusComposerAtom`,
`elsewhereSessionAtom`/`elsewhereRefusal`. Gate: `useOfferGate(undefined)` and `DisabledReason`.
Status clients: `trace/findings-actions.ts`, hash: `trace/ledger-hash.ts`. Route and breadcrumb:
`router.tsx:87-93`, `trace/map-page.tsx:14-16`. Bundle: `web/scripts/bundle-rules.json:28,50`.

## Required outcome

1. The page (common.md D15, proposal 4.3): head, filter tiles, groups by importance with summary,
   findings inside with full text, `Where:` (mono; a spec path links to the passage, any other
   path is copyable text), source line, state word; "Closed by Claude" with Reopen; "Not sorted
   yet" group for unsorted entries; three scopes (row, ticked selection across groups with a foot
   bar, group block); actions Discuss in chat, Plan a fix, Drop (one optional reason, one request),
   Move to group (existing group or new with title), Reopen; group menu rename and regrade
   (`/api/findings/group`). D8 availability. Accessible names unique per row (common.md gates).
2. `web/src/plan/findings-chat/discuss.ts`: `discussFindings(store, scope: {ids, group, label},
   options?: {prefill?: string}) -> void` per D13. The chip label reads `G-3 · 6 findings`,
   `F-12`, or `3 findings`.
3. Every other consumer per D7 (Home card, spine well and head, run row with its completion line
   "Left n groups to look at, m important", Coverage counts and passage line, kickoff pills from
   the new candidates).
4. Delete the board, sheet, marks, verify, controls, select CSS and every review/address offer use
   (proposal 4.5 web list); retire the frozen web contracts that pin them (INTEGRITY in the stage
   description lists them).
5. Copy the Rust `trace.json` fixture once C2 has written it, format with `bun run format`, copy back.
6. Render the page at the skill's widths in one light and one dark theme with the fixture trace;
   record design decisions with `loom memory decision`.

## Verify

```bash
cd web && bun run test src/plan/trace src/plan/api src/plan/feature src/plan/home src/plan/new src/plan/chat src/plan/help src/plan/members src/plan/findings-chat
cd web && bun run typecheck && bun run lint && bun run format:check
cd web && bun run test scripts/bundle-check.test.mjs
```
