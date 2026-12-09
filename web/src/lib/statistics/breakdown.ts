import type { TokenUsage } from "@/api/schema";
import { usageCost, type RateCard } from "@/lib/statistics/rates";
import { inSpan, projectChosen, type DaySpan, type Filters } from "@/lib/statistics/select";
import type { Flat, Slice } from "@/lib/statistics/slices";
import { ratio, type PlanSum, type Summary } from "@/lib/statistics/summary";
import type { MeasuredModel, PlanMeasure } from "@/lib/statistics/tokens";
import type { Phase, StatsView } from "@/lib/statistics/view";
import { sumTokens } from "@/lib/tokens";

const KINDS = ["input", "cache_write", "cache_read", "output"] as const;
/// Stage types in the order the page lists them; any other follows alphabetically.
const STAGE_ORDER = ["standard", "integration-verify", "knowledge", "knowledge-distill"];

function noTokens(): TokenUsage {
  return { input: 0, cache_write: 0, cache_read: 0, output: 0 };
}

/// One (model, effort, lane) of the selection: tokens and value scaled by each plan's
/// selected token share, agents counted whole.
export interface ModelSum extends Omit<MeasuredModel, "value"> {
  value: number;
}

function addUse(rows: Map<string, ModelSum>, use: MeasuredModel, value: number, g: number) {
  const key = JSON.stringify([use.model, use.effort, use.lane]);
  let row = rows.get(key);
  if (!row) {
    const { model, effort, lane } = use;
    row = { model, effort, lane, agents: 0, tokens: noTokens(), value: 0 };
    rows.set(key, row);
  }
  // An agent cannot be split by hour: a plan with any share adds its whole count.
  row.agents += use.agents;
  row.value += value * g;
  for (const kind of KINDS) row.tokens[kind] += use.tokens[kind] * g;
}

/// The models without a rate of every plan with a slice in `slices`, sorted. Empty
/// outside the cost measure, the one measure that leaves a model without a value.
export function unpricedModels(
  slices: readonly Slice[],
  measures: readonly PlanMeasure[],
): string[] {
  const names = new Set<string>();
  for (const plan of new Set(slices.map((slice) => slice.plan))) {
    for (const use of measures[plan].models) {
      if (use.value === null) names.add(use.model);
    }
  }
  return [...names].sort();
}

/// The selection's rows by (model, effort, lane) with tokens, largest value first and ties by
/// model then effort; the token kinds of the selection; and the rows' value total.
export function modelUsage(
  summary: Summary,
  measures: readonly PlanMeasure[],
): { rows: ModelSum[]; kinds: TokenUsage; total: number } {
  const rows = new Map<string, ModelSum>();
  const kinds = noTokens();
  for (const { plan, share } of summary.plans) {
    for (const use of measures[plan].models) {
      for (const kind of KINDS) kinds[kind] += use.tokens[kind] * share;
      // An unpriced model keeps its row, adding nothing to any total; the view's
      // `unpriced` is how a reader tells its 0 from a price of 0.
      addUse(rows, use, use.value ?? 0, share);
    }
  }
  const used = [...rows.values()]
    .filter((row) => sumTokens(row.tokens) > 0)
    .sort(
      (a, b) =>
        b.value - a.value ||
        a.model.localeCompare(b.model) ||
        (a.effort ?? "").localeCompare(b.effort ?? ""),
    );
  return { rows: used, kinds, total: used.reduce((sum, row) => sum + row.value, 0) };
}

/// Cache reads over reads, fresh input and writes; null when none of them.
export function cacheHitOf(tokens: TokenUsage): number | null {
  const base = tokens.cache_read + tokens.input + tokens.cache_write;
  return base > 0 ? tokens.cache_read / base : null;
}

