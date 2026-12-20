import {
  planModelStatsSchema,
  planStatsSchema,
  tokenUsageSchema,
  type PlanStats,
} from "@/api/schema";
import { z } from "@/api/zod";

/// The `/api/statistics` wire model (`GlobalStats` in loom/src/global_stats): every
/// finished plan on the machine, the quota history and the planner's summary costs.
/// Rust writes every field, so a nullable field is `nullable`, never optional. The exceptions
/// are `PlanDigest.working` and `skipped.working`, which carry a `.default()`: the plans
/// hand-built in the frozen contract test omit both, while the server always writes them and
/// the Rust contract test round-trips the fixture.
const count = z.number().int().nonnegative();
const epochSecs = z.number().int();

const phaseSecsSchema = z.strictObject({
  contract: count,
  executing: count,
  adjudication: count,
  retry: count,
  waiting: count,
});

/// `(start of a UTC hour, seconds per phase)`; the phases are in the order of `PLAN_PHASES`.
const hourSchema = z.tuple([epochSecs, z.tuple([count, count, count, count, count])]);

const stageDigestSchema = z.strictObject({
  stage_type: z.string(),
  status: z.string(),
  execution_secs: count,
  tokens: tokenUsageSchema,
  phase_secs: phaseSecsSchema,
  hours: z.array(hourSchema),
});

/// The seconds of one cell of the shared grid every plan's working series lies on
/// (`WORKING_CELL_SECS` in loom/src/global_stats/working.rs).
export const WORKING_CELL_SECS = 300;

/// `WorkingCells`: agents of each kind working in each grid cell, from `start` (a multiple of
/// the cell). Within a plan a cell holds the most agents of any recorded moment in it; across
/// plans, counts of one cell add. The four columns have one equal, non-zero length.
const workingCellsSchema = z
  .strictObject({
    start: epochSecs,
    cell_secs: z.literal(WORKING_CELL_SECS),
    main: z.array(count),
    subagent: z.array(count),
    codex: z.array(count),
    agy: z.array(count),
  })
  .refine(
    ({ main, subagent, codex, agy }) =>
      main.length > 0 &&
      subagent.length === main.length &&
      codex.length === main.length &&
      agy.length === main.length,
    "working columns must have one equal, non-zero length",
  );

const planDigestSchema = z.strictObject({
  plan_id: z.string(),
  plan_name: z.string(),
  project: z.string().nullable(),
  started_at: z.string(),
  ended_at: z.string(),
  wall_secs: count,
  execution_secs: count,
  stages: z.array(stageDigestSchema),
  models: z.array(planModelStatsSchema),
  /// Null when the record has no series or the server left it out (`skipped.working`). The
  /// server always writes it; a value built without it reads as null.
  working: workingCellsSchema.nullable().default(null),
});

const quotaSeriesSchema = z.strictObject({
  provider: z.string(),
  plan: z.string().nullable(),
  points: z.array(
    z.strictObject({
      at: epochSecs,
      window: z.enum(["five-hour", "seven-day"]),
      used_percent: z.number(),
      reset: z.boolean(),
    }),
  ),
});

const upkeepRowSchema = z.strictObject({
  project: z.string(),
  at: epochSecs,
  trigger: z.string(),
  model: z.string().nullable(),
  tokens: tokenUsageSchema,
});

export const globalStatsSchema = z.strictObject({
  schema_version: z.literal(1),
  generated_at: z.string(),
  plans: z.array(planDigestSchema),
  truncated: z.boolean(),
  skipped: z.strictObject({
    unreadable: count,
    oversize: count,
    unsupported: count,
    /// Plans whose working series the server left out: unsound or over its cell budget.
    working: count.default(0),
  }),
  quota: z.array(quotaSeriesSchema),
  upkeep: z.array(upkeepRowSchema),
});

export type GlobalStats = z.infer<typeof globalStatsSchema>;
export type PlanDigest = z.infer<typeof planDigestSchema>;
export type StageDigest = z.infer<typeof stageDigestSchema>;
export type QuotaSeries = z.infer<typeof quotaSeriesSchema>;
export type UpkeepRow = z.infer<typeof upkeepRowSchema>;
export type WorkingCells = z.infer<typeof workingCellsSchema>;

/// A non-2xx answer; `status` lets the page tell a missing cookie from a missing plan.
export class StatisticsError extends Error {
  status: number;

  constructor(status: number, message: string) {
    super(message);
    this.name = "StatisticsError";
    this.status = status;
  }
}

export interface StatisticsClient {
  load(signal?: AbortSignal): Promise<GlobalStats>;
  plan(id: string, signal?: AbortSignal): Promise<PlanStats>;
}

export interface StatisticsClientDeps {
  fetch?: typeof fetch;
}

function issueText(issues: { path: PropertyKey[]; message: string }[]): string {
  const issue = issues[0];
  const path = issue.path.map(String).join(".");
  return path ? `${path}: ${issue.message}` : issue.message;
}

export function createStatisticsClient(deps: StatisticsClientDeps = {}): StatisticsClient {
  // A closure, so native fetch keeps its own receiver (see `createConfigClient`).
  const request: typeof fetch = deps.fetch ?? ((input, init) => globalThis.fetch(input, init));

  async function read<T>(url: string, schema: z.ZodType<T>, signal?: AbortSignal): Promise<T> {
    const response = await request(url, { cache: "no-store", signal });
    if (!response.ok) {
      throw new StatisticsError(
        response.status,
        `statistics fetch failed: HTTP ${response.status}`,
      );
    }
    const parsed = schema.safeParse(await response.json());
    if (!parsed.success) {
      throw new Error(`malformed statistics: ${issueText(parsed.error.issues)}`);
    }
    return parsed.data;
  }

  return {
    load: (signal) => read("/api/statistics", globalStatsSchema, signal),
    plan: (id, signal) =>
      read(`/api/statistics/plans/${encodeURIComponent(id)}`, planStatsSchema, signal),
  };
}
