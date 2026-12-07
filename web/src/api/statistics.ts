import {
  planModelStatsSchema,
  planStatsSchema,
  tokenUsageSchema,
  type PlanStats,
} from "@/api/schema";
import { z } from "@/api/zod";

/// The `/api/statistics` wire model (`GlobalStats` in loom/src/global_stats): every
/// finished plan on the machine, the quota history and the planner's summary costs.
/// Rust writes every field, so a nullable field is `nullable`, never optional.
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
  skipped: z.strictObject({ unreadable: count, oversize: count, unsupported: count }),
  quota: z.array(quotaSeriesSchema),
  upkeep: z.array(upkeepRowSchema),
});

export type GlobalStats = z.infer<typeof globalStatsSchema>;
export type PlanDigest = z.infer<typeof planDigestSchema>;
export type StageDigest = z.infer<typeof stageDigestSchema>;
export type QuotaSeries = z.infer<typeof quotaSeriesSchema>;
export type UpkeepRow = z.infer<typeof upkeepRowSchema>;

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
