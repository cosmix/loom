import { expect, it } from "vitest";

import type { InboxItemView, InboxSummary } from "@/plan/api/schema-inbox";

import { readSummary } from "./use-inbox-list";

function item(key: string, patch: Partial<InboxItemView> = {}): InboxItemView {
  return {
    key,
    feature: "demo",
    kind: "mention",
    actor: null,
    place: { kind: "feature" },
    count: 1,
    excerpt: key,
    at: "2026-12-05T10:00:00Z",
    unread: true,
    waiting: null,
    actor_view: null,
    feature_name: "Demo",
    place_label: "Overview",
    waiting_name: null,
    ...patch,
  };
}

// 7 unread in all: the list shows 2 of them, a standalone one among them.
const items = [item("a"), item("b", { feature: "" }), item("c", { unread: false })];
const summary: InboxSummary = {
  unread: 7,
  waiting: [],
  per_feature: [
    { feature: "demo", unread: 5 },
    { feature: "other", unread: 1 },
  ],
};

it("test_count_only_listed_unread_items_when_marking_read", () => {
  expect(readSummary(summary, items, { keys: ["a", "b", "c"], read: true })).toEqual({
    unread: 5,
    waiting: [],
    per_feature: [
      { feature: "demo", unread: 4 },
      { feature: "other", unread: 1 },
    ],
  });
});

it("test_count_a_read_item_again_when_marking_unread", () => {
  const next = readSummary(summary, items, { keys: ["c"], read: false });
  expect(next.unread).toBe(8);
  expect(next.per_feature[0]).toEqual({ feature: "demo", unread: 6 });
});

it("test_clear_every_count_when_marking_all_read", () => {
  const waiting = [item("p", { waiting: { kind: "waiting" } })];
  expect(readSummary({ ...summary, waiting }, items, null)).toEqual({
    unread: 0,
    waiting: [{ ...waiting[0], unread: false }],
    per_feature: [],
  });
});
