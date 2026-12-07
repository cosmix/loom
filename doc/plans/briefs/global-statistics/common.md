# Global statistics: shared contract

Every worker of the `global-statistics` stage reads this file in full before its own brief. It pins the interfaces workers share, so all of them start at once. Where this file and a worker brief differ, this file wins.

## What is being built

A `/statistics` page in the run dashboard (`loom status --web`) that shows an operator's loom usage across every project on the machine. One request reads the loom user directory (`~/.loom`, or `LOOM_HOME`), and the browser computes every figure from that one payload, so changing a control never waits on the server.

The page is built around a time selection: the operator picks a span of days, a set of weekdays and a set of hours, and every figure, chart and table counts only the activity inside that selection. The payload therefore carries activity per stage per hour.

Three stores feed it, all under the loom user directory:

| Store | Path under the loom user directory | What it gives |
| --- | --- | --- |
| Plan archive | `stats/plans/<plan_id>.json` | One `PlanStatsRecord` per finished plan: times, stages, phase spans, tokens per stage and per model |
| Quota history | `plan/<project key>/quota/history/<provider>.jsonl` | Account-wide used-percent readings; each project directory holds a copy of the same account's readings |
| Summary cost ledger | `plan/<project key>/summary-cost.jsonl` | Tokens the planner spent rebuilding summaries, per trigger and model |

Never read `plan/<project key>/lock` (it holds a live server token), `sessions/`, `kickoffs/`, `drafts/`, `claims/` or `attachments/`.

## Rust surface

New module `loom/src/global_stats/` (declared `mod global_stats;` in `loom/src/lib.rs`):

```rust
/// Reads the three stores under `home` and returns the page's dataset.
/// Never fails: an input that cannot be read is counted in `skipped`.
pub fn collect_global_stats(home: &Path) -> GlobalStats;

/// One archived record by id. `None` unless `plan_id` is 1 to 128 characters of
/// `[A-Za-z0-9_-]` AND a record with exactly that id exists and parses.
pub fn plan_record(home: &Path, plan_id: &str) -> Option<PlanStatsRecord>;
```

Wire types, all `#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]` with `#[serde(deny_unknown_fields)]`. Every field is always serialized (`Option` as `null`, never skipped), so the fixture round-trips exactly.

```rust
pub struct GlobalStats {
    pub schema_version: u32,            // 1
    pub generated_at: DateTime<Utc>,
    pub plans: Vec<PlanDigest>,         // newest first by ended_at, at most MAX_PLANS = 1000
    pub truncated: bool,                // true when the archive held more than MAX_PLANS records
    pub skipped: Skipped,
    pub quota: Vec<QuotaSeries>,        // providers in the order claude, codex; a provider with no points is omitted
    pub upkeep: Vec<UpkeepRow>,         // sorted by (at, project, trigger, model)
}
pub struct Skipped { pub unreadable: u32, pub oversize: u32, pub unsupported: u32 }
pub struct PlanDigest {
    pub plan_id: String,
    pub plan_name: String,
    pub project: Option<String>,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub wall_secs: i64,
    pub execution_secs: i64,
    pub stages: Vec<StageDigest>,
    pub models: Vec<ModelStats>,        // the record's own type, unchanged
}
pub struct StageDigest {
    pub stage_type: String,
    pub status: String,
    pub execution_secs: i64,
    pub tokens: TokenUsage,
    pub phase_secs: PhaseSecs,          // the stage's totals; equal to the column sums of `hours`
    pub hours: Vec<(i64, [i64; 5])>,    // (start of a UTC hour in epoch seconds, seconds inside it per phase in the order
                                        //  contract, executing, adjudication, retry, waiting), ascending, at least one entry
}
pub struct PhaseSecs { pub contract: i64, pub executing: i64, pub adjudication: i64, pub retry: i64, pub waiting: i64 }
pub struct QuotaSeries { pub provider: String, pub plan: Option<String>, pub points: Vec<QuotaPoint> }
pub struct QuotaPoint { pub at: i64, pub window: String /* "five-hour" | "seven-day" */, pub used_percent: f64, pub reset: bool }
pub struct UpkeepRow { pub project: String, pub at: i64 /* start of a UTC hour, epoch seconds */, pub trigger: String, pub model: Option<String>, pub tokens: TokenUsage }
```

Rules the reader follows:

