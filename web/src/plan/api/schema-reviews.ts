import { z } from "@/api/zod";

import { personViewSchema } from "./schema-person";

const openThreads = z.number().int().min(0).max(4_294_967_295);

export const reviewAnswerSchema = z.strictObject({
  verdict: z.enum(["approve", "changes"]),
  version: z.string(),
  note: z.string().nullable(),
  thread: z.string().nullable(),
  at: z.string(),
});

export const reviewerViewSchema = z.strictObject({
  person: personViewSchema,
  state: z.enum(["requested", "approved", "stale", "changes_requested", "withdrawn"]),
  version: z.string().nullable(),
  unrequested: z.boolean(),
  requested_by: personViewSchema.nullable(),
  note: z.string().nullable(),
  thread: z.string().nullable(),
  at: z.string().nullable(),
  withdrawn_reason: z.enum(["owner", "cannot_comment"]).nullable(),
  changed_since: z.boolean().optional(),
  history: z.array(reviewAnswerSchema).optional(),
});

export const settledViewSchema = z.strictObject({
  by: personViewSchema,
  at: z.string(),
  version: z.string(),
});

export const reviewPanelViewSchema = z.strictObject({
  doc_key: z.string(),
  doc_path: z.string(),
  reviewers: z.array(reviewerViewSchema),
  open_threads: openThreads,
  settled: settledViewSchema.nullable(),
  current_version: z.string().nullable().optional(),
});

export const reviewsMessageSchema = z.strictObject({
  type: z.literal("reviews"),
  event: z.literal("panel"),
  feature: z.string(),
  doc_path: z.string(),
  panel: reviewPanelViewSchema,
});

export const settleSnapshotViewSchema = z.strictObject({
  version: z.string(),
  settled_by: personViewSchema,
  settled_at: z.string(),
  reviewers: z.array(reviewerViewSchema),
  open_threads: openThreads,
});

export const settlePreviewSchema = z.strictObject({
  reviewers: z.array(reviewerViewSchema),
  open_threads: openThreads,
  warnings: z.array(z.string()),
});

export const reviewCandidateSchema = z.strictObject({
  person: personViewSchema,
  role: z.enum(["viewer", "commenter", "editor", "owner"]),
});

export const reviewCandidatesSchema = z.strictObject({
  candidates: z.array(reviewCandidateSchema),
});

export type ReviewsMessage = z.infer<typeof reviewsMessageSchema>;
export type ReviewPanelView = z.infer<typeof reviewPanelViewSchema>;
export type ReviewerView = z.infer<typeof reviewerViewSchema>;
export type SettledView = z.infer<typeof settledViewSchema>;
export type SettleSnapshotView = z.infer<typeof settleSnapshotViewSchema>;
export type SettlePreview = z.infer<typeof settlePreviewSchema>;
export type ReviewCandidate = z.infer<typeof reviewCandidateSchema>;
