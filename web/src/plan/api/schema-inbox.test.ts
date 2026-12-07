import { expect, it } from "vitest";

import { socketMessageSchema } from "@/plan/api/schema";
import { inboxOkSchema, inboxViewSchema, seenViewSchema } from "./schema-inbox";

const item = {
  key: "prompt:request",
  feature: "demo",
  kind: "prompt",
  actor: null,
  place: { kind: "room", chat: "chat", request: "request" },
  count: 1,
  excerpt: "Read a file",
  at: "2026-12-05T10:00:00Z",
  unread: true,
  waiting: { kind: "waiting" },
  actor_view: null,
  feature_name: "Demo",
  place_label: "Kickoff",
  waiting_name: null,
};

const mention = {
  feature: "alpha",
  chat: "c1",
  title: "loom plan: chat",
  count: 2,
  authors: ["Dana", "Bo"],
  at: "2026-12-05T10:00:00+00:00",
};

it("test_parse_inbox_frames_with_flat_items", () => {
  const summary = {
    type: "inbox",
    event: "summary",
    unread: 1,
    waiting: [item],
    per_feature: [{ feature: "demo", unread: 1 }],
    chat_mentions: [mention],
  };
  const changed = { type: "inbox", event: "changed", feature: "demo" };
  expect(socketMessageSchema.parse(summary)).toEqual(summary);
  expect(socketMessageSchema.parse(changed)).toEqual(changed);
  expect(socketMessageSchema.safeParse({ ...changed, feature: undefined }).success).toBe(false);
  expect(socketMessageSchema.safeParse({ ...summary, unread: -1 }).success).toBe(false);
});

it("test_require_chat_mentions_on_the_summary_frame_and_the_http_view", () => {
  const counts = { unread: 1, waiting: [], per_feature: [{ feature: "alpha", unread: 1 }] };
  const frame = { type: "inbox", event: "summary", ...counts, chat_mentions: [mention] };
  expect(socketMessageSchema.parse(frame)).toEqual(frame);
  expect(socketMessageSchema.safeParse({ ...frame, chat_mentions: undefined }).success).toBe(false);
  expect(
    socketMessageSchema.safeParse({ ...frame, chat_mentions: [{ ...mention, authors: "Dana" }] })
      .success,
  ).toBe(false);
  expect(
    socketMessageSchema.safeParse({ ...frame, chat_mentions: [{ ...mention, count: -1 }] }).success,
  ).toBe(false);
  const view = {
    items: [],
    total: 0,
    summary: { ...counts, chat_mentions: [mention] },
    read_period_days: 30,
  };
  expect(inboxViewSchema.parse(view)).toEqual(view);
  const { chat_mentions: _gone, ...bare } = view.summary;
  expect(inboxViewSchema.safeParse({ ...view, summary: bare }).success).toBe(false);
});

it("test_parse_inbox_http_with_nullable_fields", () => {
  const answered = { ...item, waiting: { kind: "answered_by", person: "ada" } };
  const summary = {
    unread: 1,
    waiting: [],
    per_feature: [{ feature: "demo", unread: 1 }],
    chat_mentions: [],
  };
  const view = { items: [answered], total: 3, summary, read_period_days: 30 };
  expect(inboxViewSchema.parse(view)).toEqual(view);
  expect(
    inboxViewSchema.safeParse({
      ...view,
      items: [{ ...answered, waiting: { kind: "answered_by" } }],
    }).success,
  ).toBe(false);
  expect(
    inboxViewSchema.safeParse({ ...view, items: [{ ...answered, waiting_name: undefined }] })
      .success,
  ).toBe(false);
  expect(inboxViewSchema.safeParse({ ...view, summary: undefined }).success).toBe(false);
  expect(inboxViewSchema.safeParse({ ...view, total: undefined }).success).toBe(false);

  const seen = {
    changed: [
      { doc_key: "new", doc_path: "doc/new.md", from: null, to: "latest" },
      { doc_key: "removed", doc_path: "doc/removed.md", from: "before", to: null },
    ],
  };
  expect(seenViewSchema.parse(seen)).toEqual(seen);
  expect(inboxOkSchema.parse({ ok: true })).toEqual({ ok: true });
  expect(inboxOkSchema.safeParse({ ok: false }).success).toBe(false);
});
