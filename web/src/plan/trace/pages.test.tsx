import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import docFixture from "@/plan/api/fixtures/files-doc.json";
import { atlas, renderPage } from "@/plan/feature/pages-kit";

import { CoveragePage } from "./coverage-page";
import { ledgerEntry } from "./entry-kit";
import { FindingsPage } from "./findings-page";

const EMPTY_TRACE = {
  documents: [],
  headings: [],
  entries: [],
  findings: [],
  finding_groups: [],
  findings_sort: { state: "idle", detail: null, unsorted: 0 },
  ledger_hash: null,
  gaps: [],
  frontier: [],
  problems: [],
};

/** One open finding and one duplicate, neither in a group. */
const LEDGER_TRACE = {
  ...EMPTY_TRACE,
  ledger_hash: "sha256:shown",
  findings: [
    ledgerEntry({ id: "F-1" }),
    ledgerEntry({
      id: "F-2",
      state: "duplicate",
      status: { kind: "duplicate", detail: "F-1" },
    }),
  ],
};

type Served = { status: number; body: unknown } | "pending";
let served: Served = "pending";
/** The hash `/api/doc` would answer for the ledger: a newer one than the trace on screen read. */
const MOVED = "sha256:moved";
let posts: Record<string, unknown>[] = [];
let docFetches = 0;

function json(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

beforeEach(() => {
  served = "pending";
  posts = [];
  docFetches = 0;
  vi.stubGlobal("fetch", (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
    const { pathname } = new URL(String(input), "http://localhost");
    if (pathname === "/api/doc") {
      docFetches += 1;
      return Promise.resolve(json(200, { ...docFixture, hash: MOVED }));
    }
    if (pathname === "/api/findings/status-many") {
      posts.push(JSON.parse(String(init?.body)) as Record<string, unknown>);
      return Promise.resolve(
        json(200, { result: "saved", hash: "sha256:after", validation: null }),
      );
    }
    if (pathname !== "/api/trace/atlas") return Promise.resolve(json(404, { error: "not_found" }));
    return served === "pending"
      ? new Promise<Response>(() => {})
      : Promise.resolve(json(served.status, served.body));
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe.each([
  ["coverage", <CoveragePage key="c" />, "the coverage"],
  ["findings", <FindingsPage key="f" />, "the findings"],
])("the %s page before it has a trace", (page, element, noun) => {
  it("says it is loading while the trace is on its way", () => {
    renderPage(element, `/f/atlas/${page}`, atlas({}));
    expect(screen.getByRole("status", { name: `Loading ${noun}` })).toBeTruthy();
  });

  it("says why when the trace cannot be loaded, and offers another try", async () => {
    served = { status: 500, body: { error: "boom", message: "The trace is unavailable" } };
    renderPage(element, `/f/atlas/${page}`, atlas({}));
    expect(await screen.findByText("The trace is unavailable")).toBeTruthy();
    expect(screen.getByText(`Could not load ${noun}`)).toBeTruthy();
    expect(screen.getByRole("button", { name: "Try again" })).toBeTruthy();
  });
});

describe("the coverage page with nothing to map", () => {
  it("says what comes first, and draws no map", async () => {
    served = { status: 200, body: EMPTY_TRACE };
    renderPage(<CoveragePage />, "/f/atlas/coverage", atlas({}));
    expect(await screen.findByText(/Nothing to map yet/)).toBeTruthy();
    expect(screen.queryByRole("complementary")).toBeNull();
  });
});

describe("the findings page with no ledger", () => {
  it("says what the ledger will hold, and draws no action", async () => {
    served = { status: 200, body: EMPTY_TRACE };
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    expect(await screen.findByText(/^Nothing left over/)).toBeTruthy();
    expect(screen.queryByRole("button")).toBeNull();
  });
});

describe("a duplicate finding", () => {
  it("is listed under Closed with its original and Reopen", async () => {
    served = { status: 200, body: LEDGER_TRACE };
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    fireEvent.click(await screen.findByRole("button", { name: /Closed$/ }));
    const row = document.getElementById("finding-F-2")!;
    expect(within(row).getByText("Duplicate")).toBeTruthy();
    expect(within(row).getByText("F-1")).toBeTruthy();
    expect(within(row).getByRole("button", { name: "Reopen" })).toBeTruthy();
  });
});

const confirmEnabled = () =>
  screen.getByRole("button", { name: "Confirm drop" }).getAttribute("aria-disabled") === null;

describe("reading the ledger's hash", () => {
  it("does not fetch the ledger when the trace has no findings", async () => {
    served = { status: 200, body: EMPTY_TRACE };
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    await screen.findByText(/^Nothing left over/);
    expect(docFetches).toBe(0);
  });

  it("does not fetch the ledger when the trace has findings: its hash comes with the trace", async () => {
    served = { status: 200, body: LEDGER_TRACE };
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    await screen.findByRole("group", { name: "Show findings" });
    fireEvent.click(await screen.findByRole("button", { name: "Drop" }));
    await waitFor(() => expect(confirmEnabled()).toBe(true));
    expect(docFetches).toBe(0);
  });
});

describe("the findings page address", () => {
  it("survives a fragment that is not a valid escape", async () => {
    served = { status: 200, body: LEDGER_TRACE };
    renderPage(<FindingsPage />, "/f/atlas/findings#%E0", atlas({}));
    const open = await screen.findByRole("button", { name: /Open$/ });
    expect(open.getAttribute("aria-pressed")).toBe("true");
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("dropping findings", () => {
  async function openForm(): Promise<HTMLElement> {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    const drop = await screen.findByRole("button", { name: "Drop" });
    drop.focus();
    fireEvent.click(drop);
    return screen.findByRole("textbox", { name: /reason/i });
  }

  const confirmButton = () => screen.getByRole("button", { name: "Confirm drop" });

  it("is blocked, with its reason shown, while the trace holds no ledger hash", async () => {
    served = { status: 200, body: { ...LEDGER_TRACE, ledger_hash: null } };
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    const drop = await screen.findByRole("button", { name: "Drop" });
    expect(drop.getAttribute("aria-disabled")).toBe("true");
    const why = document.getElementById(drop.getAttribute("aria-describedby")!);
    expect(why?.textContent).toBe("The ledger could not be read");
    fireEvent.click(drop);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(posts).toEqual([]);
  });

  it("sends the hash read with the trace on screen, not one read at click time", async () => {
    served = { status: 200, body: LEDGER_TRACE };
    await openForm();
    await waitFor(() => expect(confirmButton().getAttribute("aria-disabled")).toBeNull());
    // The ledger moved on after the trace was read; the server's hash check must see the old one.
    fireEvent.click(confirmButton());
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]).toMatchObject({ ids: ["F-1"], hash: "sha256:shown" });
  });

  it("takes focus when the form opens and gives it back to Drop when it closes", async () => {
    served = { status: 200, body: LEDGER_TRACE };
    const reason = await openForm();
    expect(document.activeElement).toBe(reason);
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await waitFor(() =>
      expect(document.activeElement).toBe(screen.getByRole("button", { name: "Drop" })),
    );
  });
});
