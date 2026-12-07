# W4: the time selection card, the metric rows with sliders and the day table

Read `doc/plans/briefs/global-statistics/common.md` first, then open `doc/plans/mockups/global-statistics/Main.dc.html`: the cards "Pick the time you want to look at", "Narrow the dates on any metric" and "Day by day" are yours, with their markup, `<style>` rules (`.cal`, `.cd`, `.prof`, `.pb`, `.mrow`, `.mbars`, `.rs`, `.rsl`) and copy. You are a leaf worker: do the work yourself, spawn nothing.

W1 writes `web/src/lib/statistics/**` while you work and W2 writes the page that mounts your components plus `web/src/components/statistics/format.ts`. Code against the signatures pinned in common.md; do not wait for their files and do not write them.

## Files you own

All new, under `web/src/components/statistics/`: `time-selection.tsx`, `calendar-days.tsx`, `profile-bars.tsx`, `metric-strip.tsx`, `range-slider.tsx`, `day-table.tsx`, `statistics-selection.css`, and a `*.test.tsx` beside each component.

Read-only: everything else.

## Components

Export `TimeSelection`, `MetricStrip` and `DayTable` with exactly the props common.md pins; the others are yours to shape. Every change to the selection goes through `onParams` with the effect common.md's gesture table states. Classes are prefixed `st-`; colours come from tokens only.

- **`TimeSelection`**: one card holding three linked views and a line stating the selection (`view.selection.label`).
  - `CalendarDays` (`calendar-days.tsx`): `view.calendar.days` as a grid of seven rows (Monday first) flowing by column, one cell per day with a `title` giving weekday, date and value. Fill is one sequential hue stepped by `value / max`; a day in the window carries an outline; a day whose weekday is left out is dimmed. It is a display and has no click, drag or focus behaviour: the grid is `role="img"` named with the selected dates, and the day table is its text equivalent.
  - `ProfileBars` (`profile-bars.tsx`), used twice: seven weekday bars from `view.byWeekday` and 24 hour bars from `view.byHour`. Each bar is a `<button aria-pressed>` named with its label and value; height is `value / max`; a bar that is left out is drawn in `--tone-dimmed`. A click toggles through `toggleIndex`. Under each set of bars sits a `RangeSlider` over its 7 or 24 indexes: its handles sit on the first and last selected index, and moving one sets the selection to the run between the handles (`[]` when the run covers everything).
- **`MetricStrip`**: one row per entry of `view.series`: the label, the figure for the selection (`selected`, formatted for its kind: the measure through `formatValue`, seconds through `formatSpan`, a count, a share through `formatShare`), the daily peak, a bar per calendar day with days outside the window faded, and under the bars a `RangeSlider`. The bars are `role="img"` with a name; the row's text gives the figures.
- **`RangeSlider`** (`range-slider.tsx`): `RangeSlider({ steps, from, to, label, onChange })` where `steps` is the text of each position (a date for the metric rows, a weekday name, an hour like `09:00`) and `from`, `to` and `onChange(from, to)` are indexes into it. Two native `<input type="range">` over one track (the mockup's `.rs` and `.rsl` rules: the inputs ignore pointer events, their thumbs take them), `min` 0, `max` `steps.length - 1`, `step` 1, each with an accessible name ("First <label>", "Last <label>") and `aria-valuetext` giving the step's text. A filled span between the thumbs shows the range and is itself draggable with pointer events (pointer capture, `cursor: grab`): dragging it moves both ends by the same number of steps, clamped at the ends of the track, so the range keeps its length. From the keyboard the same move is Page Up and Page Down on either handle, which shift both ends one step. The left handle cannot pass the right one and the reverse. It reports the new pair on every input event, so the page follows the drag.
- **`DayTable`**: a `ledger` table from `view.days`: day and weekday, plans active, active hours, agent time, the measure, a bar split by model scaled to the busiest listed day, cache hit, friction, top model. Ten rows, then a "Show all N days" button. The day is a `<button>` that sets `from` and `to` to it. A day without activity shows `—` in every figure.

## Tests

Assert computed values, accessible names and the parameters passed to `onParams`, never layout:

- calendar: the grid's accessible name states the selected dates; it holds no button;
- profile bars: clicking Wednesday from "all" gives the six other weekdays; clicking the last left-out weekday returns `[]`; moving the hour slider's handles to 9 and 17 gives hours 9 to 17, and back to 0 and 23 gives `[]`;
- slider: changing the left input reports the new `from` and leaves `to`; a left value past the right one is clamped; both inputs carry the step's text in `aria-valuetext`; a drag of the span by three steps reports `from + 3` and `to + 3`, and a drag past the end stops with the length unchanged;
- metric strip: five rows, each with a slider showing the same two positions; a change on the third row's slider calls `onParams` once with the new `from`;
- day table: a row click sets `from` and `to` to that day; "Show all" reveals the rest.

## Invariants

- No import from `web/src/plan/**`.
- Every interactive element is a `<button>` or an `<input>`; none is a `div` with a handler.
- The calendar and the bars use one hue for value; the window and a left-out state never rely on a second hue alone.

## Done

From `web/`:

```bash
node_modules/.bin/tsc -b --noEmit
node_modules/.bin/oxlint --deny-warnings
node_modules/.bin/oxfmt --check src/components/statistics
node_modules/.bin/vitest run src/components/statistics
```

`tsc` needs W1's and W2's files; if they are not there yet when you finish, say so and report the commands you could run. Report: files changed, each command's result, anything surprising.
