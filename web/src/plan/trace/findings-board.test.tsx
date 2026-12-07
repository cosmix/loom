import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import docFixture from "@/plan/api/fixtures/files-doc.json";
import traceFixture from "@/plan/api/fixtures/trace.json";
import type { FindingCheckKind, TraceFinding, TraceView } from "@/plan/api/schema-trace";
import { atlas, offer, renderPage } from "@/plan/feature/pages-kit";

import { FindingsPage } from "./findings-page";

// The board: which lane each state lands in, the lane counts and copy, a card opening its finding
// in a dialog that traps focus, closes on Escape and gives focus back, a `#finding-<id>` address
// opening a finding, and the quiet board when nothing waits.

let served: TraceView = traceFixture as TraceView;

function json(body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status: 200,
    headers: { "content-type": "application/json" },
  });
}

type Kind = TraceFinding["finding"]["status"]["kind"];

function finding(id: string, kind: Kind, check: FindingCheckKind = "verified"): TraceFinding {
  const [first] = (traceFixture as TraceView).findings;
  return {
    finding: {
      ...structuredClone(first!.finding),
      id,
      title: `Title of ${id}`,
      status: { kind, detail: kind === "open" || kind === "addressed" ? null : "because" },
    },
    about: structuredClone(first!.about),
    check: { kind: check, duplicate_of: check === "duplicate" ? "F-1" : null },
    changed: kind === "addressed" ? structuredClone(first!.about) : [],
  };
}

/** One finding of every card state: the lanes' contents are fixed by it. */
function everyState(): TraceView {
  const view = structuredClone(traceFixture) as TraceView;
  view.findings = [
    finding("F-1", "open"),
    finding("F-2", "open"),
    finding("F-3", "unaddressed"),
    finding("F-4", "open", "unverified"),
    finding("F-5", "open", "stale"),
    finding("F-6", "addressed"),
    finding("F-7", "dismissed"),
    finding("F-8", "open", "duplicate"),
  ];
  return view;
}

