import { WORKING_CELL_SECS, type GlobalStats, type WorkingCells } from "@/api/statistics";
import { dateOf } from "@/lib/statistics/days";
import type { Lane } from "@/lib/statistics/params";
import { inSpan, type DaySpan, type Filters } from "@/lib/statistics/select";
import { placeAt, type Slice } from "@/lib/statistics/slices";

/// Agents working at once, from the plans' archived working series. Every series lies on one
/// grid of `WORKING_CELL_SECS` cells, so plans add cell by cell: within a plan a cell already
/// holds a maximum, across plans counts add per kind. A plan without a series is left out of
/// every figure here and only counted in `plans.withoutSeries`.

/// Agents of each kind; a kind outside the chosen lane is zero.
export interface AgentSplit {
  /// Main agents (Claude sessions running a stage).
  main: number;
  /// Claude subagents.
  subagent: number;
  /// Codex workers.
  codex: number;
  /// Agy workers.
  agy: number;
}

/// An `AgentSplit` with its sum.
export interface AgentCount extends AgentSplit {
  total: number;
}

/// One point of the chart: a stacked area by kind takes `mean` (or `peak`) per step.
export interface ConcurrencyStep {
  /// Epoch seconds at which the step begins. Steps of a day or more begin on local
  /// midnights, shorter ones on the same local clock times every day.
  at: number;
  /// The step's real length in seconds: `Concurrency.stepSecs`, less for the last step, and
  /// an hour more or less where a daylight-saving change falls inside it.
  secs: number;
  /// The busiest cell of the step by total (the earliest on a tie), with that cell's split;
  /// zeros when idle.
  peak: AgentCount;
  /// Agents on average over the whole step (agent-seconds over `secs`), by kind. Time
  /// outside the selection (an unselected hour or weekday) counts as no agents.
  mean: AgentCount;
}

/// The busiest cell of the selection.
export interface ConcurrencyPeak extends AgentCount {
  /// Epoch seconds at which the cell begins; the earliest cell on a tie.
  at: number;
  /// Plans with at least one agent working in that cell.
  plans: number;
}

/// Time spent at one level of concurrency, for a time-at-level bar.
export interface ConcurrencyLevel {
  /// Agents working at once, at least 1.
  agents: number;
  /// Seconds of the selection with exactly `agents` working.
  secs: number;
}

export interface Concurrency {
  /// The grid's cell length in seconds; every count below is per cell.
  cellSecs: number;
  /// The step actually used: the requested one rounded up to whole cells that divide a day
  /// (or to whole days), widened when the window would need more than `MAX_STEPS` steps.
  stepSecs: number;
  /// The window in steps, oldest first; empty for an empty window.
  steps: ConcurrencyStep[];
  /// Null when no agent worked in the selection.
  peak: ConcurrencyPeak | null;
  /// Mean agents over the cells with at least one working; null when there are none.
  meanWhileWorking: number | null;
  /// Seconds of the selection with at least one agent working.
  workingSecs: number;
  /// Ascending by `agents`, only the levels that occur: a level absent here took no time.
  levels: ConcurrencyLevel[];
  /// Selected plans with and without a working series, for "agents recorded for 6 of 18".
  plans: { withSeries: number; withoutSeries: number };
}

export interface ConcurrencyInput {
  data: GlobalStats;
  /// The selected slices (`selectSlices` over `eligibleSlices`): their plans are the selected
  /// plans, so the counts here agree with the page's.
  chosen: readonly Slice[];
  window: DaySpan;
  filters: Filters;
  lane: Lane;
  /// Wanted seconds per chart step.
  stepSecs: number;
}

/// Most steps one chart gets; a longer window widens the step. A ten-year window at one day
/// a step is 3660.
export const MAX_STEPS = 4096;

const CELL = WORKING_CELL_SECS;

/// A series with each cell's local day and clock slot (weekday * 24 + hour).
interface Placed {
  cells: WorkingCells;
  days: Int32Array;
  clock: Uint8Array;
}

const placements = new WeakMap<GlobalStats, (Placed | null)[]>();

/// Every plan's series placed in local time, once per payload: a control change re-reads it.
function placedSeries(data: GlobalStats): (Placed | null)[] {
  const known = placements.get(data);
  if (known) return known;
  const placed = data.plans.map(({ working }) => (working === null ? null : place(working)));
  placements.set(data, placed);
  return placed;
}

function place(cells: WorkingCells): Placed {
  const count = cells.main.length;
  const days = new Int32Array(count);
  const clock = new Uint8Array(count);
  for (let i = 0; i < count; i += 1) {
    const { day, weekday, hour } = placeAt(cells.start + i * CELL);
    days[i] = day;
    clock[i] = weekday * 24 + hour;
  }
  return { cells, days, clock };
}

