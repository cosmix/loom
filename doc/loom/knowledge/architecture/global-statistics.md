# Global Statistics

> Statistics view: reader, routes, wire fixture

## Overview

The dashboard's third view, `/statistics`, shows loom usage across every project on the machine: archived finished plans, quota history and the planner's summary cost ledger, all under the loom user directory (`~/.loom`, or `LOOM_HOME`). One request returns the whole dataset and the browser computes every figure from it, so no control waits on the server. The server keeps no cache. The reader is `loom/src/global_stats/`, the routes `loom/src/commands/status/web/statistics_api.rs`, the client `web/src/api/statistics.ts`, the view model `web/src/lib/statistics/` and the page `web/src/routes/statistics.tsx` with `web/src/components/statistics/` (lazy route in `web/src/router.tsx`, entry in `web/src/components/view-switch.tsx`). The page's heading is an `<h2>`; the header's `<h1>` stays the plan name. Every chart is hand-written SVG or CSS.

## Reader

`collect_global_stats(home)` never fails: an input it cannot read is left out or counted in `skipped`. `plan_record(home, id)` returns one record only when the id is 1 to 128 characters of `[A-Za-z0-9_-]` and the file of that name holds that exact id.

- **No-follow below the home.** The home itself may be a link; nothing below it may. The reader never opens `lock` (a live server token), `sessions/`, `kickoffs/`, `drafts/`, `claims/` or `attachments/` in a planning directory.
- **Archive** (`plan_stats/publish.rs::scan_archive`, also read by [`loom stats export`](stats-export.md) and the check ceiling's waiting figure): file names newest first, at most `MAX_PLANS` (1000, then `truncated`), 1 MiB each. A record under a name other than its id counts as unreadable, so a copy never counts a run twice. `read_record` refuses a record with a stage type, status or lane this build does not write, or a time outside `DISPLAYABLE_SECS` (years 1000 to 9999), then sanitizes strings and clamps counts to 2^53 - 1 (`plan_stats/sanitize.rs`).
- **Hours** (`global_stats/digest.rs`): each stage's phase spans are cut at UTC hour boundaries; an open span ends at the plan's end; a stage with no span gets one zero entry so its tokens have an hour. Stage extent comes from spans only ([mistake](../mistakes/plan-stats-phase-timing.md)). A record needing more than `MAX_RECORD_HOURS` (20,000) entries, or whose spans stack so that cutting them costs that much more, or that no longer fits `MAX_PAYLOAD_HOURS` (500,000, filled newest first), is left out whole and counted in `skipped.oversize`. A record is never cut: cutting kept the oldest hours and hid recent activity.
- **Quota** (`global_stats/quota.rs`): each planning directory holds a copy of the same account's readings, so readings sharing `(observed_at, window)` are one, then the highest per window per UTC hour is kept. Concatenating or summing the copies overstates use. `read_history` drops rows whose `observed_at` does not increase.
- **Upkeep** (`global_stats/upkeep.rs`): summary cost lines summed per (UTC hour, project, trigger, model).
- **Project join.** `PlanStatsRecord.project` (optional, skipped when absent) is `planning/runtime.rs::project_name` of the repository root; an upkeep row's project is the planning directory key without its `-<12 hex>` (`project_name_of_key`). Both are the sanitized directory name, so the page's project filter joins them. A record without one shows as "Unlabelled".

## Wire Contract and Frozen Fixture

`GlobalStats` (`global_stats/wire.rs`, `schema_version` 1) mirrors the strict zod `globalStatsSchema` (`web/src/api/statistics.ts`). Every field serializes, `Option` as `null`. `web/src/api/fixtures/statistics.json` pins both sides: `global_stats/contract_tests.rs` round-trips it through the Rust types, and the web tests parse it with the schema. The per-plan record `PlanStatsRecord` is schema 2 (the lane `agy` and the agy working column); the global wire stays at `schema_version` 1 although `WorkingCells` gained `agy`, because that shape is never stored and the same binary serves it. A field change edits the Rust type, the schema and the fixture together. The strict schema refuses the whole payload on one bad value, so every number and time forwarded from disk must be inside what the browser accepts ([mistake](../mistakes/web-dashboard.md#disk-values-the-browser-cannot-hold-blanked-the-statistics-page)).

## Routes and Access

`GET /api/statistics` returns the dataset; `GET /api/statistics/plans/<plan_id>` returns one full `PlanStatsRecord` (404 with a JSON error when absent), which `PlanDialog` (`components/statistics/plan-dialog.tsx`) renders with the finished-plan overview sections. A click anywhere on a plan's row sets the `plan` URL parameter; Close, Escape, an outside press and Back return focus to the plan's name button, or to the Plans heading when its row is not shown. `statistics_api.rs::gate` allows a missing `Origin` but refuses a disallowed one (403), and on a non-loopback bind requires the dashboard cookie (401). Statistics name every project and plan on the machine, so unlike `/api/status` they are not served to an unauthenticated remote reader. No body or warning names a path.

## Test Seam: Injected Statistics Home

`ServeOptions.stats_home` is `None` in production (`user_config::loom_user_dir()` resolved per request). A server test passes a scratch directory, because the user-config test redirect is per thread (`user_config/redirect.rs`) and does not reach the server's connection threads. Route tests live in `commands/status/web/statistics_contract_tests.rs` and `commands/status/web/tests/statistics.rs`; the test filter `commands::status::web::statistics` misses the second, so filter on `statistics`. The socket tests need a loopback bind (`LOOM_TEST_REQUIRE_SANDBOX_FREE=1` turns their skips into failures).

## View Model

`buildView(data, params, rates, now)` (`web/src/lib/statistics/view.ts`) computes the page; URL parameters (`params.ts`) hold every control, so a view can be bookmarked and Back works. The full semantics the contract tests pin:

- **Slice.** The unit of every figure is one `hours` entry of a stage, placed on the local day, weekday (Monday 0) and hour. In a half-hour zone a slice sits in the local hour holding the start of its UTC hour.
- **Tokens follow the hours.** The archive has tokens per stage, never per hour, so a stage's tokens spread over its slices by executing seconds (else all phase seconds, else evenly). A figure for part of a plan is an estimate and the page says so; a selection covering whole plans is exact.
- **Agent time** is contract, executing, adjudication and retry; waiting is shown but not counted. **Friction** is (adjudication + retry) / agent time.
- **Lane** limits token figures to that lane's models and drops a plan with no tokens in it; time figures stay whole.
- **Linked views.** Calendar, weekday bars and hour bars each leave out their own filter. Quota is the seven-day window, filtered by days only.
- **Day arithmetic** uses calendar-day ordinals (`days.ts`, `Date.UTC` of the local date), which is DST-safe and keeps a 48k-slice selection near 25 ms.

## Cost and Unpriced Models

Loom ships no price table. The measures are fresh tokens, weighted units (`COST_WEIGHT`) and cost at the operator's rates, kept in `localStorage` under `loom:stats-rates` (`rates.ts`). A model without a rate is left out of totals and named, never priced at zero. It stays in `view.models` with value 0, so any per-model cost must check `view.unpriced` first (`view.models[].cost` is `null` for it, which lets the rate card price in every measure). `view.unpriced` collects over every eligible slice, since calendar, bars and metric rows draw outside the selection. Formatting goes through `components/statistics/format.ts`: `selectionText` for selection totals (a dash only when nothing selected is priced), `measureText` for a day, bar, hour or plan (a zero is a dash while any rate is missing). See [mistake](../mistakes/web-dashboard.md#unpriced-usage-read-as-zero-in-three-review-rounds).

## Selection Controls

The selection panel (`components/statistics/controls.tsx`) is the control: its top row holds three charts the operator drags on, the daily strip (`date-strip.tsx`), weekday bars and hour bars (`profile-bars.tsx`), each with the selection band and two grips from `range-slider.tsx` drawn on the chart. A second row holds date shortcuts, measure, lane, project chips, Compare, Rate card and Reset. There is no separate time-selection card and no calendar view.

The weekday and hour grips may cross: a first grip after the second selects the run that wraps (21 and 3 give 21:00 to 04:00); covering the whole axis means "all". A one-position selection never becomes "all" by dragging one grip over the other: `moveEnd` steps over that position. `runsText` (`lib/statistics/labels.ts`) merges runs through the axis end only with `circular`, which `weekdayRuns` and `hourRuns` pass. Each bar group is one tab stop with roving focus (`useRovingBars`).

`selection-line.tsx` is the strip that sticks once the panel has scrolled out (`use-panel-out.ts`, an `IntersectionObserver`); it is hidden at rest. Its project tag and the panel chips read `params.projects`, so a chosen project with no slice in the window stays visible and removable.

The Model and effort table (`model-effort.tsx`) draws one row per model, effort and lane from `StatsView.effort`, with an agents column. Agents are whole-plan counts: an agent cannot be split by hour.

## Agents Working Series

`global_stats/working.rs` re-grids each archived plan's `working` series (main, subagent, codex and agy counts per bucket) to UTC-aligned 300 s cells by maximum and sends it as `PlanDigest.working`, `null` when the record has none. A plan's series is capped at `MAX_PLAN_CELLS` and the payload at `MAX_PAYLOAD_CELLS`, newest plans first; a series that is unsound or does not fit is dropped whole, the plan is kept, and `skipped.working` counts it.

The zod schema gives `working` and `skipped.working` defaults (`null`, 0), the only two optional fields on the wire, because the frozen `statistics.contract.test.ts` builds plans by hand without them. The server always writes both and the Rust contract test round-trips the fixture, so a server that drops either still fails a test.

`lib/statistics/concurrency.ts` adds the cells of the selected plans per kind and reports steps, peak, mean while working and time at each level. Step edges are built from local calendar days and wall-clock times, never by adding fixed seconds, so a daily column is one local day across a daylight-saving change. Only plans with a series count; the section states the coverage.

## Concurrent agent totals

The web completion sheet and copied summary use the archived working series for the whole plan. Peak agents is the largest sum of main sessions, subagents, Codex and Agy workers in one interval. Average agents excludes idle intervals. Missing history gives a dash on the sheet. The existing Statistics chart shows Peak and Usual while working at five-minute resolution, so estimates can differ.