beforeEach(() => {
  served = everyState();
  vi.stubGlobal("fetch", (input: RequestInfo | URL): Promise<Response> => {
    const { pathname } = new URL(String(input), "http://localhost");
    if (pathname === "/api/doc") return Promise.resolve(json({ ...docFixture, hash: "sha256:a" }));
    if (pathname === "/api/trace/atlas") return Promise.resolve(json(served));
    return Promise.resolve(json({ error: "not_found" }));
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function lane(name: RegExp): HTMLElement {
  return screen.getByRole("region", { name });
}

const ids = (region: HTMLElement) =>
  within(region)
    .queryAllByRole("listitem")
    .map((item) => item.id);

describe("the board's lanes", () => {
  it("draws four lanes in the order a finding moves, each with its count", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    await screen.findByRole("region", { name: /^Yours to decide/ });
    const names = screen.getAllByRole("heading", { level: 2 }).map((head) => head.textContent);
    expect(names).toEqual(["To verify 2", "Yours to decide 3", "Addressed 1", "Set aside 2"]);
  });

  it("puts each state in its lane, the finding waiting longest on the reader first", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    await screen.findByRole("region", { name: /^Yours to decide/ });
    expect(ids(lane(/^To verify/))).toEqual(["finding-F-4", "finding-F-5"]);
    // The open ones in ledger order, then the one an address run could not fix.
    expect(ids(lane(/^Yours to decide/))).toEqual(["finding-F-1", "finding-F-2", "finding-F-3"]);
    expect(ids(lane(/^Addressed/))).toEqual(["finding-F-6"]);
    expect(ids(lane(/^Set aside/))).toEqual(["finding-F-7", "finding-F-8"]);
  });

  it("names the reason an address run could not fix a finding on its card", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    const failed = (await screen.findByText("Title of F-3")).closest("li")!;
    expect(within(failed).getByText("Could not address")).toBeTruthy();
    expect(within(failed).getByText("because")).toBeTruthy();
  });

  it("owns each action in the lane it acts on", async () => {
    const checklist = atlas({ secondary: [offer("review_feature", "Review the feature")] });
    renderPage(<FindingsPage />, "/f/atlas/findings", checklist);
    await screen.findByRole("region", { name: /^Yours to decide/ });
    expect(within(lane(/^To verify/)).getByText("Verify with Claude")).toBeTruthy();
    expect(within(lane(/^Yours to decide/)).getByText("Address the findings")).toBeTruthy();
    // The head draws the offer only before the board exists, under the offer's own name.
    expect(screen.queryByText("Review the feature")).toBeNull();
  });
});

describe("a card's dialog", () => {
  it("opens on a press, traps focus, closes on Escape and gives focus back to the card", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    const card = await screen.findByRole("button", { name: /Title of F-1/ });
    card.focus();
    fireEvent.click(card);
    const dialog = await screen.findByRole("dialog", { name: "Title of F-1" });
    expect(dialog.contains(document.activeElement)).toBe(true);
    expect(within(dialog).getByText("in Yours to decide")).toBeTruthy();
    expect(within(dialog).getByRole("button", { name: "Dismiss F-1" })).toBeTruthy();
    fireEvent.keyDown(dialog, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    await waitFor(() => expect(document.activeElement).toBe(card));
  });

  it("closes from its Close button", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    fireEvent.click(await screen.findByRole("button", { name: /Title of F-6/ }));
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText("in Addressed")).toBeTruthy();
    fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("offers each state only the actions it has", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    const actions = async (id: string) => {
      fireEvent.click(await screen.findByRole("button", { name: new RegExp(`Title of ${id}`) }));
      const dialog = await screen.findByRole("dialog");
      const names = within(dialog)
        .getAllByRole("button")
        .map((button) => button.getAttribute("aria-label") ?? button.textContent);
      fireEvent.keyDown(dialog, { key: "Escape" });
      await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
      return names;
    };
    expect(await actions("F-4")).toEqual(["Close", "Dismiss F-4"]);
    expect(await actions("F-3")).toEqual(["Close", "Reopen F-3"]);
    expect(await actions("F-7")).toEqual(["Close", "Reopen F-7"]);
    expect(await actions("F-6")).toEqual(["Close"]);
  });

  it("shows a missing quote as such and a stale one as no longer in its passage", async () => {
    served.findings[3]!.finding.evidence = null;
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    fireEvent.click(await screen.findByRole("button", { name: /Title of F-4/ }));
    expect(await screen.findByText("No evidence yet")).toBeTruthy();
    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    fireEvent.click(screen.getByRole("button", { name: /Title of F-5/ }));
    const dialog = await screen.findByRole("dialog");
    expect(within(dialog).getByText(/The quote is no longer in/)).toBeTruthy();
  });
});

