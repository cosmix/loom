import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import { createStore } from "jotai";
import { useLocation } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import hostedInfo from "@/plan/api/fixtures/server-info-hosted.json";
import { serverInfoSchema } from "@/plan/api/schema";
import type { InboxItemView } from "@/plan/api/schema-inbox";
import { ActivityPill } from "@/plan/header/activity";
import { demoChecklist, demoStore, renderAt } from "@/plan/header/shell-contracts-kit";
import { FeatureCard } from "@/plan/home/feature-card";
import { serverInfoAtom } from "@/plan/state/atoms";

import { InboxControl } from "./inbox-control";
import { itemHref } from "./item-href";
import { applyInboxMessageAtom, inboxSummaryAtom } from "./state";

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

function At() {
  const { pathname, search } = useLocation();
  return (
    <output>
      {pathname}
      {search}
    </output>
  );
}

function mount(items: InboxItemView[], route = "/") {
  const store = createStore();
  const reply = (items: InboxItemView[]) =>
    Response.json({
      items,
      total: items.length,
      summary: {
        unread: items.filter((item) => item.unread).length,
        waiting: [],
        per_feature: [],
        chat_mentions: [],
      },
      read_period_days: 30,
    });
  const fetch = vi
    .fn<(path: string, init?: RequestInit) => Promise<Response>>()
    .mockResolvedValueOnce(reply(items));
  vi.stubGlobal("fetch", fetch);
  renderAt(
    route,
    <>
      <InboxControl />
      <At />
    </>,
    store,
  );
  fireEvent.click(screen.getByRole("button", { name: "Inbox" }));
  return { store, fetch, reply };
}

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("test_orders_waiting_oldest_then_closed_and_other_items_newest", async () => {
  mount([
    item("new prompt", {
      kind: "prompt",
      at: "2026-12-05T12:00:00Z",
      waiting: { kind: "waiting" },
    }),
    item("withdrawn", { waiting: { kind: "withdrawn" } }),
    item("answered", { waiting: { kind: "answered" } }),
    item("answered by", { waiting: { kind: "answered_by", person: "ada" }, waiting_name: "Ada" }),
    item("stopped by", { waiting: { kind: "turn_stopped", person: "ben" }, waiting_name: "Ben" }),
    item("ended", { at: "2026-12-05T13:00:00Z", waiting: { kind: "turn_ended" } }),
    item("old review", { kind: "review_request", waiting: { kind: "waiting" } }),
  ]);
  const waiting = await screen.findByRole("list", { name: "Waiting on you" });
  const regular = screen.getByRole("list", { name: "Inbox items" });
  const links = within(waiting).getAllByRole("link");
  expect(links[0]?.textContent).toContain("old review");
  expect(links[1]?.textContent).toContain("new prompt");
  expect(links[1]?.textContent).toContain("Claude");
  expect(within(regular).getAllByRole("link")[0]?.textContent).toContain("ended");
  for (const label of [
    "Withdrawn",
    "Answered",
    "Answered by Ada",
    "Turn stopped by Ben",
    "Turn ended",
  ])
    expect(within(regular).getByText(label)).toBeTruthy();
});

it("test_empty_inbox_lists_what_arrives_and_how_to_reach_someone", async () => {
  mount([]);
  await screen.findByText("Your inbox is empty.");
  const popover = screen.getByRole("dialog", { name: "Inbox" });
  expect(within(popover).getByText(/ask for your attention/)).toBeTruthy();
  const arrivals = within(popover).getByRole("list", { name: "What arrives here" });
  expect(
    within(arrivals)
      .getAllByRole("listitem")
      .map((row) => row.querySelector("span")?.textContent),
  ).toEqual(["Mentions", "Replies", "Review requests and answers", "Prompts", "Role changes"]);
  for (const row of within(arrivals).getAllByRole("listitem"))
    expect(row.querySelector("svg[aria-hidden='true']")).not.toBeNull();
  expect(popover.textContent).toMatch(/@name in a chat or a comment/);
  expect(popover.textContent).toMatch(/An owner can also request a review on a plan or section/);
  // Filters over an empty inbox filter nothing, so they wait for the first item.
  expect(within(popover).queryByRole("combobox")).toBeNull();
});

