import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import traceFixture from "@/plan/api/fixtures/trace.json";
import { traceViewSchema, type TraceView } from "@/plan/api/schema-trace";
import { atlas, renderPage } from "@/plan/feature/pages-kit";
import { hostedInfo } from "@/plan/hosted/hosted-core-contracts-kit";
import { featureRolesAtom } from "@/plan/members/role-atoms";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { FindingsPage } from "./findings-page";

type Sort = TraceView["findings_sort"];

let served: TraceView;
let posts = 0;
let answer: { status: number; body: unknown };

function sortOf(state: Sort["state"], patch: Partial<Sort> = {}): Sort {
  return { state, detail: null, unsorted: 1, ...patch };
}

/** The fixture trace, which holds one ungrouped entry not sorted yet, with `sort` as its state. */
function traceWith(sort: Sort): TraceView {
  const parsed = traceViewSchema.parse({
    ...structuredClone(traceFixture),
    ledger_hash: "sha256:ledger",
  });
  return { ...parsed, findings_sort: sort };
}

/** `traceWith`, with every entry sorted: the page has no "Not sorted yet" block. */
function sortedTrace(sort: Sort): TraceView {
  const trace = traceWith(sort);
  const findings = trace.findings.map((entry) => ({
    ...entry,
    finding: { ...entry.finding, sorted: true },
  }));
  return { ...trace, findings };
}

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

