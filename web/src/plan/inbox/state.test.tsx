import { act, cleanup, render, waitFor } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, expect, it, vi } from "vitest";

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

it("test_keep_pushed_summary_during_initial_fetch_and_refetch_on_resync", async () => {
  let resolveInitial!: (response: Response) => void;
  const initial = new Promise<Response>((resolve) => {
    resolveInitial = resolve;
  });
  const fetch = vi
    .fn()
    .mockReturnValueOnce(initial)
    .mockResolvedValueOnce(Response.json({ items: [], unread: 0, read_period_days: 30 }));
  vi.stubGlobal("fetch", fetch);
  const store = createStore();
  render(
    <Provider store={store}>
      <Feed />
    </Provider>,
  );
  const summary = { unread: 1, waiting: [], per_feature: [{ feature: "demo", unread: 1 }] };
  act(() => store.set(applyInboxMessageAtom, { type: "inbox", event: "summary", ...summary }));
  await act(async () => {
    resolveInitial(Response.json({ items: [], unread: 0, read_period_days: 30 }));
    await initial;
  });
  expect(store.get(inboxSummaryAtom)).toEqual(summary);

  act(() => store.set(connectionEpochAtom, 1));
  await waitFor(() => expect(store.get(inboxSummaryAtom).unread).toBe(0));
  expect(fetch).toHaveBeenCalledTimes(2);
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
