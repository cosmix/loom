import type { Day } from "@/lib/statistics/days";
import type { Slice } from "@/lib/statistics/slices";
import type { PlanMeasure } from "@/lib/statistics/tokens";

/// The totals of one local day; the calendar, the day rows and the buckets are all
/// read from these.
export interface DayTotal {
  plans: Set<number>;
  /// Local hours holding agent time.
  hours: Set<number>;
  agentSecs: number;
  /// Adjudication plus retry.
  frictionSecs: number;
  value: number;
  cacheRead: number;
  cacheBase: number;
  byModel: Map<string, number>;
}

function emptyDay(): DayTotal {
  return {
    plans: new Set(),
    hours: new Set(),
    agentSecs: 0,
    frictionSecs: 0,
    value: 0,
    cacheRead: 0,
    cacheBase: 0,
    byModel: new Map(),
  };
}

function add(total: DayTotal, slice: Slice, measure: PlanMeasure): void {
  total.plans.add(slice.plan);
  if (slice.agent > 0) total.hours.add(slice.hour);
  total.agentSecs += slice.agent;
  total.frictionSecs += slice.secs[2] + slice.secs[3];
  total.value += measure.value * slice.share;
  total.cacheRead += measure.cacheRead * slice.share;
  total.cacheBase += measure.cacheBase * slice.share;
  for (const use of measure.models) {
    const value = (use.value ?? 0) * slice.share;
    if (value > 0) total.byModel.set(use.model, (total.byModel.get(use.model) ?? 0) + value);
  }
}

export function dailyTotals(
  slices: readonly Slice[],
  measures: readonly PlanMeasure[],
): Map<Day, DayTotal> {
  const days = new Map<Day, DayTotal>();
  for (const slice of slices) {
    let total = days.get(slice.day);
    if (!total) {
      total = emptyDay();
      days.set(slice.day, total);
    }
    add(total, slice, measures[slice.plan]);
  }
  return days;
}

/// `values` as stacked segments in the page's model order.
export function stacked(
  values: ReadonlyMap<string, number>,
  order: readonly string[],
): { model: string; value: number }[] {
  return order
    .filter((model) => values.has(model))
    .map((model) => ({ model, value: values.get(model)! }));
}
