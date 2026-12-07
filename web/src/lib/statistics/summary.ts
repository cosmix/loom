import type { Slice } from "@/lib/statistics/slices";
import type { PlanMeasure } from "@/lib/statistics/tokens";

/// One plan's part of a set of slices.
export interface PlanSum {
  /// Index into `Flat.plans`.
  plan: number;
  /// The plan's token share `g` in these slices.
  share: number;
  agentSecs: number;
  /// Contract, executing, adjudication, retry, waiting.
  phases: number[];
  /// `day * 24 + hour` of every local hour holding agent time.
  hours: Set<number>;
}

/// The totals of one selection of slices; the current and the previous period are
/// both read from this.
export interface Summary {
  plans: PlanSum[];
  agentSecs: number;
  activeHours: number;
  parallel: number;
  value: number;
  perHour: number;
  cacheHit: number;
  friction: number;
  phases: number[];
}

/// `part / whole`, 0 for an empty whole.
export function ratio(part: number, whole: number): number {
  return whole > 0 ? part / whole : 0;
}

/// Sums of fractions drift by a few ulps; a whole plan must give its exact totals.
function snap(share: number): number {
  return Math.abs(share - 1) < 1e-9 ? 1 : share;
}

export function hourCell(slice: Slice): number {
  return slice.day * 24 + slice.hour;
}

/// Adjudication and retry over agent time.
export function frictionOf(phases: readonly number[], agentSecs: number): number {
  return ratio(phases[2] + phases[3], agentSecs);
}

function byPlan(slices: readonly Slice[]): PlanSum[] {
  const sums = new Map<number, PlanSum>();
  for (const slice of slices) {
    let sum = sums.get(slice.plan);
    if (!sum) {
      sum = {
        plan: slice.plan,
        share: 0,
        agentSecs: 0,
        phases: [0, 0, 0, 0, 0],
        hours: new Set(),
      };
      sums.set(slice.plan, sum);
    }
    sum.share += slice.share;
    sum.agentSecs += slice.agent;
    for (let i = 0; i < 5; i++) sum.phases[i] += slice.secs[i];
    if (slice.agent > 0) sum.hours.add(hourCell(slice));
  }
  const out = [...sums.values()];
  for (const sum of out) sum.share = snap(sum.share);
  return out;
}

export function summarize(slices: readonly Slice[], measures: readonly PlanMeasure[]): Summary {
  const plans = byPlan(slices);
  const hours = new Set<number>();
  const phases = [0, 0, 0, 0, 0];
  let agentSecs = 0;
  let value = 0;
  let cacheRead = 0;
  let cacheBase = 0;
  for (const sum of plans) {
    const measure = measures[sum.plan];
    agentSecs += sum.agentSecs;
    value += measure.value * sum.share;
    cacheRead += measure.cacheRead * sum.share;
    cacheBase += measure.cacheBase * sum.share;
    for (let i = 0; i < 5; i++) phases[i] += sum.phases[i];
    for (const hour of sum.hours) hours.add(hour);
  }
  return {
    plans,
    agentSecs,
    activeHours: hours.size,
    parallel: ratio(agentSecs, hours.size * 3600),
    value,
    perHour: ratio(value, hours.size),
    cacheHit: ratio(cacheRead, cacheBase),
    friction: frictionOf(phases, agentSecs),
    phases,
  };
}
