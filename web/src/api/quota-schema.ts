import { z } from "@/api/zod";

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
export type WindowKind = z.infer<typeof windowKindSchema>;
export type QuotaWindow = z.infer<typeof quotaWindowSchema>;
export type ProviderQuota = z.infer<typeof providerQuotaSchema>;
export type QuotaSnapshot = z.infer<typeof quotaSnapshotSchema>;
