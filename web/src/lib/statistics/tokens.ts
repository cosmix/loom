import type { PlanModelStats, TokenUsage } from "@/api/schema";
import type { StageDigest } from "@/api/statistics";
import type { Lane, Unit } from "@/lib/statistics/params";
import { usageCost, type RateCard } from "@/lib/statistics/rates";
import { COST_WEIGHT, fresh, sumTokens } from "@/lib/tokens";

/// Tokens are recorded per stage and per model for a whole plan, never per hour.
/// These rules spread them over a stage's hours, so hourly and daily figures are
/// estimates while a whole plan keeps its exact totals.

const EXECUTING = 1;

function sum(values: readonly number[]): number {
  let total = 0;
  for (const value of values) total += value;
  return total;
}

/// Each hour's weight in its stage: the executing seconds; the sum of all phases
/// when the stage never executed; 1 per hour when it has no seconds at all.
function stageWeights(stage: StageDigest): number[] {
  const executing = stage.hours.map(([, secs]) => secs[EXECUTING]);
  if (sum(executing) > 0) return executing;
  const all = stage.hours.map(([, secs]) => sum(secs));
  return sum(all) > 0 ? all : stage.hours.map(() => 1);
}

/// Agent time: every phase but waiting.
export function agentSecsOf([contract, executing, adjudication, retry]: readonly number[]): number {
  return contract + executing + adjudication + retry;
}

/// For each stage and each of its hours, the fraction of the plan's tokens that
/// hour holds. A selection's share `g` of the plan is the sum over its hours, and
/// all the fractions of a plan sum to 1. A plan whose stages hold no tokens is
/// split by agent time, and one without agent time evenly.
export function hourShares(stages: readonly StageDigest[]): number[][] {
  const tokens = stages.map((stage) => sumTokens(stage.tokens));
  const total = sum(tokens);
  if (total > 0) {
    return stages.map((stage, index) => {
      const weights = stageWeights(stage);
      const weight = sum(weights);
      return weights.map((w) => (weight > 0 ? (tokens[index] / total) * (w / weight) : 0));
    });
  }
  const agent = stages.map((stage) => stage.hours.map(([, secs]) => agentSecsOf(secs)));
  const agentTotal = sum(agent.map(sum));
  if (agentTotal > 0) return agent.map((hours) => hours.map((secs) => secs / agentTotal));
  const count = sum(stages.map((stage) => stage.hours.length));
  return stages.map((stage) => stage.hours.map(() => 1 / count));
}

/// `usage` in the measure; null only in cost for a model without a rate.
export function unitValue(
  model: string,
  usage: TokenUsage,
  unit: Unit,
  rates: RateCard,
): number | null {
  if (unit === "tokens") return fresh(usage);
  if (unit === "cost") return usageCost(model, usage, rates);
  return (
    usage.input * COST_WEIGHT.input +
    usage.cache_write * COST_WEIGHT.cache_write +
    usage.cache_read * COST_WEIGHT.cache_read +
    usage.output * COST_WEIGHT.output
  );
}

export interface MeasuredModel {
  model: string;
  effort: string | null;
  lane: "claude" | "codex";
  /// Agents of the whole plan that ran this model: a whole number, never split by hour.
  agents: number;
  tokens: TokenUsage;
  /// Null when the model is unpriced: it is then left out of every value total.
  value: number | null;
}

/// One plan's whole usage in the selected lane, valued in the selected measure.
export interface PlanMeasure {
  models: MeasuredModel[];
  /// The priced models' total.
  value: number;
  /// False only in cost, for a plan none of whose models has a rate.
  priced: boolean;
  cacheRead: number;
  /// Cache reads plus fresh input plus cache writes: the cache hit denominator.
  cacheBase: number;
}

export function measurePlan(
  models: readonly PlanModelStats[],
  lane: Lane,
  unit: Unit,
  rates: RateCard,
): PlanMeasure {
  const measured = models
    .filter((use) => lane === "all" || use.lane === lane)
    .map((use) => ({
      model: use.model,
      effort: use.effort ?? null,
      lane: use.lane,
      agents: use.agents,
      tokens: use.tokens,
      value: unitValue(use.model, use.tokens, unit, rates),
    }));
  const cacheRead = sum(measured.map((use) => use.tokens.cache_read));
  return {
    models: measured,
    value: sum(measured.map((use) => use.value ?? 0)),
    priced: unit !== "cost" || measured.some((use) => use.value !== null),
    cacheRead,
    cacheBase: cacheRead + sum(measured.map((use) => use.tokens.input + use.tokens.cache_write)),
  };
}
