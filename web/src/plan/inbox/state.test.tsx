import { act, cleanup, render } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, expect, it, vi } from "vitest";

import { chatMentionsAtom } from "@/plan/chat/chat-mentions";
import { connectionEpochAtom } from "@/plan/state/atoms";

import { applyInboxMessageAtom, inboxChangedAtom, inboxSummaryAtom, useInboxFeed } from "./state";

function Feed(): null {
  useInboxFeed(true);
  return null;
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("test_take_the_pushed_summary_on_reconnect_without_fetching", () => {
  const fetch = vi.fn();
  vi.stubGlobal("fetch", fetch);
  const store = createStore();
  render(
    <Provider store={store}>
      <Feed />
    </Provider>,
  );
  const summary = { unread: 1, waiting: [], per_feature: [{ feature: "demo", unread: 1 }] };
  act(() =>
    store.set(applyInboxMessageAtom, {
      type: "inbox",
      event: "summary",
      ...summary,
      chat_mentions: [],
    }),
  );
  act(() => store.set(connectionEpochAtom, 1));
  expect(store.get(inboxSummaryAtom)).toEqual(summary);
  expect(fetch).not.toHaveBeenCalled();
});

const mention = {
  feature: "alpha",
  chat: "c1",
  title: "loom plan: chat",
  count: 2,
  authors: ["Dana", "Bo"],
  at: "2026-12-05T10:00:00+00:00",
};

it("test_fill_the_chat_mentions_from_a_summary_frame_and_empty_them_when_the_feed_stops", () => {
  const store = createStore();
  const { unmount } = render(
    <Provider store={store}>
      <Feed />
    </Provider>,
  );
  const counts = { unread: 1, waiting: [], per_feature: [{ feature: "alpha", unread: 1 }] };
  act(() =>
    store.set(applyInboxMessageAtom, {
      type: "inbox",
      event: "summary",
      ...counts,
      chat_mentions: [mention],
    }),
  );
  expect(store.get(chatMentionsAtom)).toEqual([
    {
      feature: "alpha",
      chat: "c1",
      title: "loom plan: chat",
      count: 2,
      by: ["Dana", "Bo"],
      at: "2026-12-05T10:00:00+00:00",
    },
  ]);
  expect(store.get(inboxSummaryAtom)).toEqual(counts);
  unmount();
  expect(store.get(chatMentionsAtom)).toEqual([]);
});

it("test_record_change_revisions_per_feature", () => {
  const store = createStore();
  for (const feature of ["alpha", "beta", "alpha"]) {
    store.set(applyInboxMessageAtom, { type: "inbox", event: "changed", feature });
  }
  expect(store.get(inboxChangedAtom)).toEqual(
    new Map([
      ["alpha", 2],
      ["beta", 1],
    ]),
  );
  expect(store.get(inboxSummaryAtom).unread).toBe(0);
});
