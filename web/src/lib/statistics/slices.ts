import type { PlanModelStats } from "@/api/schema";
import type { GlobalStats, PlanDigest } from "@/api/statistics";
import { dayOf, type Day } from "@/lib/statistics/days";
import { agentSecsOf, hourShares } from "@/lib/statistics/tokens";

/// The project of a plan archived before projects were recorded.
export const UNLABELLED = "Unlabelled";

export interface FlatPlan {
  id: string;
  name: string;
  project: string;
  finishedAt: Date;
  models: readonly PlanModelStats[];
  /// Agent seconds over the whole plan.
  agentSecs: number;
  /// Seconds from the plan's start to its end.
  wallSecs: number;
  /// The stages' execution seconds summed.
  executionSecs: number;
  /// Number of stages in the plan.
  stages: number;
}

/// One entry of a stage's `hours`, placed in the viewer's local time. Every figure
/// on the page is a sum over these.
export interface Slice {
  /// Index into `Flat.plans`.
  plan: number;
  stageType: string;
  day: Day;
  weekday: number;
  hour: number;
  /// Contract, executing, adjudication, retry, waiting.
  secs: readonly [number, number, number, number, number];
  /// `secs` without waiting.
  agent: number;
  /// The fraction of the plan's tokens this slice holds.
  share: number;
}

export interface Flat {
  plans: FlatPlan[];
  slices: Slice[];
  firstDay: Day | null;
  firstActive: Date | null;
  /// Every model id of the payload, sorted, so a filter never repaints a model.
  modelIds: string[];
}

/// The local day, weekday (0 is Monday) and hour of an epoch-seconds instant.
export function placeAt(at: number): { day: Day; weekday: number; hour: number } {
  const date = new Date(at * 1000);
  return { day: dayOf(date), weekday: (date.getDay() + 6) % 7, hour: date.getHours() };
}

function addPlan(flat: Flat, digest: PlanDigest): number {
  const index = flat.plans.length;
  const shares = hourShares(digest.stages);
  let agentSecs = 0;
  let oldest = Infinity;
  digest.stages.forEach((stage, s) => {
    stage.hours.forEach(([at, secs], h) => {
      const { day, weekday, hour } = placeAt(at);
      const agent = agentSecsOf(secs);
      agentSecs += agent;
      oldest = Math.min(oldest, at);
      const share = shares[s][h];
      flat.slices.push({
        plan: index,
        stageType: stage.stage_type,
        day,
        weekday,
        hour,
        secs,
        agent,
        share,
      });
    });
  });
  flat.plans.push({
    id: digest.plan_id,
    name: digest.plan_name,
    project: digest.project ?? UNLABELLED,
    finishedAt: new Date(digest.ended_at),
    models: digest.models,
    agentSecs,
    wallSecs: digest.wall_secs,
    executionSecs: digest.execution_secs,
    stages: digest.stages.length,
  });
  return oldest;
}

const cache = new WeakMap<GlobalStats, Flat>();

/// The payload's slices, built once per payload: a selection change re-reads them.
export function flatten(data: GlobalStats): Flat {
  const known = cache.get(data);
  if (known) return known;
  const flat: Flat = {
    plans: [],
    slices: [],
    firstDay: null,
    firstActive: null,
    modelIds: [],
  };
  let oldest = Infinity;
  for (const digest of data.plans) oldest = Math.min(oldest, addPlan(flat, digest));
  if (Number.isFinite(oldest)) {
    flat.firstActive = new Date(oldest * 1000);
    flat.firstDay = dayOf(flat.firstActive);
  }
  const ids = new Set(data.plans.flatMap((plan) => plan.models.map((use) => use.model)));
  for (const row of data.upkeep) if (row.model !== null) ids.add(row.model);
  flat.modelIds = [...ids].sort();
  cache.set(data, flat);
  return flat;
}
