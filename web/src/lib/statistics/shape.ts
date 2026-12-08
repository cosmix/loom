import type { Flat, FlatPlan } from "@/lib/statistics/slices";
import { ratio } from "@/lib/statistics/summary";
import { fresh } from "@/lib/tokens";

export interface ShapeRow {
  /// Index into `Flat.plans`.
  plan: number;
  name: string;
  stages: number;
  wallSecs: number;
  executionSecs: number;
  /// Execution seconds per wall second: above 1, stages ran side by side. 0 when `wallSecs` is 0.
  gain: number;
  /// Agent seconds over the whole plan per stage; 0 with no stage.
  agentSecsPerStage: number;
  /// Fresh tokens (input, cache writes, output) of the whole plan in every lane and unit, per
  /// stage; 0 with no stage.
  freshPerStage: number;
}

export interface PlanShape {
  /// One row per plan given, longest wall time first, ties by plan index.
  rows: ShapeRow[];
  /// Medians over `rows`; every one is 0 with no rows.
  median: {
    stages: number;
    wallSecs: number;
    executionSecs: number;
    gain: number;
    freshPerStage: number;
  };
  /// The largest of each over `rows`; 0 with no rows.
  max: { stages: number; wallSecs: number; gain: number };
}

/// The middle value, the mean of the two middle values for an even count; 0 for none.
function median(values: readonly number[]): number {
  if (values.length === 0) return 0;
  const sorted = [...values].sort((a, b) => a - b);
  const middle = Math.floor(sorted.length / 2);
  return sorted.length % 2 === 1 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

/// The largest value, 0 for none; every value is a count or a duration, never negative.
function largest(values: readonly number[]): number {
  return values.reduce((most, value) => Math.max(most, value), 0);
}

function rowOf(plan: FlatPlan, index: number): ShapeRow {
  return {
    plan: index,
    name: plan.name,
    stages: plan.stages,
    wallSecs: plan.wallSecs,
    executionSecs: plan.executionSecs,
    gain: ratio(plan.executionSecs, plan.wallSecs),
    agentSecsPerStage: ratio(plan.agentSecs, plan.stages),
    freshPerStage: ratio(
      plan.models.reduce((sum, use) => sum + fresh(use.tokens), 0),
      plan.stages,
    ),
  };
}

/// The shape of the given plans: how long they ran, how many stages they had and how
/// much of their wall time stages spent running side by side.
export function planShape(flat: Flat, plans: readonly number[]): PlanShape {
  const rows = plans
    .map((index) => rowOf(flat.plans[index], index))
    .sort((a, b) => b.wallSecs - a.wallSecs || a.plan - b.plan);
  const stages = rows.map((row) => row.stages);
  const wallSecs = rows.map((row) => row.wallSecs);
  const gains = rows.map((row) => row.gain);
  return {
    rows,
    median: {
      stages: median(stages),
      wallSecs: median(wallSecs),
      executionSecs: median(rows.map((row) => row.executionSecs)),
      gain: median(gains),
      freshPerStage: median(rows.map((row) => row.freshPerStage)),
    },
    max: { stages: largest(stages), wallSecs: largest(wallSecs), gain: largest(gains) },
  };
}
