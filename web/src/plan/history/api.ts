import { z } from "@/api/zod";
import { apiGet, apiPost } from "@/plan/api/client";
import { docRel } from "@/plan/files/address";

const personSchema = z.strictObject({ id: z.string(), name: z.string() });
export const authorViewSchema = z.discriminatedUnion("kind", [
  z.strictObject({ kind: z.literal("person"), ...personSchema.shape }),
  z.strictObject({ kind: z.literal("claude"), chat: z.string(), asker: personSchema.optional() }),
  z.strictObject({
    kind: z.literal("suggestion"),
    suggester: personSchema,
    accepted_by: personSchema,
  }),
  z.strictObject({ kind: z.literal("repository"), name: z.string().optional() }),
]);
const creditSchema = z.strictObject({
  role: z.enum(["contributor", "asker", "restorer", "settler", "suggester", "accepter"]),
  author: authorViewSchema,
});
export const versionKindSchema = z.enum([
  "edit",
  "claude_turn",
  "settle",
  "restore",
  "repository_change",
  "commit",
]);
const natural = z.int().nonnegative();
const byteRange = z.tuple([natural, natural]).refine(([start, end]) => start <= end);
const commitInfoSchema = z.strictObject({
  author: z.string(),
  short_id: z.string(),
  message: z.string(),
});
export const versionViewSchema = z.strictObject({
  id: z.string(),
  kind: versionKindSchema,
  made_at: natural.max(8_640_000_000_000_000),
  people: z.array(creditSchema),
  chat: z.string().optional(),
  added: natural,
  removed: natural,
  settled: z.boolean().optional(),
  checkpoints: z.int().positive(),
  group: z.string(),
  commit: commitInfoSchema.optional(),
  restored: z.strictObject({ version: z.string(), block: z.boolean() }).optional(),
});
export const historyPageSchema = z.strictObject({
  feature: z.string(),
  versions: z.array(versionViewSchema),
  more: z.boolean(),
});
const featureHistoryEntrySchema = z.strictObject({
  path: z.string(),
  gone: z.boolean(),
  version: versionViewSchema,
});
export const featureHistoryPageSchema = z.strictObject({
  feature: z.string(),
  versions: z.array(featureHistoryEntrySchema),
  more: z.boolean(),
});
const passageSchema = z.strictObject({
  before: byteRange,
  after: byteRange,
  block: natural,
  author: authorViewSchema.optional(),
  git_author: z.string().optional(),
});
export const comparisonViewSchema = z.strictObject({
  feature: z.string(),
  before: z.string(),
  after: z.string(),
  from: z.string().optional(),
  to: z.string(),
  passages: z.array(passageSchema),
  contributors: z.array(authorViewSchema),
});
const openPersonSchema = z.strictObject({
  id: z.string(),
  display_name: z.string(),
  email: z.string().optional(),
  avatar: z.string().optional(),
});
const runningTurnSchema = z.strictObject({ chat: z.string(), turn: z.string() });
export const restorePreviewSchema = z.strictObject({
  open_by: z.array(openPersonSchema),
  running_turn: runningTurnSchema.optional(),
  has_errors: z.boolean(),
  locked: z.boolean(),
});
const blockRefSchema = z.strictObject({
  to: z.string(),
  before: byteRange,
  after: byteRange,
  expected: z.string().optional(),
});
export const restoreRequestSchema = z.strictObject({
  path: z.string(),
  version: z.string(),
  with_errors: z.boolean(),
  block: blockRefSchema.optional(),
});
export const restoreReplySchema = z.strictObject({ version: z.string() });

export type Person = z.infer<typeof personSchema>;
export type AuthorView = z.infer<typeof authorViewSchema>;
export type Credit = z.infer<typeof creditSchema>;
export type VersionKind = z.infer<typeof versionKindSchema>;
export type CommitInfo = z.infer<typeof commitInfoSchema>;
export type VersionView = z.infer<typeof versionViewSchema>;
export type HistoryPage = z.infer<typeof historyPageSchema>;
export type FeatureHistoryEntry = z.infer<typeof featureHistoryEntrySchema>;
export type FeatureHistoryPage = z.infer<typeof featureHistoryPageSchema>;
export type Passage = z.infer<typeof passageSchema>;
export type ComparisonView = z.infer<typeof comparisonViewSchema>;
export type RestorePreview = z.infer<typeof restorePreviewSchema>;
export type RestoreRequest = z.infer<typeof restoreRequestSchema>;
export type RestoreReply = z.infer<typeof restoreReplySchema>;

export interface HistoryQuery {
  before?: string;
  kind?: VersionKind;
  person?: string;
  group?: string;
}

export interface ComparisonQuery {
  from?: string;
  to?: string;
}

function historyUrl(route: string, fields: Record<string, string | undefined>): string {
  const query = new URLSearchParams();
  for (const [key, value] of Object.entries(fields)) {
    if (value !== undefined) query.set(key, value);
  }
  return `/api/history${route}?${query}`;
}

export function fetchHistory(path: string, query: HistoryQuery = {}, signal?: AbortSignal) {
  return apiGet(historyUrl("", { path: docRel(path), ...query }), historyPageSchema, signal);
}

export function fetchFeatureHistory(feature: string, before?: string, signal?: AbortSignal) {
  return apiGet(historyUrl("/feature", { feature, before }), featureHistoryPageSchema, signal);
}

export function fetchComparison(path: string, query: ComparisonQuery = {}, signal?: AbortSignal) {
  return apiGet(
    historyUrl("/compare", { path: docRel(path), ...query }),
    comparisonViewSchema,
    signal,
  );
}

export function fetchRestorePreview(path: string, version?: string, signal?: AbortSignal) {
  return apiGet(
    historyUrl("/restore-preview", { path: docRel(path), version }),
    restorePreviewSchema,
    signal,
  );
}

export function restoreVersion(request: RestoreRequest) {
  return apiPost(
    "/api/history/restore",
    { ...request, path: docRel(request.path) },
    restoreReplySchema,
    { contentType: "json" },
  );
}
