import { busySchema } from "@/api/busy-schema";
import { gateStatsSchema } from "@/api/schema-gates";
import {
  codexJobSchema,
  laneSchema,
  tokenFlowSchema,
  tokenUsageSchema,
  workingArchiveSchema,
} from "@/api/token-schema";
import { z } from "@/api/zod";

export { busySchema, type Busy } from "@/api/busy-schema";
export * from "@/api/token-schema";

export const STAGE_STATUSES = [
  "waiting-for-deps",
  "queued",
  "executing",
  "waiting-for-input",
  "blocked",
  "completed",
  "needs-handoff",
  "skipped",
  "merge-conflict",
  "completed-with-failures",
  "merge-blocked",
  "needs-human-review",
  "needs-adjudication",
] as const;
export const stageStatusSchema = z.enum(STAGE_STATUSES);
export const stageTypeSchema = z.enum([
  "standard",
  "knowledge",
  "integration-verify",
  "knowledge-distill",
]);
export const activityStatusSchema = z.enum([
  "Idle",
  "Working",
  "Error",
  "Stale",
  "Busy",
  "Quiet",
  "Orphaned",
]);
export const failureTypeSchema = z.enum([
  "session-crash",
  "context-exhausted",
  "test-failure",
  "build-failure",
  "code-error",
  "timeout",
  "user-blocked",
  "merge-conflict",
  "infrastructure-error",
  "sandbox-setup-failure",
  "startup-refusal",
  "unknown",
]);
export const sessionTypeSchema = z.enum([
  "stage",
  "merge",
  "knowledge",
  "adjudication",
  "contract",
]);
/// A saved screen is the scrollback a session kept or the one screen a fullscreen session left.
export const historyKindSchema = z.enum(["history", "last_screen"]);
export const outgoingSessionExitReasonSchema = z.enum([
  "completed",
  "crashed",
  "context-ceiling",
  "stalled",
  "operator-stop",
  "criteria-blocked",
  "replaced",
]);
export const completionBlockerStateSchema = z.enum(["pending", "blocked", "ownership_unknown"]);
export const completionBlockerSchema = z
  .object({
    state: completionBlockerStateSchema,
    fingerprint: z.string(),
    failure_code: z.string(),
    summary: z.string().nullable(),
    commit: z.string(),
    repeat_count: z.number().int().nonnegative(),
    first_observed_at: z.string().nullable(),
    last_observed_at: z.string().nullable(),
    next_action: z.string(),
  })
  .strict();
export const failureInfoSchema = z.object({
  failure_type: failureTypeSchema,
  detected_at: z.string(),
  evidence: z.array(z.string()),
});
export const failingCriterionSchema = z.object({
  index: z.number().int().nonnegative(),
  command: z.string(),
  diagnostic: z.string().nullable(),
});
export const issueKindSchema = z.enum(["failure", "review", "merge-conflict", "adjudication"]);
export const issueDispositionSchema = z.enum([
  "resolved",
  "closed",
  "superseded",
  "reset",
  "retried",
  "rejected",
  "skipped",
  "accepted",
  "needs-evidence",
  "ruled",
  "unknown",
]);
// One issue a stage moved past (`StageIssue` in loom/src/models/stage/issue_history.rs).
// Every key is always present; text is whole, never cut.
export const stageIssueSchema = z
  .object({
    kind: issueKindSchema,
    failure_type: failureTypeSchema.nullable(),
    detected_at: z.string().nullable(),
    evidence: z.array(z.string()),
    ended_at: z.string(),
    ended_by: z.string(),
    disposition: issueDispositionSchema,
    dispute_id: z.number().int().nonnegative().nullable(),
  })
  .strict();
// The dashboard reads the failing criteria from the attention entry; the stage
// still carries them for the terminal renderers, and any other key is dropped.
export const blockDetailSchema = z.object({
  failing_criteria: z.array(failingCriterionSchema),
});
// A contract writer blocked on its frozen contracts' host job; null or absent otherwise.
export const contractTestingSchema = z.object({
  done: z.number().int().nonnegative(),
  total: z.number().int().nonnegative(),
  queued: z.boolean(),
  running_secs: z.number().int().nullable(),
});
export const PLAN_PHASES = ["contract", "executing", "adjudication", "retry", "waiting"] as const;
export const planPhaseSchema = z.enum(PLAN_PHASES);
// One span of a stage's persisted phase history (`PhaseSpan` in loom/src/models/stage).
// An open span has no `ended_at`; Rust writes it as null.
export const phaseSpanSchema = z
  .object({
    phase: planPhaseSchema,
    started_at: z.string(),
    ended_at: z.string().nullish(),
  })
  .strict();