- **Archive.** List `stats/plans` without following symlinks and read each `*.json` with the bounded no-follow reader, 1 MiB cap. A file that is a symlink, is not a regular file, is not valid UTF-8 or does not parse counts as `unreadable`; one over the cap as `oversize`; one with an unknown `schema_version` as `unsupported`. Sort file names descending (they start with the run's UTC timestamp) and stop after `MAX_PLANS`.
- **Phase seconds.** Sum each phase's spans per stage. A span with `ended_at: null` ends at the record's `ended_at`. Never use `completed_at - started_at` (see `doc/loom/knowledge/mistakes/plan-stats-phase-timing.md`).
- **Stage hours.** Split every span of every phase at UTC hour boundaries and sum seconds per `(hour, phase)` for the stage. A span from 10:50 to 11:20 gives 600 seconds in the 10:00 entry and 1200 in the 11:00 entry. A stage without any span gets one all-zero entry at the hour holding the record's `ended_at`, so its tokens have an hour to belong to.
- **Quota.** For every directory under `plan/`, read both providers' history. Merge per provider: readings with the same `(observed_at, window kind)` are one reading. Then keep, per provider and window kind, the highest `used_percent` in each UTC hour. `reset` is true on the first kept point whose `resets_at` is more than 300 seconds after the previous kept point's. `plan` is the newest reading's plan label.
- **Upkeep.** For every directory under `plan/` that has `summary-cost.jsonl`, sum tokens per `(project, UTC hour, trigger, model)`. `project` is the directory name without its trailing `-<12 hex>`.
- **Project name.** A plan's `project` and an upkeep row's `project` use the same sanitised directory name, so the page's project filter joins them.

`ServeOptions` (`loom/src/commands/status/web/`) gains `pub stats_home: Option<PathBuf>`: `None` resolves `crate::user_config::loom_user_dir()` per request; a test passes a scratch directory, because the user-config test redirect is per thread and does not reach the server's threads.

Dashboard routes, in `loom/src/commands/status/web/`:

| Request | Response |
| --- | --- |
| `GET /api/statistics` | 200, `application/json; charset=utf-8`, the `GlobalStats` JSON |
| `GET /api/statistics/plans/<plan_id>` | 200 with the full `PlanStatsRecord` JSON; 404 with a JSON error body when `plan_record` returns `None` |
| Either, on a non-loopback bind without the dashboard cookie | 401 with the JSON error body the config POST uses |
| Either, with a disallowed `Origin` | 403 |

Statistics span every project on the machine, so unlike `/api/status` they are not served to an unauthenticated remote reader.

`PlanStatsRecord` gains `pub project: Option<String>` with `#[serde(default, skip_serializing_if = "Option::is_none")]`. Records archived before the field exists keep parsing, and a record without a project serializes as before, so the existing plan-stats fixtures do not change. `PlanDigest.project` is a separate field and always serializes.

## Fixture

`web/src/api/fixtures/statistics.json` is written by the contract session and frozen. It is a `GlobalStats` value with 3 plans (two projects and one `"project": null`), one plan with two stages, one stage whose `hours` has three entries spanning two UTC days, a `quota` series for `claude` with 4 points including one `reset: true`, and 2 `upkeep` rows. The Rust contract deserializes it and re-serializes it to an equal `serde_json::Value`; the web contract parses it with the strict schema. Neither side edits it.

## Web surface

All new code lives outside `web/src/plan/**` (the dashboard bundle forbids importing it). Import `z` from `@/api/zod`. No TypeScript parameter properties (`erasableSyntaxOnly`).

```ts
// web/src/api/statistics.ts
export const globalStatsSchema;                 // strict zod mirror of GlobalStats
export type GlobalStats; export type PlanDigest; export type StageDigest; export type QuotaSeries; export type UpkeepRow;
export class StatisticsError extends Error { status: number }
export interface StatisticsClient {
  load(signal?: AbortSignal): Promise<GlobalStats>;            // GET /api/statistics, cache: "no-store"
  plan(id: string, signal?: AbortSignal): Promise<PlanStats>;  // GET /api/statistics/plans/<id>
}
export function createStatisticsClient(deps?: { fetch?: typeof fetch }): StatisticsClient;
// The default calls globalThis.fetch inside a closure at call time, as createConfigClient does.

// web/src/lib/statistics/params.ts
export type Range = 7 | 30 | 90 | 365 | "all";
export type Bucket = "day" | "week" | "month";
export type Unit = "tokens" | "weighted" | "cost";
export type Lane = "all" | "claude" | "codex";
export type SortKey = "finished" | "name" | "project" | "share" | "hours" | "agent" | "parallel" | "value" | "cacheHit";
export interface StatsParams {
  range: Range;                       // the preset; used when `from` and `to` are null
  from: string | null;                // first local calendar day, "YYYY-MM-DD", inclusive
  to: string | null;                  // last local calendar day, inclusive; `from` and `to` are both set or both null
  weekdays: readonly number[];        // 0 is Monday; ascending; empty means every weekday
  hours: readonly number[];           // local hours 0 to 23; ascending; empty means every hour
  bucket: Bucket; unit: Unit; lane: Lane;
  projects: readonly string[];        // empty means every project
  compare: boolean; sort: SortKey; dir: "asc" | "desc";
  plan: string | null;                // the plan whose breakdown is open
}
export const DEFAULT_PARAMS: StatsParams; // range 30, from null, to null, weekdays [], hours [], bucket "day", unit "tokens", lane "all", projects [], compare true, sort "finished", dir "desc", plan null
export function parseParams(search: URLSearchParams): StatsParams;   // any unknown or malformed value falls back to its default
export function writeParams(params: StatsParams, base?: URLSearchParams): URLSearchParams;
// Keys: range, from, to, dow, hours, bucket, unit, lane, project (repeated), compare ("0" when off), sort, dir, plan.
// `dow` and `hours` are comma-separated values and inclusive runs: "0-4", "9-17", "0,2,4", "22-23,0-5".
// Omits every key that equals its default and keeps every other key of `base` (the shell owns `settings`).
export function dayKey(date: Date): string;                           // the local calendar day of `date` as "YYYY-MM-DD"
export function toggleIndex(list: readonly number[], index: number, size: number): number[];
// Toggles one weekday or hour in an "empty means all" list: from [] it returns every index but `index`;
// a result that would hold all `size` indexes, or none, is returned as [].

// web/src/components/statistics/format.ts (owned by W2, used by W3)
export function formatValue(unit: Unit, value: number | null): string;      // tokens and weighted through compactTokens, cost as dollars, null as "—"
export function formatShare(fraction: number | null): string;               // 0..1 to "42%", null as "—"
export function formatDelta(delta: Delta, kind: "relative" | "points"): { text: string; direction: "up" | "down" | "flat" } | null;

// Section components. Each takes the view and nothing global; W2 mounts all of them in this order.
// W2: Controls, KpiBand, Findings, UsageChart, PhaseBreakdown, ModelMix
// W4: TimeSelection, MetricStrip, DayTable
// W3: ActivityHeat, QuotaHeadroom, PlansTable, PlanDetail, Upkeep, CoverageNotes, RateCardPanel, StatsEmpty, StatsError, StatsLoading, SkippedNotice
export function TimeSelection(props: { view: StatsView; params: StatsParams; onParams: (next: StatsParams) => void }): JSX.Element;
export function MetricStrip(props: { view: StatsView; params: StatsParams; onParams: (next: StatsParams) => void }): JSX.Element;
export function DayTable(props: { view: StatsView; params: StatsParams; onParams: (next: StatsParams) => void }): JSX.Element;
export function ActivityHeat(props: { view: StatsView }): JSX.Element;
export function QuotaHeadroom(props: { view: StatsView }): JSX.Element;
export function PlansTable(props: { view: StatsView; params: StatsParams; onParams: (next: StatsParams) => void; client: StatisticsClient }): JSX.Element;
export function Upkeep(props: { view: StatsView }): JSX.Element;
export function CoverageNotes(): JSX.Element;
export function RateCardPanel(props: { view: StatsView; onClose: () => void }): JSX.Element;   // reads and writes rateCardAtom
export function StatsEmpty(): JSX.Element;
export function StatsError(props: { error: StatisticsError | Error; onRetry: () => void }): JSX.Element;
export function StatsLoading(): JSX.Element;
export function SkippedNotice(props: { view: StatsView }): JSX.Element;      // renders nothing when coverage.skipped is 0 and truncated is false

// web/src/lib/statistics/rates.ts
export interface Rate { input: number; cache_write: number; cache_read: number; output: number } // dollars per million tokens
export type RateCard = Readonly<Record<string, Rate>>;               // keyed by model id
export const rateCardAtom;                                           // atomWithStorage<RateCard>("loom:stats-rates", {}, undefined, { getOnInit: true })
export function usageCost(model: string, tokens: TokenUsage, rates: RateCard): number | null; // null when the model has no rate

// web/src/lib/statistics/view.ts
export const UNLABELLED = "Unlabelled";
export type Phase = "contract" | "executing" | "adjudication" | "retry" | "waiting";
export interface Delta { current: number; previous: number | null }
export interface StatsView {
  window: { from: Date; to: Date; days: number; preset: Range | null };   // local midnights of the first and last selected day; preset null when from/to are set
  selection: { weekdays: boolean[]; hours: boolean[]; label: string };    // 7 and 24 flags; label like "5 Nov – 4 Dec · Mon–Fri · 09:00–18:00"
  coverage: { plans: number; activeHours: number; projects: number; firstActive: Date | null; skipped: number; truncated: boolean };
  projects: { name: string; plans: number; selected: boolean }[];
  unit: Unit; unitLabel: string; unpriced: string[];
  kpis: { plans: Delta; agentSecs: Delta; activeHours: number; parallel: number; value: Delta; perHour: Delta; cacheHit: Delta; friction: Delta };
  findings: { tag: string; lead: string; rest: string }[];
  calendar: { days: { date: string; weekday: number; value: number; inWindow: boolean }[]; max: number };  // oldest first, whole weeks
  series: { key: "value" | "agent" | "plans" | "friction" | "cacheHit"; label: string; values: number[]; max: number; selected: number }[];  // one value per calendar day, aligned with calendar.days
  byWeekday: { value: number; selected: boolean }[];                      // 7, Monday first
  byHour: { value: number; selected: boolean }[];                         // 24
  days: { date: string; weekday: number; plans: number; activeHours: number; agentSecs: number; value: number; byModel: { model: string; value: number }[]; cacheHit: number | null; friction: number | null; topModel: string | null }[];  // newest first
  buckets: { start: Date; end: Date; label: string; plans: number; total: number; byModel: { model: string; value: number }[] }[];
  models: { model: string; effort: string | null; lane: "claude" | "codex"; value: number; share: number; cacheHit: number | null; color: string }[];
  kinds: Record<keyof TokenUsage, number>;
  phases: { stageType: string; secs: Record<Phase, number> }[];
  phaseTotals: Record<Phase, number>;
  heat: { cells: number[][]; max: number; peak: { day: number; hour: number } | null };
  quota: { provider: string; plan: string | null; points: { at: number; usedPercent: number; reset: boolean }[]; medianPeak: number | null; tightWindows: number; latest: number | null }[];
  plans: { id: string; name: string; project: string; finishedAt: Date; share: number; activeHours: number; agentSecs: number; parallel: number; value: number | null; cacheHit: number | null; phaseSecs: Record<Phase, number> }[];
  upkeep: { project: string; byTrigger: Record<"background" | "button" | "refinement", number>; total: number }[];
}
export function buildView(data: GlobalStats, params: StatsParams, rates: RateCard, now: Date): StatsView;
```

Semantics every worker relies on:

- **Slice.** The unit of every figure is one entry of a stage's `hours`: a stage, an hour and five phase-second counts. A slice's local day, weekday (Monday is 0) and hour come from `new Date(at * 1000)`. In a time zone with a half-hour offset a slice sits in the local hour that holds the start of its UTC hour.
- **Window.** With `from` and `to` null, the window is the last `range` local days ending today, today included; `"all"` runs from the day of the oldest slice to today. With `from` and `to` set, the window is those days, and `window.preset` is null.
- **Selection.** A slice is selected when its local day is in the window, its weekday is in `weekdays` (or `weekdays` is empty), its hour is in `hours` (or `hours` is empty), and its plan's project is selected. A plan is in the selection when at least one of its slices is.
- **Agent time.** The selected seconds in the phases contract, executing, adjudication and retry. Waiting is shown in the phase figures and is not agent time. `activeHours` counts distinct local `(day, hour)` cells holding selected agent time; `parallel` is `agentSecs / (activeHours * 3600)`, 0 without active hours.
- **Tokens follow the hours.** A stage records tokens for the whole stage. Each slice of a stage has a weight: its executing seconds; if the stage has no executing seconds at all, the sum of its five phases; if that is also 0, 1. A stage's selected share is its selected weight over its total weight. A plan's token share `g` is the sum over stages of `(input + cache_write + cache_read + output) * selected share`, over the same sum without the share (when that total is 0, the plan's selected share of agent time). Every token figure of the plan in the selection, per model and per kind, is the plan's `models` usage times `g`. So hourly and daily token figures are estimates, and a selection that covers a whole plan gives its exact totals.
- **Project.** A digest with `project: null` belongs to `UNLABELLED`. `view.projects` lists every project that has a slice in the window, whatever the project selection, so a deselected project stays visible as a chip.
- **Lane.** With a lane selected, token figures count only that lane's models, and a plan with no usage in the lane leaves the selection. Time figures stay whole.
- **Value.** `tokens`: `input + cache_write + output`. `weighted`: `COST_WEIGHT` from `web/src/lib/tokens.ts`. `cost`: `usageCost` summed over models that have a rate; a model without one is left out of every total and named once in `view.unpriced`. A plan row's `value` is `null` only in `cost` when none of its models has a rate. `perHour` is value over `activeHours`.
- **Friction.** `(adjudication + retry) / agentSecs`, 0 when `agentSecs` is 0. `cacheHit` is `cache_read / (cache_read + input + cache_write)`.
- **Previous period.** The window of the same number of days immediately before `window.from`, with the same weekdays, hours, projects and lane. `Delta.previous` is `null` when `compare` is false, when the preset is `"all"`, or when the previous period holds no selected slice.
- **Linked views.** The three views of the time selection each leave out their own filter, so the operator sees what a different choice would give. `calendar` covers whole weeks from the Monday on or before the earlier of `window.from` and the day 13 weeks before today, to today (53 weeks at most, the newest kept), and its values apply the weekday, hour, project and lane selection to every day, with `inWindow` marking the window. `series` holds five metrics per calendar day under the same rule as `calendar` (the measure, agent seconds, plans active, friction and cache hit as fractions), each with its figure for the current selection in `selected`. `byWeekday` applies the window and the hours, and ignores `weekdays`. `byHour` applies the window and the weekdays, and ignores `hours`. All three are in the current measure.
- **Days.** One row per day of the window whose weekday is selected, newest first, each counting only the selected hours. A plan active on two days appears in both rows' `plans`.
- **Buckets.** Local time, over the window. A day starts at local midnight, a week on Monday, a month on the first. Buckets run oldest first and include empty ones.
- **Heat.** `cells[day][hour]`, Monday is day 0, local time, agent seconds, from every slice in the window with the project selection applied and the weekday and hour selection ignored; `view.selection` tells the component which cells to fade. `peak` is the largest selected cell.
- **Quota.** The seven-day window only, limited to the window's days, never filtered by weekday, hour, project or lane (it is a level, not a flow). `medianPeak` is the median of the last reading before each reset plus the latest reading; `tightWindows` counts those at or above 90.
- **Upkeep.** A row is placed by `at` like a slice and follows the window, weekdays, hours and projects.
- **Plans.** One row per plan in the selection. `share` is the plan's selected agent seconds over its total agent seconds; every other figure counts the selection only. `finishedAt` is the plan's `ended_at`.
- **Colour.** `models[].color` comes from `stickyModelColors` in `web/src/lib/model-color.ts`, called with the model ids of the whole payload sorted by name, so a filter never repaints a model.
- **Copy the contracts read.** The dashboard header is not changed by this work, apart from the new view-switch entry, and it already holds the document's `<h1>` (the plan name). The page's heading is an `<h2>` reading `Statistics`. The coverage line under it starts `<plans> plans active across <hours> hours` (for example `3 plans active across 7 hours`; `1 plan`, `1 hour` in the singular), counted over the current selection. The KPI band is a `role="group"` named `Totals`.
- **Findings.** At most three, each computed from the view: friction against the previous period, the model with the largest share of value, and the busiest selected heat cell with the parallelism. A finding whose inputs are zero is left out.

How the operator changes the selection (every change goes through `onParams`, so it lands in the URL):

| Gesture | Effect on the parameters |
| --- | --- |
| A range preset (7 days, 30 days, 90 days, 1 year, All) | `range` set, `from` and `to` null |
| Drag a handle of the range slider under any metric row | The left handle sets `from`, the right handle sets `to`, each to the calendar day under it; a handle cannot pass the other. Every row's slider shows the same two positions |
| Drag the filled span between a slider's handles | Both ends move by the same number of steps, so the range keeps its length; it stops at either end of the track. This holds for the date, weekday and hour sliders |
| Drag a handle of the slider under the weekday chart | `weekdays` set to the run between the two handles, `[]` when it covers all seven |
| Drag a handle of the slider under the hour chart | `hours` set to the run between the two handles, `[]` when it covers all 24 |
| Click a weekday (control bar or the weekday bars) | `toggleIndex(weekdays, index, 7)` |
| The "Mon–Fri" preset | `weekdays` `[0,1,2,3,4]`; a second click clears it |
| Click an hour bar | `toggleIndex(hours, index, 24)` |
| An hour preset (All day, 09–18, 18–24, 00–06) | `hours` set to that run, or `[]` |
| Click a bar of the usage chart | `from` and `to` set to that bucket's first and last day, `bucket` set to `day` |
| Click a row of the day table | `from` and `to` set to that day |
| "Reset selection" | `from`, `to` null, `range` 30, `weekdays`, `hours`, `projects` empty, lane `all` |

## Design reference

`doc/plans/mockups/global-statistics/Main.dc.html` and `States.dc.html` are the design. They are self-contained HTML: the markup and the `<style>` block show structure, spacing and copy, and the script shows each computation. Read them as a specification; they are not production code and must not be imported.

Rules the page follows:

- It uses the dashboard's existing tokens and faces (`--background`, `--card`, `--border`, `--muted-foreground`, `--primary`, `--tone-*`, `--stat-*`, `--ledger-rule`, `--ledger-head-rule`), never a literal colour, and works in all seven themes.
- New CSS is plain CSS in files beside the components, classes prefixed `st-`. Chrome is sentence case in the sans face; uppercase only through the existing `eyebrow` utility; mono only for ids.
- Phase colours: executing `--tone-executing`, contract `--tone-contract`, adjudication `--tone-warning`, retry `--tone-blocked`, waiting `--tone-dimmed`. Token kinds: the `--stat-*` tokens `plan-totals.tsx` uses. Models: `view.models[].color`.
- Every chart is hand-written SVG or CSS, as the existing ones are. No chart library is added.
- Controls are real `<button>` elements with `aria-pressed`, at least 36 px tall. A weekday bar and an hour bar are `<button aria-pressed>` too, named with their label and their value (their size follows the grid; the control-bar presets give the same selections at full target size), and every one is reachable and operable from the keyboard. A range slider is two native `<input type="range">` elements over one track, each with its own accessible name and an `aria-valuetext` giving the date, weekday or hour, so arrow keys move a handle one step. When a weekday or hour selection is not one run (set by clicking bars), its slider's handles sit on the first and last selected index.
- The calendar is a display, never a control: it shows the selected dates and has no click or drag behaviour, because the sliders, presets, bars and day rows already set the dates. It encodes value in one sequential hue, light to dark (`--tone-executing` mixed into `--muted`), and marks the window with an outline, never with a second hue. A weekday or hour that is left out is drawn in `--tone-dimmed`. Every chart has an accessible name and a text equivalent (a legend with figures, or a table). A bar is focusable and shows the same readout on focus as on hover. Identity never rests on colour alone.
- Numbers use `font-variant-numeric: tabular-nums`. Reuse `compactTokens` (`web/src/lib/tokens.ts`) and `formatSpan` (`web/src/components/plan-overview/plan-math.ts`).
- The page works at 320 px: control groups wrap, cards stack, tables scroll inside their own box.

## Rules for every worker

- Touch only the files your brief lists. Never run `git`. Never read or write a `.loom/` path.
- Record a mistake or a decision with `loom memory note` when it happens; never use Claude Code auto-memory.
- Rust: production files at most 400 lines and functions at most 50 after `cargo fmt`; leave a 10% margin. Do not add or raise a row in `loom/maintainability-baseline.txt`. A CLI placeholder in a rustdoc comment goes in backticks.
- Web: format with `web/node_modules/.bin/oxfmt <paths>`; run tests from `web/` with `node_modules/.bin/vitest run <paths>`.
- The contract files and the fixture are frozen. Never edit `loom/src/global_stats/contract_tests.rs`, `loom/src/commands/status/web/statistics_contract_tests.rs`, `web/src/lib/statistics/statistics.contract.test.ts`, `web/src/routes/statistics.contract.test.tsx` or `web/src/api/fixtures/statistics.json`. Report a contract you believe is wrong to the orchestrator.
- No text anywhere mentions an AI system.