describe("a finding's address", () => {
  it("opens the finding the fragment names", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings#finding-F-6", atlas({}));
    const dialog = await screen.findByRole("dialog", { name: "Title of F-6" });
    expect(within(dialog).getByText("in Addressed")).toBeTruthy();
  });

  it("opens the finding a duplicate's link names", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    fireEvent.click(await screen.findByRole("button", { name: /Title of F-8/ }));
    const dialog = await screen.findByRole("dialog", { name: "Title of F-8" });
    fireEvent.click(within(dialog).getByRole("link", { name: "F-1" }));
    await screen.findByRole("dialog", { name: "Title of F-1" });
  });

  it("opens nothing for a fragment that names no finding", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings#finding-F-99", atlas({}));
    await screen.findByRole("region", { name: /^Yours to decide/ });
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("ticking findings to dismiss together", () => {
  it("ticks a whole lane at once and names the count in the bar", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    const verify = await screen.findByRole("region", { name: /^To verify/ });
    expect(screen.queryByRole("region", { name: "Selected findings" })).toBeNull();
    fireEvent.click(within(verify).getByRole("checkbox", { name: "Select all in To verify" }));
    expect(within(verify).getAllByRole("checkbox", { checked: true })).toHaveLength(3);
    const bar = screen.getByRole("region", { name: "Selected findings" });
    expect(within(bar).getByText("2 selected")).toBeTruthy();
    expect(within(bar).getByRole("button", { name: "Dismiss 2 selected" })).toBeTruthy();
    fireEvent.click(within(bar).getByRole("button", { name: "Clear selection" }));
    expect(screen.queryByRole("region", { name: "Selected findings" })).toBeNull();
  });

  it("takes boxes in the lanes that wait on the reader and in no other", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    await screen.findByRole("region", { name: /^To verify/ });
    const boxes = (name: RegExp) => within(lane(name)).queryAllByRole("checkbox");
    expect(boxes(/^To verify/)).toHaveLength(3);
    expect(boxes(/^Yours to decide/)).toHaveLength(4);
    expect(boxes(/^Addressed/)).toEqual([]);
    expect(boxes(/^Set aside/)).toEqual([]);
  });

  it("keeps the dialog and the reason when the ledger moved, and says so", async () => {
    const posts: unknown[] = [];
    const base = globalThis.fetch;
    vi.stubGlobal("fetch", (input: RequestInfo | URL, init?: RequestInit) => {
      if (!String(input).includes("/api/findings/status-many")) return base(input, init);
      posts.push(JSON.parse(String(init?.body)));
      return Promise.resolve(
        json({ result: "conflict", current_text: "x", current_hash: "sha256:z" }),
      );
    });
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    const verify = await screen.findByRole("region", { name: /^To verify/ });
    fireEvent.click(within(verify).getByRole("checkbox", { name: "Select F-4: Title of F-4" }));
    fireEvent.click(await screen.findByRole("button", { name: "Dismiss 1 selected" }));
    const dialog = await screen.findByRole("dialog", { name: "Dismiss 1 finding" });
    fireEvent.change(within(dialog).getByLabelText(/reason/i), { target: { value: "noise" } });
    const confirm = within(dialog).getByRole("button", { name: /confirm/i });
    await waitFor(() => expect(confirm.getAttribute("aria-disabled")).not.toBe("true"));
    fireEvent.click(confirm);
    expect((await within(dialog).findByRole("alert")).textContent).toMatch(/file changed/);
    expect(posts).toHaveLength(1);
    expect(posts[0]).toMatchObject({ feature: "atlas", hash: "sha256:a", ids: ["F-4"] });
    expect((within(dialog).getByLabelText(/reason/i) as HTMLInputElement).value).toBe("noise");
    // The bar stays mounted behind the dialog; Radix hides the page from the accessibility tree,
    // and a hidden region has no computed name, so it is found by its label attribute.
    const bar = document.querySelector('[role="region"][aria-label="Selected findings"]');
    expect(bar?.textContent).toContain("1 selected");
    expect(bar?.getAttribute("aria-hidden")).toBe("true");
  });
});

describe("the To verify lane", () => {
  it("says why Verify with Claude is missing when the checklist offers no review", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    const verify = await screen.findByRole("region", { name: /^To verify/ });
    expect(within(verify).queryByRole("button", { name: /Verify with Claude/ })).toBeNull();
    expect(within(verify).getByText(/started running/)).toBeTruthy();
  });

  it("links an unverified and a stale finding to its passage", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    for (const id of ["F-4", "F-5"]) {
      fireEvent.click(await screen.findByRole("button", { name: new RegExp(`Title of ${id}`) }));
      const dialog = await screen.findByRole("dialog", { name: `Title of ${id}` });
      const passage = within(dialog).getByRole("link", { name: "Open the passage" });
      expect(passage.getAttribute("href")).toBe("/f/atlas/source/product/demo/section_01.md#two");
      fireEvent.keyDown(dialog, { key: "Escape" });
      await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    }
  });
});

describe("a board with nothing waiting", () => {
  it("says so in the lede and in the two lanes that wait on the reader", async () => {
    served.findings = [finding("F-1", "addressed"), finding("F-2", "dismissed")];
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    await screen.findByRole("region", { name: /^Addressed/ });
    expect(screen.getByText(/^Nothing waits for you\. Every problem/)).toBeTruthy();
    expect(within(lane(/^Yours to decide/)).getByText("Nothing waits for you.")).toBeTruthy();
    expect(within(lane(/^To verify/)).getByText("Every finding has a checked quote.")).toBeTruthy();
    expect(screen.queryByText("Address the findings")).toBeNull();
    expect(ids(lane(/^Addressed/))).toEqual(["finding-F-1"]);
  });
});

