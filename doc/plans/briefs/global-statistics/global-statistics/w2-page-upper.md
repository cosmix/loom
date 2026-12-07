# W2: the route, the page shell and the upper sections

Read `doc/plans/briefs/global-statistics/common.md` first, then open `doc/plans/mockups/global-statistics/Main.dc.html`: its markup, `<style>` block and copy are the design for everything you build. You are a leaf worker: do the work yourself, spawn nothing.

W1 writes `web/src/api/statistics.ts` and `web/src/lib/statistics/**` while you work, W4 writes the time selection card and the day table, and W3 writes the lower sections. Code against the signatures pinned in common.md; do not wait for their files and do not write them.

## Files you own

- `web/src/routes/statistics.tsx`, `web/src/routes/statistics.test.tsx` (new)
- `web/src/router.tsx`, `web/src/components/view-switch.tsx`
- `web/src/components/statistics/use-statistics.ts`, `format.ts`, `controls.tsx`, `kpi-band.tsx`, `findings.tsx`, `usage-chart.tsx`, `phase-breakdown.tsx`, `model-mix.tsx`, `statistics.css`, and a `*.test.ts[x]` beside each (new)

Read-only: everything else, including `web/src/components/statistics/` files W4 owns (`time-selection.tsx`, `calendar-days.tsx`, `profile-bars.tsx`, `metric-strip.tsx`, `range-slider.tsx`, `day-table.tsx`, `statistics-selection.css`) and W3 owns (`activity-heat.tsx`, `quota-headroom.tsx`, `plans-table.tsx`, `plan-detail.tsx`, `upkeep.tsx`, `coverage-notes.tsx`, `rate-card.tsx`, `states.tsx`, `statistics-lower.css`).

## Steps

1. **Wiring.** `web/src/router.tsx`: add `{ path: "statistics", element: <StatisticsPage /> }` to the shell's children, lazy-loaded with `React.lazy` and a `Suspense` fallback of `StatsLoading`, so the page's code stays out of the graph and ledger views' first load. `web/src/components/view-switch.tsx`: add `{ to: "/statistics", label: "statistics", Icon: ChartColumnIcon, end: false }` to `VIEWS` (any `lucide-react` chart icon that exists in the installed version).

2. **`use-statistics.ts`.** `useStatistics(client: StatisticsClient)` returns `{ status: "loading" | "ready" | "error"; data: GlobalStats | null; error: Error | null; reload: () => void }`. It loads on mount with an `AbortController`, keeps the last good data visible while a reload runs, and reloads once when `planStatsAtom` (`web/src/components/plan-overview/plan-stats-atom.ts`) turns from `null` to a record, because that is the moment a plan was archived.

3. **`routes/statistics.tsx`.** `StatisticsPage({ client = defaultClient })`, with `const defaultClient = createStatisticsClient()` at module level, as `settings-dialog.tsx` does with its config client.
   - Parameters live in the URL: `useSearchParams`, `parseParams`, and `setParams(writeParams(next, current), { replace: true })`. Opening a plan's breakdown (`params.plan`) pushes a history entry instead, so Back closes it.
   - `const view = useMemo(() => buildView(data, params, rates, now), ...)` with `rates` from `rateCardAtom` and `now` fixed when the data arrived.
   - Order on the page: title block (eyebrow, `<h2>Statistics</h2>`, the coverage line, a "Reset selection" button, a "Compare with the period before" toggle, a "Rate card" button, a "Refresh" button with the time of the last read), `SkippedNotice`, `Controls` (sticky), `RateCardPanel` when open, `TimeSelection`, `MetricStrip`, `KpiBand`, `Findings`, `UsageChart`, `DayTable`, `PhaseBreakdown` beside `ModelMix`, `ActivityHeat` beside `QuotaHeadroom`, `PlansTable`, `Upkeep` beside `CoverageNotes`.
   - States: `StatsLoading` before the first data; `StatsError` when the first load fails; `StatsEmpty` in place of the plan sections when the archive holds no plan at all, with `QuotaHeadroom` and `Upkeep` still shown when they have data. A selection that matches no activity keeps the page, the controls and `TimeSelection`, and shows zeros with the line "No activity in this selection."
   - Choosing the `cost` measure with an empty rate card opens the rate card panel; the measure stays selected and figures show `—` until a rate exists.

