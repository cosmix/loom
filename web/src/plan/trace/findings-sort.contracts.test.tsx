import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import docFixture from "@/plan/api/fixtures/files-doc.json";
import traceFixture from "@/plan/api/fixtures/trace.json";
import { atlas, renderPage } from "@/plan/feature/pages-kit";
import { planSocketAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { FindingsPage } from "./findings-page";

type SortWire = {
  state: "idle" | "queued" | "running" | "failed" | "off" | "manual";
  detail: string | null;
  unsorted: number;
};

/** The fixture trace (it holds an ungrouped entry not sorted yet) with `sort` as its sort state. */
function traceWith(sort: SortWire): unknown {
  return { ...structuredClone(traceFixture), findings_sort: sort };
}

let trace: unknown = null;
let posts: { path: string; body: Record<string, unknown> }[] = [];

function json(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

beforeEach(() => {
  trace = null;
  posts = [];
  vi.stubGlobal("fetch", (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
    const { pathname } = new URL(String(input), "http://localhost");
    if (pathname === "/api/trace/atlas") return Promise.resolve(json(200, trace));
    if (pathname === "/api/doc") {
      return Promise.resolve(json(200, { ...docFixture, hash: "sha256:ledger" }));
    }
    if (init?.method === "POST" && pathname.startsWith("/api/findings/")) {
      posts.push({
        path: pathname,
        body: JSON.parse(String(init.body)) as Record<string, unknown>,
      });
      return Promise.resolve(json(200, { result: "started" }));
    }
    return Promise.resolve(json(404, { error: "not_found" }));
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function mount(sort: SortWire) {
  trace = traceWith(sort);
  return renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
}

const sortNow = () => screen.queryByRole("button", { name: /^Sort now/ });

/** The button is inert and described by a reason with words in it. */
function expectBlockedWithReason(button: HTMLElement): void {
  const inert = button.getAttribute("aria-disabled") === "true" || button.hasAttribute("disabled");
  expect(inert).toBe(true);
  const ids = (button.getAttribute("aria-describedby") ?? "").split(" ").filter(Boolean);
  const reasons = ids.map((id) => document.getElementById(id)?.textContent?.trim() ?? "");
  expect(reasons.some((text) => text !== "")).toBe(true);
}

async function runningBlocksSortNow(): Promise<void> {
  mount({ state: "running", detail: null, unsorted: 1 });
  expect((await screen.findAllByText(/Sorting(?! is off)/)).length).toBeGreaterThan(0);
  const button = await waitFor(() => {
    const found = sortNow();
    expect(found).not.toBeNull();
    return found!;
  });
  expectBlockedWithReason(button);
  fireEvent.click(button);
  expect(posts).toEqual([]);
  cleanup();
}

async function failedShowsWhyAndPostsOnce(): Promise<void> {
  mount({ state: "failed", detail: "no session could start", unsorted: 1 });
  expect((await screen.findAllByText(/no session could start/)).length).toBeGreaterThan(0);
  const button = await screen.findByRole("button", { name: /^Sort now/ });
  fireEvent.click(button);
  fireEvent.click(button);
  await waitFor(() => expect(posts).toHaveLength(1));
  expect(posts[0]).toEqual({ path: "/api/findings/sort", body: { feature: "atlas" } });
  await new Promise((resolve) => setTimeout(resolve, 50));
  expect(posts).toHaveLength(1);
  cleanup();
}

async function offHidesSortNow(): Promise<void> {
  mount({ state: "off", detail: null, unsorted: 1 });
  expect((await screen.findAllByText(/Sorting is off in settings/)).length).toBeGreaterThan(0);
  expect(sortNow()).toBeNull();
  cleanup();
}

async function followsTheQueueWithoutARemount(): Promise<void> {
  const fake = fakePlanSocket();
  const { store } = mount({ state: "idle", detail: null, unsorted: 1 });
  await screen.findAllByText("Not sorted yet");
  store.set(planSocketAtom, fake.socket);

  trace = traceWith({ state: "queued", detail: null, unsorted: 1 });
  fake.receive({ type: "trace_changed", feature: "atlas" });
  await waitFor(() =>
    expect(screen.queryAllByText(/Sorting(?! is off)/).length).toBeGreaterThan(0),
  );

  trace = traceWith({ state: "failed", detail: "ended without a result", unsorted: 1 });
  fake.receive({ type: "trace_changed", feature: "atlas" });
  expect((await screen.findAllByText(/ended without a result/)).length).toBeGreaterThan(0);
  expect(screen.queryAllByText(/Sorting(?! is off)/)).toEqual([]);
  cleanup();
}

describe("the findings sort state", () => {
  it("shows why entries are unsorted and offers Sort now only when a sort can start", async () => {
    await runningBlocksSortNow();
    await failedShowsWhyAndPostsOnce();
    await offHidesSortNow();
    await followsTheQueueWithoutARemount();
  });
});
