import { expect, it } from "vitest";

import { planMessageSchema } from "@/plan/api/schema";

import feature from "./fixtures/comments-feature.json";
import frames from "./fixtures/comments-frames.json";
import {
  acceptSuggestionResultSchema,
  COMMENT_BODY_LIMIT,
  commentsViewSchema,
  deleteCommentResultSchema,
  replyInputSchema,
  summaryCommentsSchema,
} from "./schema-comments";

it("test_read_comments_accepts_multi_document_anchors_and_distinct_counts", () => {
  const parsed = commentsViewSchema.parse(feature);
  const [thread] = parsed.threads;
  expect(thread.anchors).toHaveLength(3);
  expect(parsed.counts.map(({ open }) => open)).toEqual([1, 1]);
  const passage = { doc_path: thread.doc_path, quote: "🥁", start: 2, end: 4 };
  const summary = {
    summary_id: "alpha:overview",
    by_sentence: { "sentence-1": [thread.id] },
    not_in_summary: [],
    threads: [thread],
    passages: { "sentence-1": [passage] },
  };
  expect(summaryCommentsSchema.parse(summary)).toEqual(summary);
});

it("test_parse_comment_frames_enforces_each_events_shape", () => {
  const thread = {
    type: "comments",
    event: "thread",
    feature: "alpha",
    thread: feature.threads[0],
  };
  for (const frame of [...frames, thread]) {
    expect(planMessageSchema.parse(frame)).toEqual(frame);
    expect(planMessageSchema.safeParse({ ...frame, extra: true }).success).toBe(false);
  }
  expect(planMessageSchema.safeParse({ ...thread, event: "unknown" }).success).toBe(false);
});

it("test_reply_limit_counts_unicode_code_points", () => {
  const input = { thread: "thread-1", body: "🎵".repeat(COMMENT_BODY_LIMIT) };
  expect(replyInputSchema.safeParse(input).success).toBe(true);
  expect(replyInputSchema.safeParse({ ...input, body: `${input.body}a` }).success).toBe(false);
});

it("test_mutation_answers_read_thread_removal_and_suggestion_confirmation", () => {
  expect(deleteCommentResultSchema.parse({ thread: null })).toEqual({ thread: null });
  const changed = {
    outcome: "confirm_changed",
    now: "Current text",
    // oxlint-disable-next-line unicorn/no-thenable -- wire field name
    then: "Original text",
  };
  expect(acceptSuggestionResultSchema.parse(changed)).toEqual(changed);
  expect(acceptSuggestionResultSchema.safeParse({ outcome: "confirm" }).success).toBe(false);
});
