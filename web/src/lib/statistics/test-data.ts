import type { Lane as ModelLane, PlanModelStats, TokenUsage } from "@/api/schema";
import {
  WORKING_CELL_SECS,
  type GlobalStats,
  type PlanDigest,
  type StageDigest,
} from "@/api/statistics";
import { DEFAULT_PARAMS, type StatsParams } from "@/lib/statistics/params";
import type { RateCard } from "@/lib/statistics/rates";
import { buildView, type StatsView } from "@/lib/statistics/view";

/// Small `GlobalStats` values for tests. Every instant is built from local wall
/// time, so a test lands on the same day and hour in every time zone. Month 10 is
/// November 2026, whose 2nd is a Monday.
export function at(day: number, hour: number, month = 10): number {
  return new Date(2026, month, day, hour).getTime() / 1000;
}

/// Noon on Friday 20 November 2026.
export const NOW = new Date(2026, 10, 20, 12);

export function usage(input: number, cacheWrite = 0, cacheRead = 0, output = 0): TokenUsage {
  return { input, cache_write: cacheWrite, cache_read: cacheRead, output };
}

type Hour = StageDigest["hours"][number];

export function hour(
  start: number,
  executing: number,
  { contract = 0, adjudication = 0, retry = 0, waiting = 0 } = {},
): Hour {
  return [start, [contract, executing, adjudication, retry, waiting]];
}

export function stage(hours: Hour[], tokens = usage(100), stageType = "standard"): StageDigest {
  const total = (index: number) => hours.reduce((sum, [, secs]) => sum + secs[index], 0);
  return {
    stage_type: stageType,
    status: "completed",
    execution_secs: total(1),
    tokens,
    phase_secs: {
      contract: total(0),
      executing: total(1),
      adjudication: total(2),
      retry: total(3),
      waiting: total(4),
    },
    hours,
  };
}

export function model(id: string, tokens = usage(100), lane: ModelLane = "claude"): PlanModelStats {
  return { model: id, effort: null, lane, agents: 1, tokens };
}

export function plan(
  id: string,
  stages: StageDigest[],
  models = [model("claude-sonnet-5-6")],
  project: string | null = "alpha",
): PlanDigest {
  const starts = stages.flatMap((s) => s.hours.map(([start]) => start));
  const iso = (secs: number) => new Date(secs * 1000).toISOString();
  return {
    plan_id: id,
    plan_name: `Plan ${id}`,
    project,
    started_at: iso(Math.min(...starts)),
    ended_at: iso(Math.max(...starts) + 3600),
    wall_secs: Math.max(...starts) + 3600 - Math.min(...starts),
    execution_secs: stages.reduce((sum, s) => sum + s.execution_secs, 0),
    stages,
    models,
    working: null,
  };
}

/// `digest` with a working series from `start` (rounded down to a cell): one cell per entry
/// of `main`, and `subagent`, `codex` and `agy` zero where not given.
export function withWorking(
  digest: PlanDigest,
  start: number,
  main: number[],
  subagent: number[] = main.map(() => 0),
  codex: number[] = main.map(() => 0),
  agy: number[] = main.map(() => 0),
): PlanDigest {
  const cell = start - (((start % WORKING_CELL_SECS) + WORKING_CELL_SECS) % WORKING_CELL_SECS);
  return {
    ...digest,
    working: {
      start: cell,
      cell_secs: WORKING_CELL_SECS,
      main,
      subagent,
      codex,
      agy,
    },
  };
}

type Skipped = GlobalStats["skipped"];

/// The rest of a payload; `skipped.working` may be left out and reads as 0.
type Rest = Partial<Omit<GlobalStats, "skipped">> & {
  skipped?: Omit<Skipped, "working"> & Partial<Pick<Skipped, "working">>;
};

export function stats(plans: PlanDigest[], rest: Rest = {}): GlobalStats {
  const { skipped, ...others } = rest;
  return {
    schema_version: 1,
    generated_at: "2026-11-20T12:00:00Z",
    plans,
    truncated: false,
    skipped: { unreadable: 0, oversize: 0, unsupported: 0, working: 0, ...skipped },
    quota: [],
    upkeep: [],
    ...others,
  };
}

export function viewOf(
  data: GlobalStats,
  chosen: Partial<StatsParams> = {},
  rates: RateCard = {},
): StatsView {
  return buildView(data, { ...DEFAULT_PARAMS, ...chosen }, rates, NOW);
}