4. **Sections.**
   - `Controls({ view, params, onParams })`: segmented groups Dates (7 days, 30 days, 90 days, 1 year, All; none pressed when `from` and `to` are set), Weekdays (a "Mon–Fri" preset and seven day buttons), Hours (All day, 09–18, 18–24, 00–06), Measure (Tokens, Weighted, Cost), Lane (All, Claude, Codex), and project chips from `view.projects` with each project's plan count. The label above the first three groups states the current choice (`view.window`, `view.selection`). Each group is a `role="group"` with a visible label; each option a `<button aria-pressed>`. The gestures and their effect on the parameters are common.md's table. Choosing a date preset also sets `bucket` to `bucketFor(days)`. Clicking a chip toggles that project; when the last selected project is deselected the selection resets to all.
   - `KpiBand({ view })`: six tiles in the `po-kpis` idiom (`web/src/components/plan-overview/plan-overview.css:110-150`) under your own `st-` classes: Plans active, Agent time (sub: active hours and parallelism), the measure's total, the measure per active hour, Cache hit, Friction. Each shows its delta through `formatDelta`; for the measure, per hour and Friction a fall is the good direction. Direction is carried by an arrow glyph and a word in the accessible name, not by colour alone.
   - `Findings({ view })`: up to three cards; renders nothing when the list is empty.
   - `UsageChart({ view, params, onParams })`: a Day, Week, Month switch for `bucket` in the card head; stacked bars, one per bucket, segments by model in `view.models` order with a 2 px gap, two dashed gridlines with value labels, first, middle and last bucket labels under the axis. Each bar is a `<button>` whose accessible name gives the bucket label, total and plan count; hover and focus show the same figures in a readout at the card's top right, which shows the selection total otherwise. Clicking a bar narrows the dates to its bucket (common.md's table). Legend lists every model with its share.
   - `PhaseBreakdown({ view })`: one 100% bar per stage type with total time and friction share, and a legend with each phase's share of all agent time.
   - `ModelMix({ view })`: a `ledger` table (model/effort through `modelWithEffort` from `web/src/lib/format.ts`, lane, agents, value, a share bar, cache hit) and the token-kind bar with its legend.

5. **Tests.** `routes/statistics.test.tsx` renders the real `routes` with `createMemoryRouter` (pattern: `web/src/routes/ledger.test.tsx:1-25`) and a fake client built from the fixture: the page shows the plan count; clicking "7 days" updates the URL and the count; clicking the "Mon–Fri" preset writes `dow=0-4` and changes the totals; `?from=2026-11-03&to=2026-11-03` shows that day alone and no pressed date preset; "Reset selection" clears `from`, `to`, `dow` and `hours`; `?range=zzz` renders the defaults; an empty archive shows the empty state; a rejected load shows the error state and Retry calls `load` again; the view switch has a "statistics" link marked current. Component tests assert computed values and accessible names, never layout (jsdom measures nothing).

## Invariants

- `web/src/components/header.tsx` is not edited: the header stays as it is, and the only change a reader sees there is the third entry of the view switch.
- No import from `web/src/plan/**`.
- No literal colour in `statistics.css`; tokens only.
- Every interactive element is a `<button>`, `<a>` or `<input>`; none is a `div` with a click handler.

## Done

From `web/`:

```bash
node_modules/.bin/tsc -b --noEmit
node_modules/.bin/oxlint --deny-warnings
node_modules/.bin/oxfmt --check src/routes src/components/statistics src/router.tsx src/components/view-switch.tsx
node_modules/.bin/vitest run src/routes src/components/statistics
```

`tsc` and the route test need W1's, W3's and W4's files; if they are not there yet when you finish, say so and report the commands you could run. Do not build `web/dist`: the orchestrator rebuilds it once after every worker returns. Report: files changed, each command's result, anything surprising.
