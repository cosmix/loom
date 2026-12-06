import { cleanup, render, screen, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { MemoryRouter } from "react-router";
import { afterEach, expect, it, vi } from "vitest";

import draftsFixture from "@/plan/api/fixtures/kickoff-drafts.json";
import serverFixture from "@/plan/api/fixtures/server-info.json";
import { planMessageSchema } from "@/plan/api/schema";
import { kickoffDraftViewSchema, type KickoffDraftView } from "@/plan/api/schema-kickoff";
import { connectPlanSocket } from "@/plan/api/socket";
import { DraftsShelf } from "@/plan/home/drafts-shelf";
import { kickoffDraftsAtom } from "@/plan/state/atoms";
import { FakeWebSocket } from "@/test/fake-web-socket";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const named = kickoffDraftViewSchema.parse(draftsFixture.drafts[0]);

function mount(drafts: KickoffDraftView[]) {
  const store = createStore();
  store.set(kickoffDraftsAtom, drafts);
  return render(
    <Provider store={store}>
      <MemoryRouter>
        <DraftsShelf />
      </MemoryRouter>
    </Provider>,
  );
}

it("renders nothing without drafts", () => {
  const { container } = mount([]);
  expect(container.childElementCount).toBe(0);
});

it("lists drafts newest first, each a link to its screen with its state", () => {
  const older = { ...named, session: "a", name: "older", updated_at: "2026-11-01T10:00:00Z" };
  const newer = {
    ...named,
    session: "b",
    name: "newer",
    live: true,
    updated_at: "2026-11-04T10:00:00Z",
  };
  mount([older, newer]);

  const shelf = within(screen.getByRole("region", { name: "Unfinished" }));
  const links = shelf.getAllByRole("link");
  expect(links.map((link) => link.getAttribute("href"))).toEqual([
    "/new?session=b",
    "/new?session=a",
  ]);
  expect(within(links[0]!).getByText("open")).toBeTruthy();
  expect(within(links[1]!).getByText("set aside")).toBeTruthy();
  expect(within(links[0]!).getByText("Tests need isolation.")).toBeTruthy();
});

it("says how long ago each draft changed, the full time its tooltip, and counts them", () => {
  const updated = new Date(Date.now() - 3 * 3600 * 1000).toISOString();
  mount([
    { ...named, updated_at: updated },
    { ...named, session: "b", updated_at: updated },
  ]);

  const shelf = screen.getByRole("region", { name: "Unfinished" });
  expect(shelf.textContent).toContain("2 conversations");
  const [link] = within(shelf).getAllByRole("link");
  const time = link!.querySelector("time");
  expect(time?.textContent).toBe("3 h ago");
  expect(time?.getAttribute("datetime")).toBe(updated);
  expect(time?.getAttribute("title")).toBeTruthy();
});

it("leads an open draft's state with the live dot and a set-aside one with the still dot", () => {
  mount([
    { ...named, session: "a", live: true },
    { ...named, session: "b", live: false, updated_at: "2026-01-01T00:00:00Z" },
  ]);

  const [open, aside] = screen.getAllByRole("link");
  const dot = (link: HTMLElement) => link.querySelector(".drafts-shelf__status .activity-glyph");
  expect(dot(open!)?.hasAttribute("data-paused")).toBe(false);
  expect(dot(aside!)?.getAttribute("data-paused")).toBe("true");
  expect(dot(open!)?.getAttribute("aria-hidden")).toBe("true");
});

it("titles an unnamed draft Untitled with the date it started, and tolerates no problem", () => {
  mount([{ ...named, name: null, problem: null, started_at: "2026-11-04T09:30:00Z" }]);

  const link = screen.getByRole("link");
  const expected = new Date("2026-11-04T09:30:00Z").toLocaleDateString(undefined, {
    dateStyle: "short",
  });
  expect(link.textContent).toContain(`Untitled · ${expected}`);
  expect(link.textContent).not.toContain("Tests need isolation.");
});

it("shows only a problem's first line, through Untrusted", () => {
  mount([{ ...named, problem: "\n  First line‮ here\nSecond line" }]);

  const link = screen.getByRole("link");
  expect(link.textContent).toContain("First line⟨U+202E⟩ here");
  expect(link.textContent).not.toContain("Second line");
});

it("the kickoff_drafts frame is a plan message that rejects unknown fields", () => {
  expect(planMessageSchema.safeParse(draftsFixture).success).toBe(true);
  expect(planMessageSchema.safeParse({ ...draftsFixture, extra: 1 }).success).toBe(false);
  const draft = { ...draftsFixture.drafts[0]!, extra: 1 };
  expect(planMessageSchema.safeParse({ ...draftsFixture, drafts: [draft] }).success).toBe(false);
});

it("the socket replaces the drafts with each kickoff_drafts frame", async () => {
  FakeWebSocket.reset();
  // The socket probes the server before it opens.
  vi.stubGlobal("fetch", async () => new Response(JSON.stringify(serverFixture)));
  const store = createStore();
  const WebSocketImpl = FakeWebSocket as unknown as typeof WebSocket;
  const handle = connectPlanSocket(store, { WebSocketImpl });
  await vi.waitFor(() => expect(FakeWebSocket.last).toBeDefined());
  const receive = (frame: unknown) => FakeWebSocket.last?.receiveJson(frame);

  receive(draftsFixture);
  expect(store.get(kickoffDraftsAtom)).toEqual(draftsFixture.drafts);
  receive({ ...draftsFixture, drafts: [] });
  expect(store.get(kickoffDraftsAtom)).toEqual([]);
  handle.dispose();
});
