# S2: gate time in the web plan overview

Tier: `loom-software-engineer` (sonnet). Runs beside S1. Read `common.md` in this directory first,
then load `loom-frontend-design`, `loom-react` and `loom-typescript` before writing anything.

Line numbers are as of authoring; locate code by the symbol named beside them.

## Design direction (quoted verbatim into every UI brief of this stage)

Keep the plan overview's existing design language; this unit sets no new direction. Sources:
`web/src/components/plan-overview/plan-overview.css` and `plan-overview-data.css` (the `po-*`
classes), the theme tokens in `web/src/aurora-ui/shared/styles/tokens*.css`, and the statistics
exceptions in `web/src/plan/ui/DESIGN.md` (lines 81-83; figures are tabular). The new figure is a
sixth tile in the existing ruled totals box, identical in type, colour and spacing to its
neighbours: label `Gate time`, value in `formatSpan` form, muted sub text. No new colour, icon,
border or font size. Per-stage gate time is secondary information: it lives in the timeline's
tooltip and screen-reader text and adds no visible mark to a row. Reference screen: the plan
overview dialog as it renders today.

## Files you own

- `web/src/api/schema.ts`
- `web/src/api/schema-gates.ts` (new)
- `web/src/components/plan-overview/plan-math.ts`, `plan-math.test.ts`
- `web/src/components/plan-overview/plan-totals.tsx`
- `web/src/components/plan-overview/plan-overview.css`
- `web/src/components/plan-overview/timeline-layout.ts`, `timeline-layout.test.ts`
- `web/src/components/plan-overview/plan-timeline.tsx`
- `web/src/components/plan-overview/sample-record.ts`
- `web/src/components/plan-overview/plan-overview-dialog.test.tsx`
- `web/src/components/plan-overview/plan-stats-schema.test.ts`
- `web/src/components/plan-overview/plan-overview-css.test.ts` (new)
- `web/src/components/statistics/plan-detail.test.tsx`

Read-only: `web/src/api/fixtures/plan-stats-snapshot.json` (S1 owns it), all Rust.
Frozen contract file, never edited: `web/src/components/plan-overview/gate-time.contract.test.tsx`.
It also calls `stageGateText` and renders the plan overview dialog to check the timeline title. The
three shapes of `stageGateText` it pins are `Gate 10m in 3 runs, 1 failed; slowest acceptance-3 6m`,
`Gate 10m in 3 runs; slowest acceptance-3 6m` (failed 0) and `Gate 10m in 3 runs, 1 failed` (empty
slowest).

## Public surface (the frozen contract calls exactly this)

`web/src/components/plan-overview/plan-math.ts`:

```ts
export interface GateTotals {
  wallSecs: number;
  runs: number;
  failed: number;
}

/** Plan-wide gate totals; null when no stage carries gates. */
export function gateTotals(record: PlanStats): GateTotals | null;

/** `3 runs, 1 failed`; `1 run, 0 failed`. */
export function gateRunsText(totals: GateTotals): string;

/** `Gate 10m in 3 runs, 1 failed; slowest acceptance-3 6m`, or null for a stage without gates. */
export function stageGateText(stage: PlanStageStats): string | null;
```

`PlanKpis` (`plan-totals.tsx`) renders a sixth `Kpi` after `Stage execution`:
label `Gate time`, value `formatSpan(totals.wallSecs)`, sub `gateRunsText(totals)`; with no totals,
value `EMPTY` and sub `no gate runs recorded`. `sampleRecord`'s `server` stage carries the pinned
`gates` object of `common.md`.

## Steps

1. **Schema.** New `web/src/api/schema-gates.ts` holds `gateCriterionSchema` and `gateStatsSchema`
   (both `.strict()`), because `web/src/api/schema.ts` is 394 lines. Import `z` from `@/api/zod` in
   the new file as `schema.ts` does (the lint forbids importing `zod` directly). `schema.ts` imports
   both schemas and adds the one key `gates: gateStatsSchema.optional()` as the last key of
   `planStageStatsSchema` (line 249). `schema_version` stays `z.literal(1)`. Types flow from the
   existing `PlanStageStats` alias (lines 369-371).

2. **Math.** The three functions above in `plan-math.ts`. `stageGateText` follows the display text
   of `common.md`: drop `, <n> failed` when `failed` is 0, drop the `; slowest ...` part when
   `slowest` is empty, use `formatSpan` for both spans, `1 run` singular.

3. **Totals tile.** `plan-totals.tsx`, `PlanKpis` (line 34): add the tile as pinned. The box is a
   CSS grid sized for five tiles; update `plan-overview.css`:
   - lines 112-120, `.po-kpis`: `repeat(5, ...)` becomes `repeat(6, ...)`, and the comment
     "Five totals in one ruled box" becomes six;
   - lines 262-272, the `(max-width: 720px)` container query: the 6-track grid with `span 2` tiles
     and `.po-kpi:nth-child(n + 4) { grid-column: span 3 }` folded five tiles as 3+2; six tiles fold
     as 3+3, so every tile spans 2 and the `nth-child(n + 4)` rule goes;
   - lines 273-287, the `(max-width: 460px)` query: two columns, and the
     `.po-kpi:last-child { grid-column: 1 / -1 }` rule (a lone fifth tile) goes, giving three rows of two.
   Check that the ruled 1px gaps (`gap: 1px` over `background: var(--border)`) leave no empty cell
   showing the border colour at any of the three widths.

   With six tiles, a container between 721 and 780 px gives each tile about 120 px, where the
   `Stage execution` label may wrap. Check it from the CSS; if it wraps, move the first fold from
   720 px upward (to about 860 px) and state the reasoning in your report.

