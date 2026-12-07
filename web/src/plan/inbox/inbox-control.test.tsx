import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import hostedInfo from "@/plan/api/fixtures/server-info-hosted.json";
import soloInfo from "@/plan/api/fixtures/server-info.json";
import { serverInfoSchema } from "@/plan/api/schema";
import type { InboxItemView } from "@/plan/api/schema-inbox";
import { PlanHeader } from "@/plan/header/header";
import { serverInfoAtom } from "@/plan/state/atoms";

import { InboxControl } from "./inbox-control";
import { applyInboxMessageAtom, inboxSummaryAtom } from "./state";

const item: InboxItemView = {
  key: "role:demo",
  feature: "demo",
  kind: "role_change",
  actor: null,
  place: { kind: "feature" },
  count: 1,
  excerpt: "<b>Editor</b>",
  at: "2026-12-05T10:00:00Z",
  unread: true,
  waiting: null,
  actor_view: null,
  feature_name: "Demo",
  place_label: "Demo",
  waiting_name: null,
};

function inboxResponse(items: InboxItemView[], unread: number) {
  const summary = { unread, waiting: [], per_feature: [], chat_mentions: [] };
  return Response.json({ items, total: items.length, summary, read_period_days: 30 });
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

function showHeader(hosted: boolean, wide: boolean) {
  vi.spyOn(window, "matchMedia").mockImplementation((query) => ({
    matches: query === "(min-width: 1024px)" && wide,
    media: query,
    onchange: null,
    addEventListener() {},
    removeEventListener() {},
    addListener() {},
    removeListener() {},
    dispatchEvent: () => false,
  }));
  const store = createStore();
  store.set(serverInfoAtom, serverInfoSchema.parse(hosted ? hostedInfo : soloInfo));
  store.set(inboxSummaryAtom, { unread: 3, waiting: [], per_feature: [] });
  render(
    <Provider store={store}>
      <MemoryRouter initialEntries={["/"]}>
        <PlanHeader sample onOpenSettings={vi.fn()} onOpenHelp={vi.fn()} />
      </MemoryRouter>
    </Provider>,
  );
}

it.each([true, false])("test_header_omits_inbox_when_solo_at_wide_%s", (wide) => {
  showHeader(false, wide);
  if (!wide) fireEvent.click(screen.getByRole("button", { name: "More" }));
  expect(screen.queryByRole("button", { name: /^Inbox/ })).toBeNull();
});

it.each([true, false])("test_home_header_shows_inbox_when_hosted_at_wide_%s", (wide) => {
  showHeader(true, wide);
  const announcement = screen.getByText("3 unread in Inbox");
  expect(announcement.getAttribute("aria-live")).toBe("polite");
  if (!wide) fireEvent.click(screen.getByRole("button", { name: "More" }));
  expect(screen.getByRole("button", { name: "Inbox, 3 unread" })).toBeTruthy();
  expect(screen.getAllByText("3 unread in Inbox")).toEqual([announcement]);
});

it("test_refresh_open_inbox_when_summary_arrives", async () => {
  const fetch = vi
    .fn()
    .mockResolvedValueOnce(inboxResponse([item], 1))
    .mockResolvedValueOnce(inboxResponse([], 0));
  vi.stubGlobal("fetch", fetch);
  const store = createStore();
  render(
    <Provider store={store}>
      <InboxControl />
    </Provider>,
  );
  const control = screen.getByRole("button", { name: "Inbox" });
  expect(fetch).not.toHaveBeenCalled();
  fireEvent.click(control);
  const link = await screen.findByRole("link", { name: /Editor/ });
  expect(link.getAttribute("href")).toBe("/f/demo");
  expect(link.textContent).toContain("<b>Editor</b>");
  expect(link.querySelector("b")).toBeNull();

  act(() =>
    store.set(applyInboxMessageAtom, {
      type: "inbox",
      event: "summary",
      unread: 0,
      waiting: [],
      per_feature: [],
      chat_mentions: [],
    }),
  );
  await screen.findByText("Your inbox is empty.");
  fireEvent.keyDown(document, { key: "Escape" });
  await waitFor(() => expect(document.activeElement).toBe(control));
  expect(screen.queryByRole("dialog", { name: "Inbox" })).toBeNull();
});