/// The selected cells summed over plans, one slot per distinct cell.
class Slots {
  readonly index = new Map<number, number>();
  readonly at: number[] = [];
  readonly main: number[] = [];
  readonly subagent: number[] = [];
  readonly codex: number[] = [];
  readonly agy: number[] = [];
  readonly plans: number[] = [];

  add(at: number, counts: AgentSplit): void {
    let slot = this.index.get(at);
    if (slot === undefined) {
      slot = this.at.length;
      this.index.set(at, slot);
      this.at.push(at);
      this.main.push(0);
      this.subagent.push(0);
      this.codex.push(0);
      this.agy.push(0);
      this.plans.push(0);
    }
    this.main[slot] += counts.main;
    this.subagent[slot] += counts.subagent;
    this.codex[slot] += counts.codex;
    this.agy[slot] += counts.agy;
    this.plans[slot] += 1;
  }

  total(slot: number): number {
    return this.main[slot] + this.subagent[slot] + this.codex[slot] + this.agy[slot];
  }

  /// Whether `slot` has more agents than `than`, or as many and earlier; any slot beats -1.
  busier(slot: number, than: number): boolean {
    if (than < 0) return true;
    const [total, other] = [this.total(slot), this.total(than)];
    return total > other || (total === other && this.at[slot] < this.at[than]);
  }

  count(slot: number): AgentCount {
    const [main, subagent, codex, agy] = [
      this.main[slot],
      this.subagent[slot],
      this.codex[slot],
      this.agy[slot],
    ];
    return { main, subagent, codex, agy, total: main + subagent + codex + agy };
  }
}

/// Whether each of the 168 clock slots is selected.
function clockFlags(filters: Filters): boolean[] {
  return Array.from(
    { length: 168 },
    (_, k) => filters.weekdays[Math.floor(k / 24)] && filters.hours[k % 24],
  );
}

function selectedPlans(chosen: readonly Slice[]): Set<number> {
  const plans = new Set<number>();
  for (const slice of chosen) plans.add(slice.plan);
  return plans;
}

/// Adds each selected plan's cells that fall in the window and on a selected clock slot.
function collect(input: ConcurrencyInput, plans: Iterable<number>): Slots {
  const placed = placedSeries(input.data);
  const onClock = clockFlags(input.filters);
  // A lane counts the kinds of its own provider; "all" counts every kind.
  const claude = input.lane === "all" || input.lane === "claude" ? 1 : 0;
  const codex = input.lane === "all" || input.lane === "codex" ? 1 : 0;
  const agy = input.lane === "all" || input.lane === "agy" ? 1 : 0;
  const slots = new Slots();
  for (const plan of plans) {
    const series = placed[plan];
    if (!series) continue;
    const { cells, days, clock } = series;
    for (let i = 0; i < days.length; i += 1) {
      if (!inSpan(days[i], input.window) || !onClock[clock[i]]) continue;
      const counts = {
        main: cells.main[i] * claude,
        subagent: cells.subagent[i] * claude,
        codex: cells.codex[i] * codex,
        agy: cells.agy[i] * agy,
      };
      if (counts.main + counts.subagent + counts.codex + counts.agy > 0) {
        slots.add(cells.start + i * CELL, counts);
      }
    }
  }
  return slots;
}

const DAY_SECS = 86400;

/// `wanted` rounded up to a whole number of cells that either divides a day (a step then
/// repeats from every local midnight) or is a whole number of days.
function fitStep(wanted: number): number {
  let step = Math.max(1, Math.ceil(wanted / CELL)) * CELL;
  if (step >= DAY_SECS) return Math.ceil(step / DAY_SECS) * DAY_SECS;
  while (DAY_SECS % step !== 0) step += CELL;
  return step;
}

/// Local midnight of `day` plus `secs` on the wall clock, as epoch seconds.
function wallClock(day: number, secs: number): number {
  const date = dateOf(day);
  date.setSeconds(secs);
  return date.getTime() / 1000;
}