4. **Timeline.** `timeline-layout.ts`: `TimelineRow` (lines 49-61) gains `gate: string | null`, set
   from `stageGateText(stage)` on timed, untimed and skipped rows (null for a stage without gates).
   `plan-timeline.tsx`: the duration `<text>` (lines 66-68) gets a `<title>{row.gate}</title>` child
   when `row.gate` is set, following how the row label renders its `<title>` (lines 79-85);
   `rowSummary` (lines 169-173) appends `, ${text}` for a row with gate text, where `text` is the
   gate text with its leading `Gate` replaced by `gate` (labels such as `acceptance-3` are not altered), so the
   screen-reader item reads `server: 40m, Contract writing, Executing, gate 10m in 3 runs, 1 failed; slowest acceptance-3 6m`.
   A skipped row has no duration `<text>` (it renders `SkippedStub`, `plan-timeline.tsx:18-31`), and
   a stage can be skipped after gate runs: `SkippedStub`'s `skipped` `<text>` gets the same
   `<title>{row.gate}</title>` child when `row.gate` is set, and `rowSummary` reads
   `"<id>: skipped, gate ..."` for it; a skipped row without gate text keeps `"<id>: skipped"`.

5. **Sample.** `sample-record.ts`: the `server` stage (lines 22-41) gains the pinned `gates` object.

6. **Tests.**
   - `plan-math.test.ts`: `gateTotals` (two stages summed, none gives null), `gateRunsText` singular
     and plural, `stageGateText` in its three shapes.
   - `timeline-layout.test.ts`: `row("server").gate` is the pinned sentence, `docs.gate` is null,
     and a skipped stage carrying the pinned `gates` object has the sentence as its `gate`.
   - `plan-overview-dialog.test.tsx`: a record whose skipped stage carries `gates` renders an SVG
     `<title>` with the sentence inside that row and the screen-reader item
     `<id>: skipped, gate 10m in 3 runs, 1 failed; slowest acceptance-3 6m`.
   - `plan-overview-dialog.test.tsx`: the Totals group text (lines 33-39) includes
     `Gate time`, `10m` and `3 runs, 1 failed`; `items[0]` (line 133) matches the new screen-reader
     text; the phase tooltip assertion at line 71 still takes `titles[0]`: confirm the new `<title>`
     does not shift that index, and select by content if it does.
   - `plan-stats-schema.test.ts`: a stage with `gates` parses; an unknown key inside `gates` fails;
     a negative `wall_secs` fails; the sparse record (line 34) still parses.
   - `plan-overview-css.test.ts` (new): imports `plan-overview.css` with `?raw` (the pattern of
     `web/src/plan/ui/spinner.test.tsx`) and asserts the `.po-kpis` grid has `repeat(6` and neither
     `@container` block still has the `nth-child(n + 4)` or the `last-child` rule.
   - `web/src/components/statistics/plan-detail.test.tsx`: one `Gate time` assertion (the statistics
     plan detail renders `PlanKpis`).
   - `src/routes/shell-overview.test.tsx` and `src/api/working-schema.test.ts` import
     `sampleRecordJson`; the stage gate runs them.
   - `web/src/api/plan-stats-fixture.test.ts` and `web/src/api/schema.test.ts:369-388` read S1's
     fixture; they pass once both units are done. If S1 has not finished, say so in your report
     instead of editing the fixture.

7. **Rendered check.** Stage-time UI checks are jsdom tests: the binary embeds `web/dist`, which no
   implementation stage rebuilds, so the rendered check at the design skill's viewport widths runs in
   integration-verify. Reason about the three container widths from the CSS and state your reasoning in the report.

## Acceptance for this unit

```bash
cd web && bun run typecheck
cd web && bun run lint
cd web && bun run format:check
cd web && bun run test src/components/plan-overview src/components/statistics src/routes/shell-overview.test.tsx src/api/working-schema.test.ts
```

## Traps

- `PlanKpis` is rendered in two places (the dialog and `web/src/components/statistics/plan-detail.tsx`); both get the tile. Do not fork the component.
- `execution_secs` and gate time overlap (gate runs happen during execution): never add or subtract them, and say nothing that implies a remainder.
- Labels such as `acceptance-3` render as text nodes; never as HTML.
- `bun`, never `npm`. Run `cd web && bun run format` before reporting. Do not rebuild `web/dist`.

## Report

Files changed, each command and result, the three-width reasoning for the totals grid, whether the
fixture tests could run, anything in the frozen contract you believe is wrong.
