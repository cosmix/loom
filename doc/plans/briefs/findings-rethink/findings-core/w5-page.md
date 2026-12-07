# W5: the Findings page and every web consumer (lead engineer)

Read `doc/plans/briefs/findings-rethink/common.md` first: D7, D8, D10, D13, D15, "Pinned wire
shape", "Design direction" and "Tests and gates every stage keeps" are your spec;
`doc/plans/findings-rethink.md` sections 4.3 and 4.3a describe the page. Load
`loom-frontend-design`, `loom-react` and `loom-typescript` through `Skill(skill="loom-skills",
args="loom-frontend-design loom-react loom-typescript")` before anything else. You are a
`loom-lead-engineer`: design the page, split the web work into at most 3 narrow pieces for your
team (each member loads the same skills), and validate the result yourself. Start at once against
the pinned wire shape; the Rust units run beside you. Line numbers below are from the tree before
this plan; locate each site with `rg`, never by line.

## Files you own

- `web/src/plan/trace/**` (except the frozen `*.contracts.test.tsx` files this stage's CONTRACT
  SURFACE names)
- `web/src/plan/api/**`: `schema-trace.ts`, `schema.ts` (`OfferKind` loses `review_feature` and
  `address_findings`; `candidateViewSchema`), `schema-chat.ts` (the `findings` attachment input,
  `chipKindSchema`, `attachmentSchema.findings`), `fixtures/trace.json` (copied, never edited),
  `*.test.ts`
- `web/src/plan/attachments/types.ts` (`FindingsDraft` in `ChatAttachment` only),
  `web/src/plan/attachments/atoms.ts` (`identical()` learns findings drafts) and `atoms.test.ts`
- `web/src/plan/chat/**`: `drafts.ts` (the strict storage schema), `chip-label.ts`,
  `offer-flow.ts`, `offer-handlers.test.ts`, `review-feature.contracts.test.tsx` (delete), and the
  chat files that read `ChatAttachment` (`chips.tsx`, `commands.ts` `toAttachmentInput`,
  `composer-hooks.ts`, `room-send.ts`, `model.ts`, `resend-control.tsx`, `pending-draft.ts`) with
  their tests
- `web/src/plan/findings-chat/**` (new)
- `web/src/plan/feature/**`: `run-panel.tsx`, `team-model.ts`, `spine-instrument.tsx`,
  `spine-instruments.ts`, `spine-model.ts` and their tests, `draft-team-panel.test.tsx`,
  `queue.test.tsx`
- `web/src/plan/home/**`: `attention.ts`, `feature-status.tsx`, `feature-card.tsx` and their tests
- `web/src/plan/new/**`: `kickoff-starters.tsx`, `follow-up-features.ts` and the tests that pin
  finding pills (`threshold.contracts.test.tsx`, `feature-picker.test.tsx`,
  `empty-kickoff-threshold.test.tsx`)
- `web/src/plan/help/**`: `finding-specimen.tsx` (it imports `Board` from `trace/findings-cards`
  and `boardLanes`; rebuild it on the new page's row component or remove it with its pin, never
  by importing from inside `findings-page.tsx`, which would pull the lazy chunk into the help
  bundle), `maps-help.tsx`, `sample-trace.ts`, `legend-entries.tsx` and
  `help/{maps-help,legend,topics}.test.tsx` (only what the schema change forces: the findings
  topic gets its final text in the docs stage)
- `web/src/plan/members/role-controls.test.tsx` (its import of `Actions`/`Reopen`)
- `web/src/plan/ui/glyphs.tsx` (importance glyphs), `web/scripts/plan-journeys-kit.mjs`,
  `web/scripts/bundle-rules.json`, `web/scripts/bundle-check.test.mjs`

## Where things are

- Findings files and importers in `web/src/plan/trace/` (`findings-model.ts` is also imported by
  `coverage-model.ts`, `doc-model.ts`, `feature/run-panel.tsx`, `feature/spine-instruments.ts`,
  `feature/team-model.ts`, `help/finding-specimen.tsx`; it shrinks, never disappears).
- Frontier heads: `trace/model.ts` `revisitHead` (~107, delete with the `revisit` gap) and
  `triageHead` (~152, label "Decide n findings").
- Deep links: `trace/coverage-rows.tsx` (~157) links `#finding-<id>`; every finding row keeps
  `id="finding-<id>"`.