export const stageSummarySchema = z
  .object({
    id: z.string(),
    name: z.string(),
    description: z.string().nullable(),
    summary: z.string().nullable(),
    status: stageStatusSchema,
    stage_type: stageTypeSchema,
    dependencies: z.array(z.string()),
    context_tokens: z.number().int().nullable(),
    elapsed_secs: z.number().int().nullable(),
    execution_secs: z.number().int().nullable(),
    completed_at: z.string().nullish(),
    phases: z.array(phaseSpanSchema).optional(),
    base_branch: z.string().nullable(),
    base_merged_from: z.array(z.string()),
    failure_info: failureInfoSchema.nullable(),
    activity_status: activityStatusSchema,
    last_tool: z.string().nullable(),
    last_activity: z.string().nullable(),
    staleness_secs: z.number().int().nullable(),
    context_ceiling_tokens: z.number().int().nullable(),
    review_reason: z.string().nullable(),
    review_notes: z.string().nullable(),
    merged: z.boolean(),
    merge_assumed: z.boolean(),
    cleanup_warning: z.string().nullable().optional(),
    merge_block: z.string().nullable().optional(),
    outgoing_session_exit_reason: outgoingSessionExitReasonSchema.optional(),
    completion_blocker: completionBlockerSchema.optional(),
    held: z.boolean(),
    retry_count: z.number().int(),
    max_retries: z.number().int().nullable(),
    pid: z.number().int().nullable(),
    session_alive: z.boolean(),
    model: z.string(),
    // The stage's resolved reasoning effort, the pair of `model`.
    effort: z.string(),
    // Newest invocation last; empty when the stage has no native codex workers.
    codex_jobs: z.array(codexJobSchema),
    session_type: sessionTypeSchema.nullable(),
    incoherence: z.string().nullable(),
    execution_models: z.array(z.string()),
    dispute_count: z.number().int(),
    judge_heartbeat_secs: z.number().int().nullable(),
    merge_resolver_session: z.string().optional(),
    merge_resolver_attempts: z.number().int().optional(),
    close_reason: z.string().optional(),
    acceptance: z.array(z.string()).optional(),
    terminal_history_session: z.string().optional(),
    terminal_history_kind: historyKindSchema.optional(),
    block_detail: blockDetailSchema.optional(),
    contract_testing: contractTestingSchema.nullish(),
    // The daemon verifying a stage whose disputes are all ruled; same shape as a freeze job.
    verdict_completing: contractTestingSchema.nullish(),
    // true while the stage's contract writer runs beside its stage session
    contract_writer: z.boolean().optional(),
    // Newest first by `ended_at`. The daemon always sends it; a fixture without it reads as empty.
    history: z.array(stageIssueSchema).default([]),
  })
  .strict();
export const mergeSummarySchema = z.object({
  merged: z.array(z.string()),
  pending: z.array(z.string()),
  conflicts: z.array(z.string()),
});
export const progressSummarySchema = z.object({
  total: z.number().int(),
  completed: z.number().int(),
  executing: z.number().int(),
  pending: z.number().int(),
  blocked: z.number().int(),
});
export const windowKindSchema = z.enum(["five-hour", "seven-day"]);
export const quotaWindowSchema = z.object({
  kind: windowKindSchema,
  used_percent: z.number(),
  resets_at: z.number().int().nullable(),
});
export const providerQuotaSchema = z.object({
  observed_at: z.number().int(),
  windows: z.array(quotaWindowSchema),
  plan: z.string().nullable(),
  error: z.string().nullable(),
});
export const quotaSnapshotSchema = z.object({
  claude: providerQuotaSchema.nullable(),
  codex: providerQuotaSchema.nullable(),
  agy: providerQuotaSchema.nullable().optional(),
});
export const stageEventSchema = z.object({
  at: z.string(),
  stage_id: z.string(),
  from: stageStatusSchema,
  to: stageStatusSchema,
  session: z.string().nullable(),
  session_type: sessionTypeSchema.nullish(),
  reason: z.string().nullable(),
});
// The finished-plan record (`PlanStatsRecord` in loom/src/plan_stats/record.rs). Rust writes
// every nullable field as an explicit null; `nullish` also tolerates a record without the key.
export const planStageStatsSchema = z
  .object({
    id: z.string(),
    name: z.string(),
    stage_type: stageTypeSchema,
    status: stageStatusSchema,
    started_at: z.string().nullish(),
    completed_at: z.string().nullish(),
    execution_secs: z.number().int().nonnegative(),
    model: z.string().nullish(),
    effort: z.string().nullish(),
    phases: z.array(phaseSpanSchema),
    tokens: tokenUsageSchema,
    review_rounds: z.number().int().nonnegative().optional(),
    gates: gateStatsSchema.optional(),
  })
  .strict();
export const planModelStatsSchema = z
  .object({
    model: z.string(),
    effort: z.string().nullish(),
    lane: laneSchema,
    agents: z.number().int().nonnegative(),
    tokens: tokenUsageSchema,
  })
  .strict();
export const planStatsSchema = z
  .object({
    schema_version: z.literal(2),
    plan_id: z.string(),
    plan_name: z.string(),
    project: z.string().nullish(),
    started_at: z.string(),
    ended_at: z.string(),
    wall_secs: z.number().int().nonnegative(),
    execution_secs: z.number().int().nonnegative(),
    totals: tokenUsageSchema,
    stages: z.array(planStageStatsSchema),
    models: z.array(planModelStatsSchema),
    languages: z.array(z.string()).optional(),
    working: workingArchiveSchema.optional(),
  })
  .strict();