it("test_list_region_scrolls_and_the_popover_is_capped_by_the_available_height", async () => {
  mount([item("Demo mention")]);
  await screen.findByText("Demo mention");
  const popover = screen.getByRole("dialog", { name: "Inbox" });
  expect(popover.classList.contains("overflow-y-auto")).toBe(false);
  expect(popover.classList.contains("max-h-(--radix-popover-content-available-height)")).toBe(true);
  const scroll = popover.querySelector<HTMLElement>("[data-slot='inbox-scroll']")!;
  expect(scroll.classList.contains("overflow-y-auto")).toBe(true);
  expect(within(scroll).getByRole("list", { name: "Inbox items" })).toBeTruthy();
  expect(scroll.contains(screen.getByRole("heading", { name: "Inbox" }))).toBe(false);
});

it("test_filtered_empty_list_clears_its_filters", async () => {
  mount([item("Demo mention")]);
  await screen.findByText("Demo mention");
  fireEvent.change(screen.getByRole("combobox", { name: "Kind" }), {
    target: { value: "Prompts" },
  });
  expect(screen.getByText("No matching items.").getAttribute("role")).toBe("status");
  expect(screen.queryByText("Your inbox is empty.")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Clear filters" }));
  expect(screen.getByText("Demo mention")).toBeTruthy();
  expect(screen.queryByText("No matching items.")).toBeNull();
  expect(screen.getByRole<HTMLSelectElement>("combobox", { name: "Kind" }).value).toBe("");
  // The button is gone: focus moves to the first filter instead of falling to the page.
  expect(document.activeElement).toBe(screen.getByRole("combobox", { name: "Read status" }));
});

it("test_combines_read_status_feature_and_kind_filters", async () => {
  mount([
    item("Demo mention"),
    item("Demo review", { kind: "review_answer" }),
    item("Beta mention", { feature: "beta", feature_name: "Beta", unread: false }),
    item("Level raised", { kind: "level_change", feature: null, place: { kind: "people" } }),
  ]);
  await screen.findByText("Demo mention");
  const feature = screen.getByRole("combobox", { name: "Feature" });
  const kind = screen.getByRole("combobox", { name: "Kind" });
  expect(screen.getByText("Planner")).toBeTruthy();
  fireEvent.change(feature, { target: { value: "demo" } });
  expect(screen.getAllByRole("link")).toHaveLength(2);
  expect(screen.queryByText("Planner")).toBeNull();
  fireEvent.change(kind, { target: { value: "Mentions" } });
  expect(screen.getAllByRole("link")).toHaveLength(1);
  expect(screen.getByText("Demo mention")).toBeTruthy();
  fireEvent.change(feature, { target: { value: "" } });
  expect(screen.getAllByRole("link")).toHaveLength(2);
  fireEvent.change(screen.getByRole("combobox", { name: "Read status" }), {
    target: { value: "unread" },
  });
  expect(screen.getAllByRole("link")).toHaveLength(1);
  expect(screen.getByText("Demo mention")).toBeTruthy();
  fireEvent.change(kind, { target: { value: "Roles and levels" } });
  expect(screen.getByRole("link").getAttribute("href")).toBe("/?people=1");
});

it.each(["/", "/f/another/vision"])(
  "test_item_opens_its_place_and_marks_read_from_%s",
  async (route) => {
    const { fetch } = mount(
      [
        item("message:1", {
          place: { kind: "chat", chat: "room one", message: "msg/1" },
          excerpt: "<b>hello</b>",
        }),
      ],
      route,
    );
    fetch.mockResolvedValueOnce(Response.json({ ok: true }));
    const link = await screen.findByRole("link", { name: /hello/ });
    const href = "/f/demo/vision?room=room+one&message=msg%2F1";
    expect(link.getAttribute("href")).toBe(href);
    expect(link.querySelector("b")).toBeNull();
    expect(within(link).getByText("<b>hello</b>")).toBeTruthy();
    fireEvent.click(link);
    await screen.findByText(href);
    expect(fetch.mock.calls[1]?.[0]).toBe("/api/inbox/read");
    expect(fetch.mock.calls[1]?.[1]?.body).toBe(
      JSON.stringify({ keys: ["message:1"], read: true }),
    );
    expect(screen.queryByRole("dialog", { name: "Inbox" })).toBeNull();
  },
);

it("test_marks_all_read_and_retries_failed_mark_unread", async () => {
  const unread = item("a mention");
  const read = { ...unread, unread: false };
  const { fetch, reply } = mount([unread]);
  fetch
    .mockResolvedValueOnce(Response.json({ ok: true }))
    .mockResolvedValueOnce(reply([read]))
    .mockResolvedValueOnce(
      Response.json({ error: "failed", message: "Try again" }, { status: 500 }),
    )
    .mockResolvedValueOnce(Response.json({ ok: true }))
    .mockResolvedValueOnce(reply([unread]));
  await screen.findByText("a mention");
  fireEvent.click(screen.getByRole("button", { name: "Mark all read" }));
  fireEvent.click(await screen.findByRole("button", { name: "Mark unread" }));
  expect((await screen.findByRole("alert")).textContent).toContain("Try again");
  fireEvent.click(screen.getByRole("button", { name: "Retry" }));
  await screen.findByText("Unread", { selector: "span" });
  expect(fetch.mock.calls.filter(([path]) => path.endsWith("/read-all"))).toHaveLength(1);
  expect(
    fetch.mock.calls.filter(([path]) => path.endsWith("/read")).map(([, init]) => init?.body),
  ).toEqual(Array(2).fill(JSON.stringify({ keys: ["a mention"], read: false })));
});

it("test_refreshes_the_grouped_item_after_summary_push", async () => {
  const first = item("message", { excerpt: "Old excerpt" });
  const { fetch, reply, store } = mount([first]);
  await screen.findByText("Old excerpt");
  fetch.mockResolvedValueOnce(reply([{ ...first, excerpt: "New excerpt", count: 2 }]));
  act(() =>
    store.set(applyInboxMessageAtom, {
      type: "inbox",
      event: "summary",
      unread: 1,
      waiting: [],
      per_feature: [{ feature: "demo", unread: 1 }],
      chat_mentions: [],
    }),
  );
  expect(await screen.findByRole("link", { name: /2 mentions.*New excerpt/ })).toBeTruthy();
  expect(screen.queryByText("Old excerpt")).toBeNull();
});

it("test_encodes_thread_review_prompt_and_standalone_destinations", () => {
  const path = "doc/product/demo/a b.md";
  expect(
    itemHref(item("thread", { place: { kind: "thread", doc_path: path, thread: "a/b" } })),
  ).toBe("/f/demo/source/product/demo/a%20b.md?thread=a%2Fb");
  expect(itemHref(item("review", { place: { kind: "review_panel", doc_path: path } }))).toBe(
    "/f/demo/source/product/demo/a%20b.md?reviews=1",
  );
  expect(itemHref(item("prompt", { place: { kind: "room", chat: "c", request: "r" } }))).toBe(
    "/f/demo/vision?room=c&prompt=r",
  );
  expect(
    itemHref(
      item("standalone", {
        feature: "",
        place: {
          kind: "thread",
          doc_path: "doc/plans/PLAN-demo.md",
          thread: "t",
        },
      }),
    ),
  ).toBe("/files/plans/PLAN-demo.md?thread=t");
});

it.each([true, false])("test_home_counts_and_activity_pill_when_hosted_%s", (hosted) => {
  const store = demoStore();
  if (hosted) store.set(serverInfoAtom, serverInfoSchema.parse(hostedInfo));
  store.set(inboxSummaryAtom, {
    unread: 3,
    waiting: [item("prompt", { kind: "prompt", waiting: { kind: "waiting" } })],
    per_feature: [
      { feature: "demo", unread: 3 },
      { feature: "other", unread: 0 },
    ],
  });
  renderAt(
    "/",
    <>
      <FeatureCard checklist={demoChecklist()} />
      <FeatureCard checklist={demoChecklist({ feature: "other" })} />
      <ActivityPill compact={false} />
    </>,
    store,
  );
  expect(screen.queryByText("0 for you")).toBeNull();
  expect(Boolean(screen.queryByText("3 for you"))).toBe(hosted);
  expect(
    screen.getByRole("button", { name: hosted ? "your turn" : "Activity: idle" }),
  ).toBeTruthy();
  if (!hosted) return;
  fireEvent.click(screen.getByRole("button", { name: "your turn" }));
  expect(screen.getByText("Nothing in progress.")).toBeTruthy();
  act(() =>
    store.set(inboxSummaryAtom, {
      unread: 0,
      waiting: [item("review", { kind: "review_request", waiting: { kind: "waiting" } })],
      per_feature: [],
    }),
  );
  expect(screen.getByRole("button", { name: "Activity: idle" })).toBeTruthy();
  expect(screen.queryByText("3 for you")).toBeNull();
});