/// The models table and the token kinds of the selection.
export function modelBreakdown(
  summary: Summary,
  measures: readonly PlanMeasure[],
  colors: ReadonlyMap<string, string>,
  rates: RateCard,
): Pick<StatsView, "models" | "kinds"> {
  const { rows, kinds, total } = modelUsage(summary, measures);
  const models = rows.map(({ model, effort, lane, agents, value, tokens }) => ({
    model,
    effort,
    lane,
    agents,
    value,
    // Whatever the measure, for the rate card.
    cost: usageCost(model, tokens, rates),
    share: ratio(value, total),
    cacheHit: cacheHitOf(tokens),
    color: colors.get(model)!,
  }));
  return { models, kinds };
}

/// Model names by their value over all efforts, largest first.
export function modelTotals(models: StatsView["models"]): { model: string; share: number }[] {
  const shares = new Map<string, number>();
  for (const row of models) shares.set(row.model, (shares.get(row.model) ?? 0) + row.share);
  return Array.from(shares, ([model, share]) => ({ model, share })).sort(
    (a, b) => b.share - a.share || a.model.localeCompare(b.model),
  );
}

export function phaseRecord(secs: readonly number[]): Record<Phase, number> {
  const [contract, executing, adjudication, retry, waiting] = secs;
  return { contract, executing, adjudication, retry, waiting };
}

function stageRank(stageType: string): number {
  const rank = STAGE_ORDER.indexOf(stageType);
  return rank < 0 ? STAGE_ORDER.length : rank;
}

/// Phase seconds of the selected slices per stage type present.
export function phaseRows(slices: readonly Slice[]): StatsView["phases"] {
  const types = new Map<string, number[]>();
  for (const slice of slices) {
    let secs = types.get(slice.stageType);
    if (!secs) {
      secs = [0, 0, 0, 0, 0];
      types.set(slice.stageType, secs);
    }
    for (let i = 0; i < 5; i++) secs[i] += slice.secs[i];
  }
  return [...types.keys()]
    .sort((a, b) => stageRank(a) - stageRank(b) || a.localeCompare(b))
    .map((stageType) => ({ stageType, secs: phaseRecord(types.get(stageType)!) }));
}

function planRow(sum: PlanSum, flat: Flat, measure: PlanMeasure): StatsView["plans"][number] {
  const plan = flat.plans[sum.plan];
  const cached = sum.share > 0 && measure.cacheBase > 0;
  return {
    id: plan.id,
    name: plan.name,
    project: plan.project,
    finishedAt: plan.finishedAt,
    share: ratio(sum.agentSecs, plan.agentSecs),
    activeHours: sum.hours.size,
    agentSecs: sum.agentSecs,
    parallel: ratio(sum.agentSecs, sum.hours.size * 3600),
    value: measure.priced ? measure.value * sum.share : null,
    cacheHit: cached ? measure.cacheRead / measure.cacheBase : null,
    phaseSecs: phaseRecord(sum.phases),
  };
}

/// One row per plan in the selection, newest finished first.
export function planRows(
  summary: Summary,
  flat: Flat,
  measures: readonly PlanMeasure[],
): StatsView["plans"] {
  return summary.plans
    .map((sum) => planRow(sum, flat, measures[sum.plan]))
    .sort((a, b) => b.finishedAt.getTime() - a.finishedAt.getTime());
}

/// Every project with a slice in the window, whatever else is selected, so a
/// deselected one stays on the page to be chosen again.
export function projectRows(flat: Flat, span: DaySpan, filters: Filters): StatsView["projects"] {
  const plans = new Map<string, Set<number>>();
  for (const slice of flat.slices) {
    if (!inSpan(slice.day, span)) continue;
    const { project } = flat.plans[slice.plan];
    const seen = plans.get(project) ?? new Set<number>();
    plans.set(project, seen.add(slice.plan));
  }
  return Array.from(plans, ([name, seen]) => ({
    name,
    plans: seen.size,
    selected: projectChosen(filters, name),
  })).sort((a, b) => b.plans - a.plans || a.name.localeCompare(b.name));
}