/// Where each step of `window` starts, and the window's end, as epoch seconds. Daily and longer
/// steps start on local midnights, shorter ones on multiples of the step from local midnight:
/// a day holds the same clock times whatever its length (a daylight-saving day is 23 or 25
/// hours, so its steps are not all `step` long). A clock time inside the skipped hour resolves
/// to the hour after it, and a repeat of an edge is dropped; a repeated hour is entered once.
function boundaries(window: DaySpan, step: number): number[] {
  const out: number[] = [];
  const stride = Math.max(1, step / DAY_SECS);
  const starts = Array.from({ length: Math.max(1, DAY_SECS / step) }, (_, k) => k * step);
  for (let day = window.from; day <= window.to; day += stride) {
    for (const secs of starts) {
      const at = wallClock(day, secs);
      if (out.length === 0 || at > out[out.length - 1]) out.push(at);
    }
  }
  if (out.length > 0) out.push(dateOf(window.to + 1).getTime() / 1000);
  return out;
}

/// The window's step boundaries and the step: the wanted one fitted to the clock and widened
/// when the window would need more than `MAX_STEPS` steps.
function axis(window: DaySpan, wanted: number): { edges: number[]; step: number } {
  const days = Math.max(0, window.to + 1 - window.from);
  let step = fitStep(Number.isFinite(wanted) ? wanted : CELL);
  if (Math.ceil((days * DAY_SECS) / step) > MAX_STEPS)
    step = fitStep((days * DAY_SECS) / MAX_STEPS);
  return { edges: boundaries(window, step), step };
}

/// The step holding the instant `at`, by its starting edge; the first or last when outside.
function stepAt(edges: readonly number[], at: number): number {
  let low = 0;
  let high = edges.length - 2;
  while (low < high) {
    const mid = (low + high + 1) >> 1;
    if (edges[mid] <= at) low = mid;
    else high = mid - 1;
  }
  return low;
}

const IDLE: AgentCount = { main: 0, subagent: 0, codex: 0, agy: 0, total: 0 };

function steps(slots: Slots, window: DaySpan, wanted: number): [number, ConcurrencyStep[]] {
  const { edges, step } = axis(window, wanted);
  const count = Math.max(0, edges.length - 1);
  const best = new Int32Array(count).fill(-1);
  const sums = new Float64Array(count * 4);
  for (let slot = 0; count > 0 && slot < slots.at.length; slot += 1) {
    const s = stepAt(edges, slots.at[slot]);
    if (slots.busier(slot, best[s])) best[s] = slot;
    sums[s * 4] += slots.main[slot];
    sums[s * 4 + 1] += slots.subagent[slot];
    sums[s * 4 + 2] += slots.codex[slot];
    sums[s * 4 + 3] += slots.agy[slot];
  }
  const out = Array.from({ length: count }, (_, s): ConcurrencyStep => {
    const secs = edges[s + 1] - edges[s];
    const [main, subagent, codex, agy] = [0, 1, 2, 3].map(
      (kind) => (sums[s * 4 + kind] * CELL) / secs,
    );
    return {
      at: edges[s],
      secs,
      peak: best[s] < 0 ? { ...IDLE } : slots.count(best[s]),
      mean: { main, subagent, codex, agy, total: main + subagent + codex + agy },
    };
  });
  return [step, out];
}

/// The busiest slot (earliest on a tie), the cells per level and the sum of totals.
function tally(slots: Slots): {
  peak: ConcurrencyPeak | null;
  levels: ConcurrencyLevel[];
  sum: number;
} {
  let top = -1;
  let sum = 0;
  const byLevel = new Map<number, number>();
  for (let slot = 0; slot < slots.at.length; slot += 1) {
    const total = slots.total(slot);
    sum += total;
    byLevel.set(total, (byLevel.get(total) ?? 0) + 1);
    if (slots.busier(slot, top)) top = slot;
  }
  const levels = [...byLevel]
    .sort(([a], [b]) => a - b)
    .map(([agents, cells]) => ({ agents, secs: cells * CELL }));
  const peak = top < 0 ? null : { ...slots.count(top), at: slots.at[top], plans: slots.plans[top] };
  return { peak, levels, sum };
}

/// Agents working at once over the selection. Linear in the selected plans' cells plus the
/// steps, so it can run on every control change.
export function concurrencyOf(input: ConcurrencyInput): Concurrency {
  const plans = selectedPlans(input.chosen);
  let withSeries = 0;
  for (const plan of plans) if (input.data.plans[plan]?.working) withSeries += 1;
  const slots = collect(input, plans);
  const [stepSecs, chart] = steps(slots, input.window, input.stepSecs);
  const { peak, levels, sum } = tally(slots);
  const working = slots.at.length;
  return {
    cellSecs: CELL,
    stepSecs,
    steps: chart,
    peak,
    meanWhileWorking: working === 0 ? null : sum / working,
    workingSecs: working * CELL,
    levels,
    plans: { withSeries, withoutSeries: plans.size - withSeries },
  };
}
