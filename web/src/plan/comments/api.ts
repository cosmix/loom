import type { z } from "@/api/zod";
import { apiGet, apiPost, type ApiResult } from "@/plan/api/client";
import {
  acceptSuggestionInputSchema,
  acceptSuggestionResultSchema,
  commentsViewSchema,
  deleteCommentResultSchema,
  editCommentInputSchema,
  replyInputSchema,
  startThreadInputSchema,
  summaryCommentsSchema,
  threadResultSchema,
  type AcceptSuggestionInput,
  type EditCommentInput,
  type ReplyInput,
  type StartThreadInput,
} from "@/plan/api/schema-comments";
import { repoRel } from "@/plan/files/address";

const ROOT = "/api/comments";
const json = { contentType: "json" } as const;

export function getComments(feature: string, docPath?: string, signal?: AbortSignal) {
  const params = new URLSearchParams({ feature });
  if (docPath !== undefined) params.set("doc", repoRel(docPath));
  return apiGet(`${ROOT}?${params}`, commentsViewSchema, signal);
}

export function getSummaryComments(feature: string, summary: string, signal?: AbortSignal) {
  const params = new URLSearchParams({ feature, summary });
  return apiGet(`${ROOT}/summary?${params}`, summaryCommentsSchema, signal);
}

function postComment<I, O>(
  route: string,
  input: I,
  inputSchema: z.ZodType<I>,
  resultSchema: z.ZodType<O>,
): Promise<ApiResult<O>> {
  const parsed = inputSchema.safeParse(input);
  if (!parsed.success) {
    return Promise.resolve({
      ok: false,
      status: 0,
      error: "invalid_input",
      message: parsed.error.issues[0]?.message ?? "Invalid comment input",
    });
  }
  return apiPost(`${ROOT}/${route}`, parsed.data, resultSchema, json);
}

export function startThread(input: StartThreadInput) {
  return postComment("thread", input, startThreadInputSchema, threadResultSchema);
}

export function replyToThread(input: ReplyInput) {
  return postComment("reply", input, replyInputSchema, threadResultSchema);
}

export function editComment(input: EditCommentInput) {
  return postComment("edit", input, editCommentInputSchema, threadResultSchema);
}

export function deleteComment(comment: string) {
  return apiPost(`${ROOT}/delete`, { comment }, deleteCommentResultSchema, json);
}

export function resolveThread(thread: string) {
  return apiPost(`${ROOT}/resolve`, { thread }, threadResultSchema, json);
}

export function reopenThread(thread: string) {
  return apiPost(`${ROOT}/reopen`, { thread }, threadResultSchema, json);
}

export function acceptSuggestion(input: AcceptSuggestionInput) {
  return postComment(
    "suggestion/accept",
    input,
    acceptSuggestionInputSchema,
    acceptSuggestionResultSchema,
  );
}

export function rejectSuggestion(id: string) {
  return apiPost(`${ROOT}/suggestion/reject`, { id }, threadResultSchema, json);
}