describe("the dismiss dialog after the ledger moved", () => {
  /** Answers every status-many post with a conflict, after `onPost` ran; returns the bodies. */
  function conflicting(onPost: (count: number) => void): { ids: string[] }[] {
    const posts: { ids: string[] }[] = [];
    const base = globalThis.fetch;
    vi.stubGlobal("fetch", (input: RequestInfo | URL, init?: RequestInit) => {
      if (!String(input).includes("/api/findings/status-many")) return base(input, init);
      posts.push(JSON.parse(String(init?.body)));
      onPost(posts.length);
      return Promise.resolve(
        json({ result: "conflict", current_text: "x", current_hash: "sha256:z" }),
      );
    });
    return posts;
  }

  async function tick(ids: string[]): Promise<void> {
    const verify = await screen.findByRole("region", { name: /^To verify/ });
    for (const id of ids)
      fireEvent.click(
        within(verify).getByRole("checkbox", { name: `Select ${id}: Title of ${id}` }),
      );
  }

  async function confirmWith(dialog: HTMLElement, reason: string): Promise<void> {
    fireEvent.change(within(dialog).getByLabelText(/reason/i), { target: { value: reason } });
    const confirm = within(dialog).getByRole("button", { name: /confirm/i });
    await waitFor(() => expect(confirm.getAttribute("aria-disabled")).not.toBe("true"));
    fireEvent.click(confirm);
  }

  it("retries only the findings that are still waiting on the reader", async () => {
    const posts = conflicting((count) => {
      if (count !== 1) return;
      served = structuredClone(served);
      served.findings = served.findings.map((entry) =>
        entry.finding.id === "F-5" ? finding("F-5", "dismissed") : entry,
      );
    });
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    await tick(["F-4", "F-5"]);
    fireEvent.click(await screen.findByRole("button", { name: "Dismiss 2 selected" }));
    await confirmWith(await screen.findByRole("dialog", { name: "Dismiss 2 findings" }), "noise");
    const retry = await screen.findByRole("dialog", { name: "Dismiss 1 finding" });
    await confirmWith(retry, "noise");
    await waitFor(() => expect(posts).toHaveLength(2));
    expect(posts.map(({ ids }) => ids)).toEqual([["F-4", "F-5"], ["F-4"]]);
  });

  it("opens again without the failure of the dismissal that was cancelled", async () => {
    conflicting(() => {});
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    await tick(["F-4"]);
    fireEvent.click(await screen.findByRole("button", { name: "Dismiss 1 selected" }));
    const dialog = await screen.findByRole("dialog", { name: "Dismiss 1 finding" });
    await confirmWith(dialog, "noise");
    await within(dialog).findByRole("alert");
    fireEvent.keyDown(dialog, { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    fireEvent.click(await screen.findByRole("button", { name: "Dismiss 1 selected" }));
    const again = await screen.findByRole("dialog", { name: "Dismiss 1 finding" });
    expect(within(again).queryByRole("alert")).toBeNull();
  });
});

describe("the selection's announcements and the verify line", () => {
  it("announces the count in a polite live region that was mounted before the first tick", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    const verify = await screen.findByRole("region", { name: /^To verify/ });
    const before = [...document.querySelectorAll('[aria-live="polite"]')];
    fireEvent.click(within(verify).getByRole("checkbox", { name: "Select all in To verify" }));
    const bar = screen.getByRole("region", { name: "Selected findings" });
    const live = [...document.querySelectorAll('[aria-live="polite"]')].filter(
      (region) => region.textContent === "2 selected",
    );
    expect(live).toHaveLength(1);
    expect(before).toContain(live[0]);
    expect(bar.contains(live[0]!)).toBe(false);
    // The bar's own count is plain text, so it is not announced a second time.
    expect(within(bar).getByText("2 selected").closest("[aria-live]")).toBeNull();
    fireEvent.click(within(bar).getByRole("button", { name: "Clear selection" }));
    expect(live[0]!.textContent).toBe("");
  });

  it("does not explain the missing review offer when no finding waits to be verified", async () => {
    served.findings = [finding("F-1", "open")];
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    const verify = await screen.findByRole("region", { name: /^To verify/ });
    expect(within(verify).queryByText(/started running/)).toBeNull();
  });
});