export const statusDataSchema = z.object({
  stages: z.array(stageSummarySchema),
  merge: mergeSummarySchema,
  progress: progressSummarySchema,
  plan_name: z.string().nullable(),
  quota: quotaSnapshotSchema,
  tokens: tokenFlowSchema.optional(),
  plan_stats: planStatsSchema.optional(),
  activity: z.array(stageEventSchema),
});
export const alternativeSchema = z.object({
  when: z.string(),
  command: z.string(),
});
export const attentionSchema = z.object({
  id: z.string(),
  name: z.string(),
  label: z.string(),
  status: stageStatusSchema,
  command: z.string().nullable(),
  command_when: z.string().nullable(),
  alternatives: z.array(alternativeSchema),
  note: z.string().nullable(),
  automatic: z.boolean(),
  failure_type: failureTypeSchema.nullable(),
  failure_label: z.string().nullable(),
  evidence: z.array(z.string()),
  review_reason: z.string().nullable(),
  reason: z.string().nullable(),
  acceptance: z.array(z.string()),
  failing_criteria: z.array(failingCriterionSchema),
  terminal_history: z.boolean(),
  terminal_history_kind: historyKindSchema.optional(),
  cleanup_warning: z.string().nullable(),
  has_human_review_choices: z.boolean(),
  dispute_count: z.number().int().nullable(),
  judge_heartbeat_secs: z.number().int().nullable(),
});
export const alertSchema = z.object({
  severity: z.enum(["info", "warning", "critical"]),
  text: z.string(),
});
export const daemonStateSchema = z.enum(["running", "process-only", "not-running", "unreachable"]);
export const snapshotSchema = z
  .object({
    status: statusDataSchema,
    attention: z.array(attentionSchema),
    alerts: z.array(alertSchema),
    daemon: daemonStateSchema,
    tick_age_secs: z.number().int().nullable(),
    busy: busySchema.nullable().default(null),
    source: z.enum(["daemon", "files"]),
    terminals: z.boolean(),
    notice: z.string().optional(),
    generated_at: z.string(),
    version: z.string(),
  })
  .strict();

// Token flow and the finished-plan record are overlays of `status`: a frame whose only
// defects sit inside them parses with those blocks absent, so ordinary status still
// renders. Any other defect fails the frame exactly as `snapshotSchema.safeParse` does.
const OVERLAY_KEYS: PropertyKey[] = ["tokens", "plan_stats"];

export function parseSnapshot(raw: unknown): ReturnType<typeof snapshotSchema.safeParse> {
  const result = snapshotSchema.safeParse(raw);
  if (result.success) return result;
  const issues = result.error.issues;
  if (!issues.every((i) => i.path[0] === "status" && OVERLAY_KEYS.includes(i.path[1]))) {
    return result;
  }
  // Every issue is under `status`, so zod has already walked it as an object.
  const frame = raw as { status: Record<string, unknown> };
  const status = { ...frame.status };
  issues.forEach((i) => delete status[String(i.path[1])]);
  return snapshotSchema.safeParse({ ...frame, status });
}

export type PlanPhase = z.infer<typeof planPhaseSchema>;
export type PhaseSpan = z.infer<typeof phaseSpanSchema>;
export type PlanStats = z.infer<typeof planStatsSchema>;
export type PlanStageStats = z.infer<typeof planStageStatsSchema>;
export type PlanModelStats = z.infer<typeof planModelStatsSchema>;
export type StageStatus = z.infer<typeof stageStatusSchema>;
export type SessionType = z.infer<typeof sessionTypeSchema>;
export type HistoryKind = z.infer<typeof historyKindSchema>;
export type StageSummary = z.infer<typeof stageSummarySchema>;
export type StatusData = z.infer<typeof statusDataSchema>;
export type FailingCriterion = z.infer<typeof failingCriterionSchema>;
export type IssueKind = z.infer<typeof issueKindSchema>;
export type StageIssue = z.infer<typeof stageIssueSchema>;
export type Attention = z.infer<typeof attentionSchema>;
export type Alternative = z.infer<typeof alternativeSchema>;
export type Alert = z.infer<typeof alertSchema>;
export type DaemonState = z.infer<typeof daemonStateSchema>;
export type FailureType = z.infer<typeof failureTypeSchema>;
export type ActivityStatus = z.infer<typeof activityStatusSchema>;
export type SessionExitReason = z.infer<typeof outgoingSessionExitReasonSchema>;
export type OutgoingSessionExitReason = SessionExitReason;
export type CompletionBlockerState = z.infer<typeof completionBlockerStateSchema>;
export type CompletionBlocker = z.infer<typeof completionBlockerSchema>;
export type Snapshot = z.infer<typeof snapshotSchema>;
export type WindowKind = z.infer<typeof windowKindSchema>;
export type QuotaWindow = z.infer<typeof quotaWindowSchema>;
export type ProviderQuota = z.infer<typeof providerQuotaSchema>;
export type QuotaSnapshot = z.infer<typeof quotaSnapshotSchema>;
