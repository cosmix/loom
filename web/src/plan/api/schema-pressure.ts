import { z } from "@/api/zod";

const u32 = z.number().int().min(0).max(4294967295);
const u64 = z.number().int().min(0);

export const pressureStepKindSchema = z.enum(["claude_pressure", "codex", "agy", "claude_address"]);
export const stepStateSchema = z.enum(["running", "done", "failed", "stopped", "skipped"]);
export const codexStateSchema = z.enum(["running", "review_written", "no_review", "failed"]);
export const agyStateSchema = z.enum(["running", "review_written", "no_review", "failed"]);
export const runEndKindSchema = z.enum(["recorded", "stopped", "failed", "interrupted"]);

export const pressureSlotsSchema = z.strictObject({
  rounds: u32,
  claude_model: z.string(),
  claude_effort: z.string(),
  codex_model: z.string(),
  codex_effort: z.string(),
  agy_model: z.string(),
  agy_effort: z.string(),
  address_model: z.string(),
  address_effort: z.string(),
});
export const configBlockSchema = z.strictObject({
  reason: z.string(),
  changed: z.array(z.string()),
});
export const pressureOptionsSchema = z.strictObject({
  available: z.boolean(),
  disabled_reason: z.string().nullable(),
  /** Why Codex cannot run, or null: the run is then the Claude review only. */
  codex_missing: z.string().nullable(),
  /** Why agy cannot run, or null: an agy review is then offered. */
  agy_missing: z.string().nullable(),
  plans: z.array(z.string()),
  defaults: pressureSlotsSchema,
  claude_models: z.array(z.string()),
  claude_efforts: z.array(z.string()),
  codex_models: z.array(z.string()),
  codex_efforts: z.array(z.string()),
  agy_models: z.array(z.string()),
  /** The efforts of each agy model, by model id. */
  agy_efforts: z.record(z.string(), z.array(z.string())),
  running: z.boolean(),
  pauses_chats: z.boolean(),
  config_block: configBlockSchema.nullable(),
});
export const codexStatusSchema = z.strictObject({
  model: z.string(),
  state: codexStateSchema,
  report_path: z.string().nullable(),
  log_tail: z.string().nullable(),
});
export const agyStatusSchema = z.strictObject({
  model: z.string(),
  state: agyStateSchema,
  report_path: z.string().nullable(),
  error: z.string().nullable(),
});
export const tokenTotalsSchema = z.strictObject({
  input: u64,
  cache_write: u64,
  cache_read: u64,
  output: u64,
});
export const pressureStepViewSchema = z.strictObject({
  round: u32,
  kind: pressureStepKindSchema,
  session_id: z.string().nullable(),
  model: z.string(),
  effort: z.string(),
  state: stepStateSchema,
  started_ms: u64,
  ended_ms: u64.nullable(),
  tokens: tokenTotalsSchema.nullable(),
  codex: codexStatusSchema.nullable(),
  agy: agyStatusSchema.nullable(),
  edits: z.array(z.string()),
  reply: z.string().nullable(),
});
export const pressureEndSchema = z.strictObject({
  kind: runEndKindSchema,
  by: z.string().nullable(),
  step: z.string().nullable(),
  reason: z.string().nullable(),
  line: z.string().nullable(),
});
export const pressureRunSchema = z.strictObject({
  plan: z.string(),
  rounds: u32,
  round: u32,
  step: pressureStepKindSchema,
  started_ms: u64,
  tokens_total: u64,
  steps: z.array(pressureStepViewSchema),
  /** Whether the Codex review is part of this run. */
  codex: z.boolean(),
  /** Whether the agy review is part of this run. */
  agy: z.boolean(),
  ended: pressureEndSchema.nullable(),
});
export const pressureMessageSchemas = [
  z.strictObject({ type: z.literal("pressure_run"), ...pressureRunSchema.shape }),
  z.strictObject({ type: z.literal("pressure_options_changed") }),
] as const;

export type PressureStepKind = z.infer<typeof pressureStepKindSchema>;
export type StepState = z.infer<typeof stepStateSchema>;
export type CodexState = z.infer<typeof codexStateSchema>;
export type AgyState = z.infer<typeof agyStateSchema>;
export type RunEndKind = z.infer<typeof runEndKindSchema>;
export type PressureSlots = z.infer<typeof pressureSlotsSchema>;
export type ConfigBlock = z.infer<typeof configBlockSchema>;
export type PressureOptions = z.infer<typeof pressureOptionsSchema>;
export type CodexStatus = z.infer<typeof codexStatusSchema>;
export type AgyStatus = z.infer<typeof agyStatusSchema>;
export type TokenTotals = z.infer<typeof tokenTotalsSchema>;
export type PressureStepView = z.infer<typeof pressureStepViewSchema>;
export type PressureEnd = z.infer<typeof pressureEndSchema>;
export type PressureRunView = z.infer<typeof pressureRunSchema>;
