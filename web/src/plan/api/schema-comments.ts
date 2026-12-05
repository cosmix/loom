import { z } from "@/api/zod";

import { personViewSchema } from "./schema-person";

const uint32 = z.number().int().min(0).max(0xffffffff);
const threadKindSchema = z.enum(["passage", "document", "change_request"]);
const anchorPlacementSchema = z.enum(["anchored", "passage_removed", "document_removed"]);
const passageSchema = z.strictObject({
  doc_path: z.string(),
  quote: z.string(),
  start: uint32,
  end: uint32,
});

export const anchorViewSchema = passageSchema.extend({
  doc_key: z.string(),
  start: uint32.nullable(),
  end: uint32.nullable(),
  placement: anchorPlacementSchema,
});

export const suggestionViewSchema = z.strictObject({
  id: z.string(),
  against_text: z.string(),
  replacement: z.string(),
  state: z.enum(["pending", "accepting", "accepted", "rejected"]),
  answered_by: personViewSchema.nullable(),
  answered_at: z.string().nullable(),
});

export const commentViewSchema = z.strictObject({
  id: z.string(),
  author: personViewSchema,
  body: z.string(),
  mentions: z.array(z.string()),
  created_at: z.string(),
  edited_at: z.string().nullable(),
  deleted: z.boolean(),
  suggestion: suggestionViewSchema.nullable(),
});

export const threadViewSchema = z.strictObject({
  id: z.string(),
  feature: z.string(),
  doc_key: z.string(),
  doc_path: z.string(),
  kind: threadKindSchema,
  anchors: z.array(anchorViewSchema),
  placement: z.enum([...anchorPlacementSchema.options, "document"]),
  summary_id: z.string().nullable(),
  summary_quote: z.string().nullable(),
  state: z.enum(["open", "resolved"]),
  resolved_by: personViewSchema.nullable(),
  resolved_at: z.string().nullable(),
  created_by: personViewSchema,
  created_at: z.string(),
  last_activity_at: z.string(),
  comments: z.array(commentViewSchema),
});

export const docCountSchema = z.strictObject({
  doc_key: z.string(),
  doc_path: z.string(),
  open: uint32,
});

const comments = { type: z.literal("comments"), feature: z.string() };

export const commentsMessageSchema = z.discriminatedUnion("event", [
  z.strictObject({ ...comments, event: z.literal("thread"), thread: threadViewSchema }),
  z.strictObject({ ...comments, event: z.literal("thread_gone"), id: z.string() }),
  z.strictObject({ ...comments, event: z.literal("counts"), docs: z.array(docCountSchema) }),
]);
export type CommentsMessage = z.infer<typeof commentsMessageSchema>;

export const commentsMessageOption = z
  .looseObject({ type: comments.type })
  .refine((frame): frame is CommentsMessage => commentsMessageSchema.safeParse(frame).success);

export const commentsViewSchema = z.strictObject({
  threads: z.array(threadViewSchema),
  counts: z.array(docCountSchema),
});

export const summaryCommentsSchema = z.strictObject({
  summary_id: z.string(),
  by_sentence: z.record(z.string(), z.array(z.string())),
  not_in_summary: z.array(z.string()),
  threads: z.array(threadViewSchema),
  passages: z.record(z.string(), z.array(passageSchema)),
});

export const threadResultSchema = z.strictObject({ thread: threadViewSchema });
export const deleteCommentResultSchema = z.strictObject({ thread: threadViewSchema.nullable() });
export const acceptSuggestionResultSchema = z.strictObject({
  outcome: z.enum(["applied", "confirm_changed", "confirm_invalid", "removed", "answered"]),
  now: z.string().optional(),
  // oxlint-disable-next-line unicorn/no-thenable -- wire field name
  then: z.string().optional(),
  errors: z.array(z.string()).optional(),
});

export const COMMENT_BODY_LIMIT = 10_000;
// Match the server's chars().count(). Document offsets still use UTF-16 code units.
const commentBodySchema = z
  .string()
  .refine((body) => Array.from(body).length <= COMMENT_BODY_LIMIT, {
    message: "A comment can contain at most 10,000 characters.",
  });
const suggestionInputSchema = z.strictObject({ replacement: z.string() });
export const startThreadInputSchema = z.strictObject({
  feature: z.string(),
  doc_path: z.string(),
  kind: z.enum(["passage", "document"]),
  anchors: z.array(passageSchema),
  summary_id: z.string().optional(),
  summary_quote: z.string().optional(),
  body: commentBodySchema,
  suggestion: suggestionInputSchema.optional(),
});
export const replyInputSchema = z.strictObject({
  thread: z.string(),
  body: commentBodySchema,
  suggestion: suggestionInputSchema.optional(),
});
export const editCommentInputSchema = z.strictObject({
  comment: z.string(),
  body: commentBodySchema,
});
export const acceptSuggestionInputSchema = z.strictObject({
  id: z.string(),
  seen: z.string().nullish(),
  confirm: z.enum(["changed", "invalid"]).nullish(),
});

export type ThreadView = z.infer<typeof threadViewSchema>;
export type AnchorView = z.infer<typeof anchorViewSchema>;
export type CommentView = z.infer<typeof commentViewSchema>;
export type SuggestionView = z.infer<typeof suggestionViewSchema>;
export type DocCount = z.infer<typeof docCountSchema>;
export type CommentsView = z.infer<typeof commentsViewSchema>;
export type SummaryComments = z.infer<typeof summaryCommentsSchema>;
export type SummaryPassage = z.infer<typeof passageSchema>;
export type StartThreadInput = z.infer<typeof startThreadInputSchema>;
export type ReplyInput = z.infer<typeof replyInputSchema>;
export type EditCommentInput = z.infer<typeof editCommentInputSchema>;
export type AcceptSuggestionInput = z.infer<typeof acceptSuggestionInputSchema>;
export type AcceptSuggestionResult = z.infer<typeof acceptSuggestionResultSchema>;