- Chat preload precedent: `files/doc-heading-view.tsx:187-199` `discussDoc`;
  `addAttachmentAtom` (`attachments/atoms.ts:38`), `draftAtom`, `MAX_ATTACHMENTS` and
  `ATTACHMENT_LIMIT_NOTE` (`chat/drafts.ts:47-48`), `offerErrorAtom` (`chat/offer-error.ts`),
  `revealChat` (`chat/sheet-state.ts:43`), `focusComposerAtom` (`chat/composer-hooks.ts:47`),
  `elsewhereSessionAtom` (`chat/session-home.ts:115`), `elsewhereRefusal`
  (`chat/offer-flow.ts:51`). Gate: `useOfferGate(undefined)` and `DisabledReason`.
- Status clients: `trace/findings-actions.ts`, hash: `trace/ledger-hash.ts`. Route and
  breadcrumb: `web/src/plan/router.tsx:87-93`, `trace/map-page.tsx:14-16`. Bundle:
  `web/scripts/bundle-rules.json:28,50`.
- Journeys kit: `web/scripts/plan-journeys-kit.mjs` skip selector (~329, `.maps-actions button`)
  and `repeatedLabels` (~343, compares `innerText`).

## Required outcome

1. The page (common.md D15, proposal 4.3): head, filter tiles, groups by importance with summary,
   findings inside with full text, `Where:` (mono; a spec path links to the passage, any other
   path is copyable text), source line, state word; "Closed by Claude" with Reopen; "Not sorted
   yet" group for unsorted entries; an entry's `note` shows under its text as "Claude's note"
   (rendered as text); three scopes (row, ticked selection across groups with a foot bar, group
   block); a selection of more than 200 entries disables the selection bar's actions with a
   `DisabledReason` ("Select at most 200 findings"), and Move to group disables a destination
   that would pass 200 members (common.md D10); actions Discuss in chat, Plan a fix, Drop (one optional reason, one
   request), Move to group (existing group or new with title), Reopen; group menu rename and
   regrade (`/api/findings/group`). D8 availability. Per-row action containers keep the
   `maps-actions` class (or update the kit's selector and comment in the same change).
2. `web/src/plan/findings-chat/discuss.ts`: `discussFindings(store, scope: {feature, ids, group,
   label}, options?: {prefill?: string}) -> void` in the order D13 pins: reveal, elsewhere
   refusal, full-draft refusal (`ATTACHMENT_LIMIT_NOTE` through `offerErrorAtom`, nothing
   added), clear the error, add the chip, focus; the prefill only when the draft text is empty.
   The chip label reads `G-3 · 6 findings`, `F-12`, or `3 findings`.
3. The findings attachment through every chat file listed above: the composer shows the chip,
   `toAttachmentInput` sends `{kind: "findings", feature, ids, group, label}` from an explicit
   branch placed before its summary fallback, a stored draft with a findings chip survives a
   reload (`drafts.ts` schema), resend keeps it, and a second Discuss on the same scope adds no
   second chip. Room send: `room-send.ts` `attachmentsOf` today sends everything that is not a
   file through `roomAttachmentFields(documents: AttachmentDraft[])`; findings drafts get their
   own branch beside files (`toAttachmentInput` into `attachments`, `asDelivered` plus the
   `findings` meta into `shown`). Tests drive a real first send in solo (`commands.ts`, the
   socket `chat` request) and hosted (`room-send.ts`, the room post) mode and assert the posted
   input is exactly the findings input, never a `summary` input.
4. Every other consumer per D7 (Home card, spine well and head, run row with its completion line
   "Left n groups to look at, m important", Coverage counts and passage line, kickoff pills from
   the new candidates). Delete `revisit` from `GAP_KINDS` and the schema, and `revisitHead`.
5. Delete the board, sheet, marks, verify, controls, select CSS and every review/address offer use
   (proposal 4.5 web list); retire the frozen web contracts that pin them (INTEGRITY in the stage
   description lists them).
6. Schema first: update `schema-trace.ts` (with the constants `FINDING_KINDS`, `FINDING_STATES`,
   `IMPORTANCES`; delete `SEVERITIES` and `FINDING_CHECKS`) before C2 runs its wire tests, which
   `include_str!` this file. Once the main agent has regenerated the Rust fixture, it copies it
   with `cp`; never format or edit `web/src/plan/api/fixtures/trace.json`.
7. Stage-time checks are jsdom tests (`web/dist` is not rebuilt here); integration-verify renders
   the page at the skill's widths in one light and one dark theme. Record design decisions with
   `loom memory decision`.

## Verify

```bash
cd web && bun run test src/plan scripts/bundle-check.test.mjs
cd web && bun run typecheck && bun run lint && bun run format:check
```
