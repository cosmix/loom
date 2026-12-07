# W1: wire schema, client and the view model

Read `doc/plans/briefs/global-statistics/common.md` first; its Web surface section is your specification, signature for signature. You are a leaf worker: do the work yourself, spawn nothing.

## Files you own

- `web/src/api/statistics.ts`, `web/src/api/statistics.test.ts` (new)
- `web/src/api/schema.ts` (one field)
- `web/src/lib/statistics/**` except `statistics.contract.test.ts` (new directory)

Read-only: `web/src/api/fixtures/statistics.json`, the frozen contract tests, `web/src/api/config.ts`, `web/src/lib/tokens.ts`, `web/src/lib/model-color.ts`, `web/src/lib/quota.ts`.

## Steps

1. **`web/src/api/schema.ts`.** Add `project: z.string().nullish()` to `planStatsSchema` (near line 268). It is `.strict()`, so without this the dashboard rejects every status frame of a plan finished by the new binary. Nothing else in the file changes.

2. **`web/src/api/statistics.ts`.** Strict zod mirror of `GlobalStats` (common.md, Rust surface): `z.strictObject` throughout, a stage's `hours` as an array of `z.tuple([z.number().int(), z.tuple([n, n, n, n, n])])` with `n` a non-negative integer, `window` as `z.enum(["five-hour", "seven-day"])`, token objects through the existing `tokenUsageSchema`, `models` through `planModelStatsSchema`. Client: follow `createConfigClient` in `web/src/api/config.ts` (closure over `globalThis.fetch`, `cache: "no-store"`, `safeParse`). A non-2xx answer throws `StatisticsError` carrying `status`; a schema failure throws a plain `Error` naming the first failing path. `plan(id)` requests `/api/statistics/plans/${encodeURIComponent(id)}` and parses with `planStatsSchema`. Tests: the fixture parses; an extra key is refused; a 401 surfaces as `StatisticsError` with `status` 401; `plan` builds the encoded URL.

3. **`web/src/lib/statistics/params.ts`.** As pinned. `parseParams` accepts only the listed literals for each key; `range` accepts `7`, `30`, `90`, `365`, `all`. `from` and `to` are kept only as a pair of real calendar days (`2026-02-30` is malformed) with `from` not after `to`; otherwise both are null. `dow` and `hours` parse a comma-separated list of integers and inclusive `a-b` runs inside 0 to 6 and 0 to 23; any malformed part drops the whole key; the result is sorted and deduplicated, and a list naming every index becomes `[]`. `writeParams` writes runs back in the shortest form. A `project` value is kept only when it is 1 to 128 characters with no control character; `plan` only when it matches `^[A-Za-z0-9_-]{1,128}$`. Export `bucketFor(days: number): Bucket` (up to 45 days `day`, up to 200 `week`, else `month`) for the page to reset the bucket when a preset is chosen. Tests: round-trip of a non-default set including `from`, `to`, `dow` and `hours`; defaults are omitted; unrelated keys of `base` survive; every malformed value falls back; `toggleIndex` from `[]`, to all, and to none.

4. **`web/src/lib/statistics/rates.ts`.** As pinned. A rate is valid when all four numbers are finite and at least 0; `usageCost` returns `null` for a model with no valid rate. Export `parseRate(text: string): number | null` for the rate card inputs (empty or non-numeric is `null`, negative is `null`).

5. **`web/src/lib/statistics/view.ts`** and helpers beside it. Keep each file focused: `slices.ts` (flatten the payload once into slices carrying plan, stage, local day key, weekday, hour, phase seconds and token weight), `select.ts` (window, previous period, the selection predicate with switches to leave one filter out), `tokens.ts` (the stage share and plan share `g` of common.md's "Tokens follow the hours"), `profiles.ts` (calendar, the five per-day `series`, weekday and hour profiles, the day rows), `buckets.ts`, `heat.ts`, `quota.ts`, `findings.ts`, with `view.ts` composing them into `buildView`. `buildView` is pure: no `Date.now()`, no atoms, no storage except through `stickyModelColors`. Follow common.md's Semantics list exactly. Flatten once and aggregate in single passes: at the cap the payload holds tens of thousands of slices and a selection change must stay well under a frame budget of 50 ms. Details that list leaves to you:
   - A local day key is `dayKey(new Date(at * 1000))`. Step days with `setDate`, never by adding 86,400 seconds, so a daylight-saving change does not shift a day.
   - `phases` has one row per stage type present, in the order standard, integration-verify, knowledge, knowledge-distill, then any other alphabetically.
   - `models` aggregates by `(model, effort, lane)`.
   - Bucket labels use `Intl.DateTimeFormat` with the browser locale: a day as weekday, day and short month, a week as its first and last day, a month as short month and year. `selection.label` names the days, then the weekdays as runs (`Mon–Fri`, `every weekday` when all), then the hours as runs (`09:00–18:00`, `all day` when all).
   - `upkeep` drops rows with a trigger outside the three named ones.
   - Findings read like the mockup's (`Main.dc.html`, the `findings` array in its script) and never state a figure the view does not hold.

6. **Tests** (`web/src/lib/statistics/*.test.ts`, one per helper). Build small `GlobalStats` values in a `web/src/lib/statistics/test-data.ts` helper. Each of these has a test that a plausible wrong implementation fails:
   - the previous period is the one immediately before, not all earlier history, and keeps the weekday and hour selection;
   - `Delta.previous` is `null` for `"all"`, for `compare: false`, and for an empty previous period;
   - a weekday selection and an hour selection each count only the matching slices, for time and for tokens;
   - a stage's tokens split over its slices by executing seconds, and a selection covering the whole plan returns the plan's exact totals;
   - a plan active on two days is in both day rows and counted once in `kpis.plans`;
   - `series` is aligned with `calendar.days`, ignores the window, and its `selected` equals the matching KPI;
   - `calendar` ignores the window, `byWeekday` ignores `weekdays`, `byHour` ignores `hours`, and each honours the other filters;
   - `from` and `to` override the preset; the window of preset 7 holds today and the six days before;
   - a lane selection drops plans without usage in that lane and leaves time figures whole;
   - a deselected project stays in `view.projects` with `selected: false`;
   - `UNLABELLED` collects `project: null`;
   - day, week (Monday) and month boundaries, with a slice at 23:00 and one at 00:00 local;
   - heat cells land on the local weekday and hour and ignore the weekday and hour selection;
   - quota `medianPeak` and `tightWindows` over two resets;
   - a model keeps its colour when a filter removes another model.

   Set the time zone for boundary tests by constructing `now` and the plan times from local-time `Date` constructors, never by assuming UTC.

## Invariants

- `buildView` never returns `NaN` or `Infinity`: every division guards a zero denominator.
- Colour follows the model, never its rank.
- A model without a rate is never priced at zero silently: it is absent from totals and present in `unpriced`.

## Done

From `web/`:

```bash
node_modules/.bin/tsc -b --noEmit
node_modules/.bin/oxlint --deny-warnings
node_modules/.bin/oxfmt --check src/api src/lib/statistics
node_modules/.bin/vitest run src/api src/lib/statistics
```

The two frozen contract files import your modules through namespace imports; the tests in `statistics.contract.test.ts` must pass once you are done. Report: files changed, each command's result, anything in a frozen contract you believe is wrong, anything surprising.
