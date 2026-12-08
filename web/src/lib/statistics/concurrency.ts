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
}

/// An `AgentSplit` with its sum.
export interface AgentCount extends AgentSplit {
  total: number;
}

/// One point of the chart: a stacked area by kind takes `mean` (or `peak`) per step.
export interface ConcurrencyStep {
  /// Epoch seconds at which the step begins. Steps follow one another from local midnight
  /// at the start of the window's first day.
  at: number;
  /// The step's length in seconds: `Concurrency.stepSecs`, less for the last step.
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
  /// The step actually used: the requested one rounded up to whole cells, widened when the
  /// window would need more than `MAX_STEPS` steps.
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
  readonly plans: number[] = [];

  add(at: number, main: number, subagent: number, codex: number): void {
    let slot = this.index.get(at);
    if (slot === undefined) {
      slot = this.at.length;
      this.index.set(at, slot);
      this.at.push(at);
      this.main.push(0);
      this.subagent.push(0);
      this.codex.push(0);
      this.plans.push(0);
    }
    this.main[slot] += main;
    this.subagent[slot] += subagent;
    this.codex[slot] += codex;
    this.plans[slot] += 1;
  }

  total(slot: number): number {
    return this.main[slot] + this.subagent[slot] + this.codex[slot];
  }

  /// Whether `slot` has more agents than `than`, or as many and earlier; any slot beats -1.
  busier(slot: number, than: number): boolean {
    if (than < 0) return true;
    const [total, other] = [this.total(slot), this.total(than)];
    return total > other || (total === other && this.at[slot] < this.at[than]);
  }

  count(slot: number): AgentCount {
    const [main, subagent, codex] = [this.main[slot], this.subagent[slot], this.codex[slot]];
    return { main, subagent, codex, total: main + subagent + codex };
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
  const claude = input.lane !== "codex" ? 1 : 0;
  const codex = input.lane !== "claude" ? 1 : 0;
  const slots = new Slots();
  for (const plan of plans) {
    const series = placed[plan];
    if (!series) continue;
    const { cells, days, clock } = series;
    for (let i = 0; i < days.length; i += 1) {
      if (!inSpan(days[i], input.window) || !onClock[clock[i]]) continue;
      const main = cells.main[i] * claude;
      const subagent = cells.subagent[i] * claude;
      const worker = cells.codex[i] * codex;
      if (main + subagent + worker > 0) slots.add(cells.start + i * CELL, main, subagent, worker);
    }
  }
  return slots;
}

function roundUpToCell(secs: number): number {
  return Math.max(1, Math.ceil(secs / CELL)) * CELL;
}

/// The window's first instant, its length and the step, in seconds.
function axis(window: DaySpan, wanted: number): { from: number; span: number; step: number } {
  const from = dateOf(window.from).getTime() / 1000;
  const span = Math.max(0, dateOf(window.to + 1).getTime() / 1000 - from);
  let step = roundUpToCell(Number.isFinite(wanted) ? wanted : CELL);
  if (Math.ceil(span / step) > MAX_STEPS) step = roundUpToCell(span / MAX_STEPS);
  return { from, span, step };
}

const IDLE: AgentCount = { main: 0, subagent: 0, codex: 0, total: 0 };

function steps(slots: Slots, window: DaySpan, wanted: number): [number, ConcurrencyStep[]] {
  const { from, span, step } = axis(window, wanted);
  const count = Math.ceil(span / step);
  const best = new Int32Array(count).fill(-1);
  const sums = new Float64Array(count * 3);
  for (let slot = 0; count > 0 && slot < slots.at.length; slot += 1) {
    const s = Math.min(count - 1, Math.max(0, Math.floor((slots.at[slot] - from) / step)));
    if (slots.busier(slot, best[s])) best[s] = slot;
    sums[s * 3] += slots.main[slot];
    sums[s * 3 + 1] += slots.subagent[slot];
    sums[s * 3 + 2] += slots.codex[slot];
  }
  const out = Array.from({ length: count }, (_, s): ConcurrencyStep => {
    const at = from + s * step;
    const secs = Math.min(step, from + span - at);
    const [main, subagent, codex] = [0, 1, 2].map((kind) => (sums[s * 3 + kind] * CELL) / secs);
    return {
      at,
      secs,
      peak: best[s] < 0 ? { ...IDLE } : slots.count(best[s]),
      mean: { main, subagent, codex, total: main + subagent + codex },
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