beforeEach(() => {
  posts = 0;
  answer = { status: 200, body: { result: "started" } };
  vi.stubGlobal("fetch", (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
    const { pathname } = new URL(String(input), "http://localhost");
    if (init?.method === "POST" && pathname === "/api/findings/sort") {
      posts += 1;
      return Promise.resolve(json(answer.body, answer.status));
    }
    if (pathname === "/api/trace/atlas") return Promise.resolve(json(served));
    return Promise.resolve(json({ error: "not_found" }, 404));
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

async function mount(trace: TraceView) {
  served = trace;
  const view = renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
  await screen.findByRole("group", { name: "Show findings" });
  return view;
}

const sortNow = () => screen.queryByRole("button", { name: "Sort now" });
const sorting = () => screen.queryByText("Sorting", { exact: true });
const described = (button: HTMLElement) =>
  document.getElementById(button.getAttribute("aria-describedby") ?? "")?.textContent;

describe("the sort line", () => {
  it.each(["idle", "manual"] as const)(
    "says the unsorted count once while %s, on the ledger's line",
    async (state) => {
      await mount(traceWith(sortOf(state)));
      expect(screen.getAllByText(/not sorted yet/)).toHaveLength(1);
      expect(sortNow()?.getAttribute("aria-disabled")).toBeNull();
    },
  );

  it("counts unsorted entries that all sit in groups", async () => {
    await mount(sortedTrace(sortOf("idle", { unsorted: 2 })));
    expect(screen.getByText(/, 2 not sorted yet$/));
  });

  it("does not count a dropped entry that was never sorted", async () => {
    const trace = traceWith(sortOf("idle", { unsorted: 0 }));
    const findings = trace.findings.map((entry) =>
      entry.finding.sorted ? entry : { ...entry, state: "dropped" as const },
    );
    await mount({ ...trace, findings });
    expect(screen.queryByText(/not sorted yet/i)).toBeNull();
  });

  it("says nothing at rest when everything is sorted", async () => {
    await mount(sortedTrace(sortOf("idle", { unsorted: 0 })));
    expect(screen.queryByText(/not sorted yet/)).toBeNull();
    expect(sorting()).toBeNull();
  });

  it.each(["queued", "running"] as const)(
    "reads Sorting while %s and blocks Sort now with it",
    async (state) => {
      await mount(traceWith(sortOf(state)));
      expect(sorting()).not.toBeNull();
      const button = sortNow()!;
      expect(button.getAttribute("aria-disabled")).toBe("true");
      expect(described(button)).toBe("Sorting");
      fireEvent.click(button);
      expect(posts).toBe(0);
    },
  );

  it("draws why the last sort failed as text, never markup", async () => {
    await mount(traceWith(sortOf("failed", { detail: "<img src=x> refused" })));
    expect(screen.getByText("Last sort failed: <img src=x> refused"));
    expect(document.querySelector("img")).toBeNull();
  });

  it("names the setting when sorting is off, with no Sort now", async () => {
    await mount(traceWith(sortOf("off")));
    expect(screen.getByText("Sorting is off in settings"));
    expect(sortNow()).toBeNull();
  });

  it("says the setting could not be read rather than that sorting is off in settings", async () => {
    const detail = "the setting plan.findings_sort could not be read";
    await mount(traceWith(sortOf("off", { detail })));
    expect(screen.getByText(`Sorting is off: ${detail}`));
    expect(screen.queryByText("Sorting is off in settings")).toBeNull();
    expect(sortNow()).toBeNull();
  });
});

describe("Sort now", () => {
  it("sits in the head of the Not sorted yet block", async () => {
    await mount(traceWith(sortOf("idle")));
    const head = sortNow()!.closest("header");
    expect(head?.querySelector("h2")?.textContent).toBe("Not sorted yet");
  });

  it("posts once for a double click and shows why a refused sort did not start", async () => {
    answer = { status: 409, body: { error: "conflict", message: "sorting is off in settings" } };
    await mount(traceWith(sortOf("failed", { detail: "ended without a result" })));
    fireEvent.click(sortNow()!);
    fireEvent.click(sortNow()!);
    expect(await screen.findByText("sorting is off in settings"));
    expect(posts).toBe(1);
  });

  it("is not offered to a reader who cannot triage, who still reads the line", async () => {
    const view = await mount(traceWith(sortOf("failed", { detail: "no session could start" })));
    act(() => {
      view.store.set(featureRolesAtom, new Map([["atlas", "viewer"]]));
      view.store.set(serverInfoAtom, hostedInfo({ read_only: [] }));
    });
    expect(sortNow()).toBeNull();
    expect(screen.getByText("Last sort failed: no session could start"));
  });
});

describe("a queue change", () => {
  it("is followed from queued to running to failed without a remount", async () => {
    const fake = fakePlanSocket();
    const { store } = await mount(traceWith(sortOf("idle")));
    act(() => store.set(planSocketAtom, fake.socket));
    const page = screen.getByRole("group", { name: "Show findings" });
    const push = (sort: Sort) => {
      served = traceWith(sort);
      act(() => fake.receive({ type: "trace_changed", feature: "atlas" }));
    };

    push(sortOf("queued"));
    await waitFor(() => expect(sorting()).not.toBeNull());
    push(sortOf("running"));
    await waitFor(() => expect(sortNow()?.getAttribute("aria-disabled")).toBe("true"));
    expect(sorting()).not.toBeNull();
    push(sortOf("failed", { detail: "ended without a result" }));
    expect(await screen.findByText("Last sort failed: ended without a result"));
    expect(sorting()).toBeNull();
    expect(screen.getByRole("group", { name: "Show findings" })).toBe(page);
  });
});

/** The mounted page, with a socket that announces `next` as the feature's trace. */
async function followed(trace: TraceView) {
  const fake = fakePlanSocket();
  const { store } = await mount(trace);
  act(() => store.set(planSocketAtom, fake.socket));
  return (next: TraceView) => {
    served = next;
    act(() => fake.receive({ type: "trace_changed", feature: "atlas" }));
  };
}

/** The id of the one entry of the fixture the server's sort would take. */
function waitingId(): string {
  const waiting = traceWith(sortOf("idle")).findings.find(
    ({ finding }) => !finding.sorted && !finding.pinned && finding.status.kind === "open",
  );
  return waiting!.finding.id;
}

describe("a start that fails", () => {
  it("is said once when the sort line already says it", async () => {
    answer = { status: 409, body: { error: "refused", message: "no session could start" } };
    await mount(traceWith(sortOf("idle")));
    served = traceWith(sortOf("failed", { detail: "no session could start" }));
    fireEvent.click(sortNow()!);
    expect(await screen.findByText("Last sort failed: no session could start"));
    await waitFor(() => expect(sortNow()?.getAttribute("aria-busy")).not.toBe("true"));
    expect(screen.getAllByText(/no session could start/)).toHaveLength(1);
  });

  it("is forgotten once the sort moves on", async () => {
    answer = { status: 500, body: { error: "internal", message: "the server gave up" } };
    const push = await followed(traceWith(sortOf("idle")));
    fireEvent.click(sortNow()!);
    expect(await screen.findByText("the server gave up"));
    push(traceWith(sortOf("queued")));
    await waitFor(() => expect(sorting()).not.toBeNull());
    expect(screen.queryByText("the server gave up")).toBeNull();
    push(traceWith(sortOf("idle")));
    await waitFor(() => expect(sorting()).toBeNull());
    expect(screen.queryByText("the server gave up")).toBeNull();
  });
});

describe("what waits for a sort", () => {
  it.each([
    ["pinned", { pinned: true }],
    ["dropped", { status: { kind: "dropped" as const, detail: null } }],
  ])("leaves a %s entry out of Not sorted yet", async (_, patch) => {
    const trace = traceWith(sortOf("idle", { unsorted: 0 }));
    const findings = trace.findings.map((entry) =>
      entry.finding.sorted ? entry : { ...entry, finding: { ...entry.finding, ...patch } },
    );
    await mount({ ...trace, findings });
    expect(screen.queryByRole("heading", { name: "Not sorted yet" })).toBeNull();
    expect(sortNow()).toBeNull();
  });

  it("offers one Sort now beside the line when no block holds the unsorted entries", async () => {
    await mount(sortedTrace(sortOf("manual", { unsorted: 2 })));
    expect(screen.getAllByRole("button", { name: "Sort now" })).toHaveLength(1);
    expect(sortNow()!.closest("header")).toBeNull();
    fireEvent.click(sortNow()!);
    await waitFor(() => expect(posts).toBe(1));
  });

  it("keeps that Sort now when the unsorted block is outside the shown tile", async () => {
    await mount(traceWith(sortOf("idle")));
    fireEvent.click(screen.getByRole("button", { name: /Done$/ }));
    expect(screen.queryByRole("heading", { name: "Not sorted yet" })).toBeNull();
    expect(screen.getAllByRole("button", { name: "Sort now" })).toHaveLength(1);
  });
});

describe("the end of a sort", () => {
  it("is announced, and focus goes to what Sort now was pressed over", async () => {
    const push = await followed(traceWith(sortOf("idle")));
    served = traceWith(sortOf("running"));
    sortNow()!.focus();
    fireEvent.click(sortNow()!);
    await waitFor(() => expect(sorting()).not.toBeNull());
    expect(screen.queryByText("Sorting finished")).toBeNull();
    push(sortedTrace(sortOf("idle", { unsorted: 0 })));
    expect((await screen.findByText("Sorting finished")).getAttribute("role")).toBe("status");
    await waitFor(() =>
      expect(document.activeElement?.closest(".findings-row")?.id).toBe(`finding-${waitingId()}`),
    );
  });
});
