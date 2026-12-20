import type { Lane as ModelLane } from "@/api/schema";
import { cacheHitOf, modelUsage } from "@/lib/statistics/breakdown";
import { ratio, type Summary } from "@/lib/statistics/summary";
import type { PlanMeasure } from "@/lib/statistics/tokens";
import { fresh } from "@/lib/tokens";

/// Efforts in the order the page lists them; any other follows alphabetically, none last.
const EFFORT_ORDER = ["xhigh", "high", "medium", "low"];

/// One (model, effort, lane) of the selection. The tokens are the plans' scaled by their
/// selected token share, as `modelBreakdown` scales them for the same card (`model-effort.tsx`).
export interface EffortRow {
  model: string;
  effort: string | null;
  lane: ModelLane;
  /// Agents of the selected plans that ran this model: whole numbers, each plan counted in
  /// full, since an agent cannot be split by hour.
  agents: number;
  /// Fresh tokens: input, cache writes and output.
  fresh: number;
  /// In the current measure. A model without a rate is 0 here, as in `modelBreakdown`: the
  /// view's `unpriced` says whether a 0 is unpriced or free.
  value: number;
  /// Of the selection's value.
  share: number;
  cacheHit: number | null;
}

/// All the models run at one effort level.
export interface EffortTotal {
  effort: string | null;
  agents: number;
  fresh: number;
  value: number;
  share: number;
}

export interface EffortView {
  /// Largest value first, ties by model then effort.
  rows: EffortRow[];
  /// One per effort level present: xhigh, high, medium, low, any other alphabetically, none last.
  byEffort: EffortTotal[];
}

function effortRank(effort: string | null): number {
  if (effort === null) return EFFORT_ORDER.length + 1;
  const rank = EFFORT_ORDER.indexOf(effort);
  return rank < 0 ? EFFORT_ORDER.length : rank;
}

function byEffortOf(rows: readonly EffortRow[], total: number): EffortTotal[] {
  const totals = new Map<string | null, EffortTotal>();
  for (const row of rows) {
    const sum = totals.get(row.effort) ?? {
      effort: row.effort,
      agents: 0,
      fresh: 0,
      value: 0,
      share: 0,
    };
    sum.agents += row.agents;
    sum.fresh += row.fresh;
    sum.value += row.value;
    totals.set(row.effort, sum);
  }
  return [...totals.values()]
    .map((sum) => ({ ...sum, share: ratio(sum.value, total) }))
    .sort(
      (a, b) =>
        effortRank(a.effort) - effortRank(b.effort) ||
        (a.effort ?? "").localeCompare(b.effort ?? ""),
    );
}

/// The selection's models and efforts, from the same scaled usage as `modelBreakdown`.
export function effortOf(summary: Summary, measures: readonly PlanMeasure[]): EffortView {
  const { rows: used, total } = modelUsage(summary, measures);
  const rows = used.map(({ model, effort, lane, agents, value, tokens }) => ({
    model,
    effort,
    lane,
    agents,
    fresh: fresh(tokens),
    value,
    share: ratio(value, total),
    cacheHit: cacheHitOf(tokens),
  }));
  return { rows, byEffort: byEffortOf(rows, total) };
}
