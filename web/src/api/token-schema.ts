import { z } from "@/api/zod";

export const tokenUsageSchema = z
  .object({
    input: z.number().int().nonnegative(),
    cache_write: z.number().int().nonnegative(),
    cache_read: z.number().int().nonnegative(),
    output: z.number().int().nonnegative(),
  })
  .strict();
/// The provider lanes a model or a filter names: Claude, Codex and agy.
export const laneSchema = z.enum(["claude", "codex", "agy"]);
export type Lane = z.infer<typeof laneSchema>;
export const agentFlowSchema = z
  .object({
    id: z.string(),
    kind: z.enum(["main", "subagent", "codex", "agy"]),
    agent_type: z.string().nullable(),
    // The id of the agent that spawned this one; null for a main session, a codex
    // job or a subagent the main session spawned.
    parent: z.string().nullable(),
    model: z.string().nullable(),
    // The last reasoning effort the agent's transcript named; null when none did.
    effort: z.string().nullable(),
    // A native codex worker's unit id; null for every other agent.
    unit_id: z.string().nullable(),
    active: z.boolean(),
    total: tokenUsageSchema,
    rate: tokenUsageSchema,
    series: z.array(z.number().int().nonnegative()),
  })
  .strict();
export const modelUsageSchema = z
  .object({
    model: z.string(),
    effort: z.string().nullable(),
    total: tokenUsageSchema,
  })
  .strict();
export const stageFlowSchema = z
  .object({
    stage_id: z.string(),
    total: tokenUsageSchema,
    rate: tokenUsageSchema,
    series: z.array(z.number().int().nonnegative()),
    hit_series: z.array(z.number().int().min(0).max(100).nullable()),
    // How many of the stage's agents worked per bucket of `series`; the newest value
    // counts the `active` ones.
    live_series: z.array(z.number().int().nonnegative()),
    agents: z.array(agentFlowSchema),
  })
  .strict();
const agentCounts = z.array(z.number().int().nonnegative());
/// Agents working per kind, one value per bucket of the plan `series`: a subagent or
/// native worker while loom knows it runs, any other agent in the bucket it used tokens in
/// and the next. The newest values count the `active` agents.
export const workingSchema = z
  .object({ main: agentCounts, subagent: agentCounts, codex: agentCounts, agy: agentCounts })
  .strict();
/// The archived working series of a finished plan (`plan_stats.working`): the same
/// four arrays from `start` (unix seconds of the first bucket), `bucket_secs` apart.
export const workingArchiveSchema = z
  .object({
    start: z.number().int().nonnegative(),
    bucket_secs: z.number().int().positive(),
    main: agentCounts,
    subagent: agentCounts,
    codex: agentCounts,
    agy: agentCounts,
  })
  .strict();
export const planFlowSchema = z
  .object({
    total: tokenUsageSchema,
    rate: tokenUsageSchema,
    series: z.array(z.number().int().nonnegative()),
    working: workingSchema,
    // Older flow files only carry the chart window.
    concurrency: z
      .object({ peak: z.number().int().positive(), mean_while_working: z.number().min(1) })
      .strict()
      .refine(({ peak, mean_while_working }) => mean_while_working <= peak)
      .optional(),
  })
  .strict();
export const quotaLeftSchema = z
  .object({
    provider: z.enum(["claude", "codex", "agy"]),
    minutes_left: z.number().int().nonnegative().nullable(),
    lasts_to_reset: z.boolean(),
  })
  .strict();
export const tokenFlowSchema = z
  .object({
    observed_at: z.number().int(),
    bucket_secs: z.number().int(),
    plan: planFlowSchema,
    stages: z.array(stageFlowSchema),
    models: z.array(modelUsageSchema),
    quota_left: z.array(quotaLeftSchema),
    unreadable_lines: z.number().int().nonnegative(),
  })
  .strict();

export const CODEX_PHASES = ["admitted", "starting", "running", "finalizing", "terminal"] as const;
export const CODEX_OUTCOMES = ["succeeded", "failed", "cancelled", "timed_out", "unknown"] as const;

/// One native codex worker invocation of a stage (`codex_jobs` in the status
/// snapshot). `thread_id` is null when the unit failed before a Codex thread
/// started; `ended_at` is null until the invocation is terminal.
export const codexJobSchema = z
  .object({
    provider: z.enum(["codex", "agy"]),
    unit_id: z.string(),
    invocation_id: z.string(),
    model: z.string(),
    effort: z.string(),
    phase: z.enum(CODEX_PHASES),
    outcome: z.enum(CODEX_OUTCOMES).nullable(),
    outcome_reason: z.string().nullable(),
    thread_id: z.string().nullable(),
    started_at: z.string(),
    ended_at: z.string().nullable(),
    deadline_secs: z.number().int().nonnegative(),
  })
  .strict();

export type TokenUsage = z.infer<typeof tokenUsageSchema>;
export type ModelUsage = z.infer<typeof modelUsageSchema>;
export type AgentFlow = z.infer<typeof agentFlowSchema>;
export type StageFlow = z.infer<typeof stageFlowSchema>;
export type Working = z.infer<typeof workingSchema>;
export type PlanFlow = z.infer<typeof planFlowSchema>;
export type QuotaLeft = z.infer<typeof quotaLeftSchema>;
export type TokenFlow = z.infer<typeof tokenFlowSchema>;
export type CodexJob = z.infer<typeof codexJobSchema>;
