import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import docFixture from "@/plan/api/fixtures/files-doc.json";
import traceFixture from "@/plan/api/fixtures/trace.json";
import type { TraceFinding, TraceView } from "@/plan/api/schema-trace";
import { atlas, offer, renderPage } from "@/plan/feature/pages-kit";

import { FindingsPage } from "./findings-page";

// Contracts `findings-bulk-dismiss-sends-one-request` and `findings-lane-explains-verify`: the To
// verify lane says what its findings are and offers Verify with Claude, each unverified card leads
// to its passage, and dismissing several selected findings is ONE status-many request (a loop of
// single requests conflicts on the ledger hash after the first write).

const LEDGER_HASH = "sha256:a";

function json(body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status: 200,
    headers: { "content-type": "application/json" },
  });
}

function unverified(id: string): TraceFinding {
  const [first] = (traceFixture as TraceView).findings;
  return {
    finding: {
      ...structuredClone(first!.finding),
      id,
      title: `Title of ${id}`,
      status: { kind: "open", detail: null },
    },
    about: structuredClone(first!.about),
    check: { kind: "unverified", duplicate_of: null },
    changed: [],
  };
}

function trace(): TraceView {
  const view = structuredClone(traceFixture) as TraceView;
  view.findings = ["F-1", "F-2", "F-3"].map(unverified);
  return view;
}

type Call = { path: string; method: string; body: unknown };
let calls: Call[] = [];

beforeEach(() => {
  calls = [];
  vi.stubGlobal("fetch", (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
    const { pathname } = new URL(String(input), "http://localhost");
    const body = typeof init?.body === "string" ? (JSON.parse(init.body) as unknown) : null;
    calls.push({ path: pathname, method: init?.method ?? "GET", body });
    if (pathname === "/api/doc") return Promise.resolve(json({ ...docFixture, hash: LEDGER_HASH }));
    if (pathname === "/api/trace/atlas") return Promise.resolve(json(trace()));
    if (pathname.startsWith("/api/findings/status")) {
      return Promise.resolve(json({ result: "saved", hash: "sha256:b", validation: null }));
    }
    return Promise.resolve(json({ error: "not_found" }));
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const verifyLane = () => screen.findByRole("region", { name: /^To verify/ });
const card = (id: string) => document.getElementById(`finding-${id}`)!;
const statusPosts = () => calls.filter((call) => call.path.startsWith("/api/findings/status"));

describe("the findings board", () => {
  it("findings bulk dismiss sends one request", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    const lane = await verifyLane();
    await waitFor(() => expect(calls.some((call) => call.path === "/api/doc")).toBe(true));
    for (const id of ["F-1", "F-2"]) {
      expect(lane.contains(card(id))).toBe(true);
      fireEvent.click(within(card(id)).getByRole("checkbox"));
    }
    fireEvent.click(await screen.findByRole("button", { name: /Dismiss 2 selected/ }));
    fireEvent.change(await screen.findByLabelText(/reason/i), { target: { value: "noise" } });
    const confirm = await screen.findByRole("button", { name: /confirm/i });
    await waitFor(() => expect(confirm.getAttribute("aria-disabled")).not.toBe("true"));
    fireEvent.click(confirm);

    await waitFor(() => expect(statusPosts()).toHaveLength(1));
    await new Promise((resolve) => setTimeout(resolve, 50));
    expect(statusPosts()).toHaveLength(1);
    const [post] = statusPosts();
    expect(post!.method).toBe("POST");
    expect(post!.path).toBe("/api/findings/status-many");
    expect(post!.body).toMatchObject({
      ids: ["F-1", "F-2"],
      status: { kind: "dismissed", detail: "noise" },
    });
  });

  it("findings lane explains verify", async () => {
    const checklist = atlas({ secondary: [offer("review_feature", "Review the feature")] });
    renderPage(<FindingsPage />, "/f/atlas/findings", checklist);
    const lane = await verifyLane();
    expect(within(lane).getByText(/nobody has checked/i)).toBeTruthy();
    expect(within(lane).getByRole("button", { name: /Verify with Claude/ })).toBeTruthy();
    for (const id of ["F-1", "F-2", "F-3"]) {
      expect(card(id)).not.toBeNull();
      if (within(card(id)).queryByRole("link", { name: "Open the passage" })) continue;
      // The link may sit in the card's own dialog instead of on the card.
      fireEvent.click(within(card(id)).getByRole("button", { name: new RegExp(`Title of ${id}`) }));
      const dialog = await screen.findByRole("dialog", { name: `Title of ${id}` });
      expect(within(dialog).getByRole("link", { name: "Open the passage" })).toBeTruthy();
      fireEvent.keyDown(dialog, { key: "Escape" });
      await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    }
  });
});
