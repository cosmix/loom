# W3: the lower sections, the rate card and the page states

Read `doc/plans/briefs/global-statistics/common.md` first, then open `doc/plans/mockups/global-statistics/Main.dc.html` and `States.dc.html`: their markup, `<style>` blocks and copy are the design for everything you build. You are a leaf worker: do the work yourself, spawn nothing.

W1 writes `web/src/api/statistics.ts` and `web/src/lib/statistics/**` while you work, W2 writes the page that mounts your components plus `web/src/components/statistics/format.ts`, and W4 writes the time selection card and the day table. Code against the signatures pinned in common.md; do not wait for their files and do not write them.

## Files you own

All new, under `web/src/components/statistics/`: `activity-heat.tsx`, `quota-headroom.tsx`, `plans-table.tsx`, `plan-detail.tsx`, `upkeep.tsx`, `coverage-notes.tsx`, `rate-card.tsx`, `states.tsx`, `statistics-lower.css`, and a `*.test.tsx` beside each component.

Read-only: everything else.

## Components

Export exactly the names and props common.md pins. Classes are prefixed `st-`; colours come from tokens only.

- **`ActivityHeat`**: a 7 by 24 grid from `view.heat.cells`, Monday first, one sequential hue (`--tone-executing` mixed into `--muted` with `color-mix`, stepped by `value / max`), an empty cell in `--muted`. Row labels are weekday names, column ticks at 00, 06, 12, 18. Each cell has a `title` with weekday, hour and duration. A cell whose weekday or hour is outside `view.selection` is drawn at reduced opacity. A sentence above names the busiest selected hour, and a scale legend names the darkest cell's duration. The grid has `role="img"` with a name, and a visually hidden table lists the five busiest cells.
- **`QuotaHeadroom`**: one small chart per provider in `view.quota` (never two providers on one axis): an SVG line of used percent over time on a 0 to 100 scale with a dashed 100% rule, the line breaking at every `reset` point. Beside each: median peak before reset, the count of windows at or above 90%, and the latest reading. A note says the figure is a level, so it follows the selected dates and ignores the weekday, hour and project selection. Renders a one-line empty note when a provider has fewer than two points.
- **`PlansTable`**: a `ledger` table sorted by `params.sort` and `params.dir`: last active date (`finishedAt`), plan name, project, share of the plan inside the selection, active hours, agent time, parallelism, the measure, cache hit, and a small phase bar. Every figure but the first three counts the selection only, and the line above the table says so. Column headers are buttons that set the sort (a second click flips the direction) and carry `aria-sort`. Ten rows, then a "Show all N plans" button. The plan name is a button with `aria-expanded` that sets `params.plan` through `onParams`; the open plan's `PlanDetail` renders directly under the table.
- **`PlanDetail({ id, client, onClose })`**: loads `client.plan(id)` and renders the finished-plan overview's own sections for it: `PlanKpis` and `TokenMix` (`web/src/components/plan-overview/plan-totals.tsx`), `PlanTimeline` (`plan-timeline.tsx`) and `ModelsTable` (`models-table.tsx`). They take `record` as a plain prop. Import `plan-overview.css` and `plan-overview-data.css` as `plan-overview-dialog.tsx` does, and wrap the sections in the container those sheets query (read the `@container` rules in `plan-overview.css` for the container name). Do not render `PlanOverviewDialog` itself: it is a locked dialog. Shows the plan id in mono, a Close button, a loading line, and an error line with Retry when the load fails (a 404 reads "This plan is no longer in the archive").
- **`Upkeep`**: one row per project in `view.upkeep`: name, a bar split by trigger (background, button, refinement) scaled to the largest project, and the total; a legend with each trigger's share. An empty note when there is none.
- **`CoverageNotes`**: the statements of the mockup's "What these numbers cover" card, without the sample-data line. The statement that hourly and daily token figures are estimates is required.
- **`RateCardPanel`**: a table with one row per model in `view.models` plus any model already in the card: four numeric inputs (input, cache write, cache read, output; dollars per million tokens), each with its own accessible name, and the model's cost for the current selection. Typing updates `rateCardAtom` through `parseRate`; a row with any empty field has no rate. A "Clear all rates" button, and the text "Kept in this browser only. Loom ships no price table." It ships with no default prices: the example values in the mockup are sample data and must not appear in code.
- **`states.tsx`**: `StatsEmpty`, `StatsError`, `StatsLoading`, `SkippedNotice`, with the copy of `States.dc.html`. `StatsError` shows the tokenized-link sentence when the error is a `StatisticsError` with `status` 401. `SkippedNotice` is one quiet line: how many archive files were skipped, and, when `truncated`, that only the newest 1000 plans are shown.

## Tests

Assert computed values and accessible names, never layout:

- heat: the busiest-hour sentence and the hidden table agree with a hand-built `cells`; a cell outside the selection carries the faded class;
- quota: two providers give two charts; a reset splits the line into two path segments;
- table: clicking a header calls `onParams` with the new sort, and again with the flipped direction; "Show all" reveals the rest; the plan button toggles `plan`;
- detail: a fake client's record renders the timeline region; a 404 shows the archive sentence;
- rate card: typing four numbers stores a rate; clearing one field removes it; no input has a preset value;
- states: the 401 sentence appears only for a 401.

## Invariants

- No import from `web/src/plan/**`.
- No price, rate or currency amount appears as a constant in code.
- Every chart has an accessible name and a text equivalent.

## Done

From `web/`:

```bash
node_modules/.bin/tsc -b --noEmit
node_modules/.bin/oxlint --deny-warnings
node_modules/.bin/oxfmt --check src/components/statistics
node_modules/.bin/vitest run src/components/statistics
```

`tsc` needs W1's and W2's files; if they are not there yet when you finish, say so and report the commands you could run. Report: files changed, each command's result, anything surprising.
