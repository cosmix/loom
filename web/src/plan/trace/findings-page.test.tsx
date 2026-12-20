import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import docFixture from "@/plan/api/fixtures/files-doc.json";
import type { TraceFinding, TraceView } from "@/plan/api/schema-trace";
import { pendingAttachmentsAtom } from "@/plan/attachments/atoms";
import { ATTACHMENT_LIMIT_NOTE, draftAtom, MAX_ATTACHMENTS } from "@/plan/chat/drafts";
import { offerErrorAtom } from "@/plan/chat/offer-error";
import { atlas, renderPage } from "@/plan/feature/pages-kit";
import { hostedInfo } from "@/plan/hosted/hosted-core-contracts-kit";
import { featureRolesAtom } from "@/plan/members/role-atoms";
import { serverInfoAtom } from "@/plan/state/atoms";

import { ledgerEntry, ledgerGroup } from "./entry-kit";
import { FindingsPage } from "./findings-page";
import type * as RowActionsModule from "./findings-row-actions";
import { loadTrace, traceAtom } from "./state";

// The ids whose row actions were drawn, one per draw: a row that is not redrawn adds nothing.
const rowDraws = vi.hoisted((): string[] => []);
vi.mock("./findings-row-actions", async (importOriginal) => {
  const { RowActions } = await importOriginal<typeof RowActionsModule>();
  return {
    RowActions: (props: Parameters<typeof RowActions>[0]) => {
      rowDraws.push(props.entry.finding.id);
      return <RowActions {...props} />;
    },
  };
});

// The grouped Findings page: three scopes (a group, a selection, one finding) over the same
// actions, none of them depending on checklist offers.

const HASH = "sha256:ledger";
const SOURCE = "REVIEW-PLAN-atlas-first.md#open-findings (build, 1a2b3c4d5e6f)";

const FINDINGS = [
  ledgerEntry({
    id: "F-1",
    group: "G-1",
    importance: "high",
    where: "doc/product/atlas/section_01.md",
    heading: { path: "doc/product/atlas/section_01.md", anchor: "two" },
    source: SOURCE,
  }),
  ledgerEntry({
    id: "F-2",
    group: "G-1",
    text: "<img src=x onerror=alert(1)> **bold**",
    note: "Seen in two places.",
    where: "src/budget.rs:12",
    source: SOURCE,
  }),
  ledgerEntry({ id: "F-3", group: "G-2" }),
  ledgerEntry({ id: "F-4", sorted: false }),
  ledgerEntry({
    id: "F-5",
    group: "G-1",
    state: "closed",
    status: { kind: "closed", detail: "already fixed (src/budget.rs)" },
    decided_by: "claude",
  }),
  ledgerEntry({ id: "F-6", group: "G-2", state: "planned", plan: "atlas-next" }),
];

const GROUPS = [
  ledgerGroup({ id: "G-2", title: "Flag names", members: ["F-3", "F-6"] }),
  ledgerGroup({
    id: "G-1",
    title: "Rebuild budget",
    summary: "The budget leaves briefs out.",
    importance: "high",
    members: ["F-1", "F-2", "F-5"],
  }),
];

function traceOf(patch: Partial<TraceView> = {}): TraceView {
  return {
    documents: [],
    headings: [],
    entries: [],
    findings: FINDINGS,
    finding_groups: GROUPS,
    findings_sort: { state: "idle", detail: null, unsorted: 1 },
    ledger_hash: HASH,
    gaps: [],
    frontier: [],
    problems: [],
    ...patch,
  };
}

type Post = { path: string; body: Record<string, unknown> };

let posts: Post[] = [];
let served: TraceView;
let answer: { status: number; body: unknown };
/** The ledger reads the page made through `/api/doc`: its hash comes with the trace instead. */
let docReads: string[];

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

beforeEach(() => {
  posts = [];
  served = traceOf();
  docReads = [];
  answer = { status: 200, body: { result: "saved", hash: "sha256:after", validation: null } };
  localStorage.clear();
  vi.stubGlobal("fetch", (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
    const { pathname } = new URL(String(input), "http://localhost");
    if (init?.body !== undefined) {
      posts.push({ path: pathname, body: JSON.parse(String(init.body)) as Post["body"] });
      return Promise.resolve(json(answer.body, answer.status));
    }
    if (pathname === "/api/doc") {
      // A hash read this way can belong to a newer ledger than the trace on screen.
      docReads.push(String(input));
      return Promise.resolve(json({ ...docFixture, hash: "sha256:read-apart" }));
    }
    if (pathname === "/api/trace/atlas") return Promise.resolve(json(served));
    return Promise.resolve(new Response("{}", { status: 404 }));
  });
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function press(element: HTMLElement) {
  fireEvent.pointerDown(element, { button: 0, pointerId: 1 });
  fireEvent.pointerUp(element, { button: 0, pointerId: 1 });
  fireEvent.click(element);
}

async function mount(path = "/f/atlas/findings") {
  const view = renderPage(<FindingsPage />, path, atlas({}), { holder: "me" });
  await screen.findByRole("group", { name: "Show findings" });
  return view;
}

const block = (title: string) => screen.getByRole("region", { name: new RegExp(title) });
const blockButton = (title: string, name: string) =>
  within(block(title)).getAllByRole("button", { name })[0]!;
const row = (id: string) => document.getElementById(`finding-${id}`)!;
const tick = (id: string) => fireEvent.click(within(row(id)).getByRole("checkbox"));
const tile = (name: RegExp) =>
  within(screen.getByRole("group", { name: "Show findings" })).getByRole("button", { name });

/** The one button of `name` outside the two real group blocks. */
function barButton(name: string): HTMLElement {
  const blocks = [block("Rebuild budget"), block("Flag names")];
  const found = screen
    .getAllByRole("button", { name })
    .filter((button) => !blocks.some((held) => held.contains(button)));
  expect(found).toHaveLength(1);
  return found[0]!;
}

/** Waits until the ledger's hash is held, which every direct ledger change needs. */
async function ledgerRead() {
  await waitFor(() => expect(screen.queryByText("Reading the ledger")).toBeNull());
}

const findings = (store: ReturnType<typeof renderPage>["store"]) =>
  store.get(pendingAttachmentsAtom);

describe("the findings page's layout", () => {
  it("draws Not sorted yet first, then the groups by importance", async () => {
    await mount();
    const names = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
    expect(names).toEqual(["Not sorted yet", "Rebuild budget", "Flag names"]);
    expect(within(block("Not sorted yet")).getByText("Claude has not sorted these yet."));
    expect(block("Rebuild budget").querySelector("header")!.textContent).toContain("Important");
    expect(within(block("Rebuild budget")).getByText("The budget leaves briefs out."));
    expect(within(block("Rebuild budget")).getByText("from run first"));
    expect(within(block("Flag names")).getByText("1 planned in atlas-next"));
    expect(screen.getByText("6 findings in 2 groups, 1 not sorted yet"));
  });

  it("filters by tile, with Open chosen on arrival", async () => {
    await mount();
    expect(tile(/Open/).getAttribute("aria-pressed")).toBe("true");
    expect(row("F-6")).toBeNull();
    fireEvent.click(tile(/Planned/));
    expect(within(row("F-6")).getByText("in atlas-next"));
    expect(row("F-1")).toBeNull();
    fireEvent.click(tile(/Done/));
    expect(screen.getByText("No finding matches this filter."));
  });

  it("chooses the tile of the finding the address names", async () => {
    await mount("/f/atlas/findings#finding-F-6");
    await waitFor(() => expect(row("F-6")).not.toBeNull());
    expect(tile(/Planned/).getAttribute("aria-pressed")).toBe("true");
  });

  it("says nothing waits, and chooses Planned, when nothing is open", async () => {
    served = traceOf({ findings: [FINDINGS[5]!], finding_groups: [] });
    await mount();
    expect(screen.getByText("Nothing waits for you."));
    expect(tile(/Planned/).getAttribute("aria-pressed")).toBe("true");
    expect(
      within(block("Not in a group")).queryByRole("button", { name: "Plan a fix" }),
    ).toBeNull();
  });

  it("says what the empty ledger will hold", async () => {
    served = traceOf({ findings: [], finding_groups: [] });
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    expect(await screen.findByText(/^Nothing left over\. When a run finishes/));
  });

  it("draws no path for a Where that only repeats the run and stage, which the source line names", async () => {
    served = traceOf({
      findings: [ledgerEntry({ id: "F-1", where: "first › build", source: SOURCE })],
      finding_groups: [],
    });
    await mount();
    expect(within(row("F-1")).getByText("run first › build"));
    expect(row("F-1").querySelector(".findings-path")).toBeNull();
    expect(within(row("F-1")).queryByText("first › build")).toBeNull();
  });

  it("says run reviews are not imported, not that nothing is left, on a read-only server", async () => {
    served = traceOf({ findings: [], finding_groups: [] });
    const view = renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}));
    act(() => view.store.set(serverInfoAtom, hostedInfo({ hosted: null })));
    expect(await screen.findByText(/^Run reviews are not imported while the planner is read-only/));
    expect(screen.queryByText(/Nothing left over/)).toBeNull();
  });

  it("draws ledger text as text, a note line, and Where as a link or a copyable path", async () => {
    await mount();
    expect(within(row("F-2")).getByText("<img src=x onerror=alert(1)> **bold**"));
    expect(document.querySelector('img[src="x"]')).toBeNull();
    expect(document.querySelector(".findings-row strong")).toBeNull();
    expect(row("F-2").textContent).toContain("Claude's note: Seen in two places.");
    expect(within(row("F-2")).queryByRole("link")).toBeNull();
    expect(within(row("F-2")).getByText("src/budget.rs:12").closest("code")).not.toBeNull();
    expect(within(row("F-1")).getByRole("link").getAttribute("href")).toBe(
      "/f/atlas/coverage#section_01%3Atwo",
    );
    expect(within(row("F-1")).getByText("run first › build"));
  });
});

describe("discussing from the findings page", () => {
  it("preloads a group's open, planned and done members as one chip, and posts nothing", async () => {
    const { store } = await mount();
    press(blockButton("Rebuild budget", "Discuss in chat"));
    expect(findings(store)).toEqual([
      expect.objectContaining({
        kind: "findings",
        feature: "atlas",
        group: "G-1",
        ids: ["F-1", "F-2"],
        label: "G-1 · 2 findings",
      }),
    ]);
    expect(posts).toEqual([]);
  });

  it("scopes the head's one primary to the open members of the important groups", async () => {
    const { store } = await mount();
    const primary = [...document.querySelectorAll<HTMLElement>('button[data-look="primary"]')];
    expect(primary).toHaveLength(1);
    press(primary[0]!);
    expect(findings(store)).toEqual([
      expect.objectContaining({ group: null, ids: ["F-1", "F-2"] }),
    ]);
  });

  it("prefills Plan a fix for a selection across groups, and refuses a full draft", async () => {
    const { store } = await mount();
    ["F-3", "F-1"].forEach(tick);
    press(barButton("Plan a fix"));
    expect(store.get(draftAtom).text).toBe("Write a follow-up plan that fixes these.");
    expect(findings(store)).toEqual([
      expect.objectContaining({ kind: "findings", group: null, ids: ["F-1", "F-3"] }),
    ]);
    expect(posts).toEqual([]);

    const files = Array.from({ length: MAX_ATTACHMENTS }, (_, n) => ({
      kind: "file" as const,
      id: `f${n}`,
      name: `notes-${n}.txt`,
      media_type: "text/plain",
      bytes: 1,
    }));
    store.set(draftAtom, { text: "", attachments: files });
    store.set(pendingAttachmentsAtom, []);
    press(blockButton("Rebuild budget", "Discuss in chat"));
    expect(findings(store)).toEqual([]);
    expect(store.get(offerErrorAtom)).toBe(ATTACHMENT_LIMIT_NOTE);
  });

  it("offers one finding's Plan a fix from its row menu", async () => {
    const { store } = await mount();
    press(within(row("F-4")).getByRole("button", { name: "More actions for F-4" }));
    press(await screen.findByRole("menuitem", { name: "Plan a fix" }));
    expect(findings(store)).toEqual([expect.objectContaining({ ids: ["F-4"], label: "F-4" })]);
    expect(posts).toEqual([]);
  });
});

describe("changing the ledger from the findings page", () => {
  it("drops a group in one request, with the optional reason", async () => {
    await mount();
    await ledgerRead();
    press(blockButton("Rebuild budget", "Drop"));
    const confirm = await screen.findByRole("button", { name: "Confirm drop" });
    await waitFor(() => expect(confirm.getAttribute("aria-disabled")).toBeNull());
    press(confirm);
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]).toEqual({
      path: "/api/findings/status-many",
      body: {
        feature: "atlas",
        ids: ["F-1", "F-2"],
        hash: HASH,
        status: { kind: "dropped", detail: "" },
      },
    });
  });

  it("keeps the typed reason and says why when a drop is refused", async () => {
    answer = { status: 400, body: { error: "bad", message: "No such finding" } };
    await mount();
    await ledgerRead();
    press(blockButton("Rebuild budget", "Drop"));
    fireEvent.change(screen.getByRole("textbox", { name: "Reason (optional)" }), {
      target: { value: "not needed" },
    });
    const confirm = screen.getByRole("button", { name: "Confirm drop" });
    await waitFor(() => expect(confirm.getAttribute("aria-disabled")).toBeNull());
    press(confirm);
    expect(await within(block("Rebuild budget")).findByText("No such finding"));
    expect(posts[0]!.body.status).toEqual({ kind: "dropped", detail: "not needed" });
    press(blockButton("Rebuild budget", "Drop"));
    const field = screen.getByRole<HTMLInputElement>("textbox", { name: "Reason (optional)" });
    expect(field.value).toBe("not needed");
  });

  it("redraws only the ticked row", async () => {
    await mount();
    await ledgerRead();
    rowDraws.length = 0;
    tick("F-1");
    tick("F-3");
    tick("F-1");
    expect(rowDraws).toEqual(["F-1", "F-3", "F-1"]);
  });

  it("moves a ticked finding to the group chosen in the bar", async () => {
    await mount();
    await ledgerRead();
    tick("F-1");
    press(barButton("Move to group"));
    press(await screen.findByRole("menuitem", { name: /Flag names/ }));
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]).toEqual({
      path: "/api/findings/move",
      body: { feature: "atlas", ids: ["F-1"], hash: HASH, group: "G-2" },
    });
  });

  it("creates a group with a title for the ticked findings", async () => {
    await mount();
    await ledgerRead();
    tick("F-4");
    press(barButton("Move to group"));
    press(await screen.findByRole("menuitem", { name: "New group…" }));
    fireEvent.change(await screen.findByRole("textbox", { name: "Group title" }), {
      target: { value: " Budgets " },
    });
    press(screen.getByRole("button", { name: "Create group" }));
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]!.body).toEqual({
      feature: "atlas",
      ids: ["F-4"],
      hash: HASH,
      group: "new",
      title: "Budgets",
    });
  });

  it("regrades and renames a group from its menu", async () => {
    await mount();
    await ledgerRead();
    press(blockButton("Rebuild budget", "Group options for Rebuild budget"));
    press(await screen.findByRole("menuitemradio", { name: "Minor" }));
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]).toEqual({
      path: "/api/findings/group",
      body: { feature: "atlas", id: "G-1", hash: HASH, importance: "low" },
    });
    press(blockButton("Rebuild budget", "Group options for Rebuild budget"));
    press(await screen.findByRole("menuitem", { name: "Rename…" }));
    fireEvent.change(await screen.findByRole("textbox", { name: "Title" }), {
      target: { value: "Budget" },
    });
    press(screen.getByRole("button", { name: "Save group" }));
    await waitFor(() => expect(posts).toHaveLength(2));
    expect(posts[1]!.body).toMatchObject({
      id: "G-1",
      title: "Budget",
      summary: "The budget leaves briefs out.",
    });
  });

  it("drops only the open ticked findings from the bar, never a closure ticked beside them", async () => {
    await mount();
    ["F-5", "F-1"].forEach(tick);
    const bar = screen.getByRole("region", { name: "Selected findings" });
    press(within(bar).getByRole("button", { name: "Drop" }));
    expect(screen.getByRole("heading", { name: "Drop F-1" }));
    press(await confirmButton("Confirm drop"));
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]!.body.ids).toEqual(["F-1"]);
  });

  it("draws no Drop in the bar when every ticked finding is closed", async () => {
    await mount();
    tick("F-5");
    const bar = screen.getByRole("region", { name: "Selected findings" });
    expect(within(bar).getByText("1 selected"));
    expect(within(bar).queryByRole("button", { name: "Drop" })).toBeNull();
    expect(within(bar).getByRole("button", { name: "Move to group" }));
  });

  it("keeps Claude's closures at the group's foot, and Reopen posts open", async () => {
    await mount();
    await ledgerRead();
    const group = block("Rebuild budget");
    expect(within(group).getByRole("heading", { name: "Closed by Claude" }));
    const closed = within(group).getByRole("list", { name: "Closed by Claude" });
    expect(within(closed).getByText("already fixed (src/budget.rs)"));
    press(within(closed).getByRole("button", { name: "Reopen" }));
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]).toEqual({
      path: "/api/findings/status",
      body: { feature: "atlas", id: "F-5", hash: HASH, status: { kind: "open" } },
    });
  });
});

describe("what blocks the findings page", () => {
  // Renders and ticks 201 rows: about 1 s alone, several times that under the full parallel run.
  it("disables the bar over 200 ticked findings, and says why once", async () => {
    const many = Array.from({ length: 201 }, (_, n) => ledgerEntry({ id: `F-${n + 1}` }));
    served = traceOf({ findings: many, finding_groups: [] });
    await mount();
    act(() => screen.getAllByRole("checkbox").forEach((box) => box.click()));
    const bar = screen.getByRole("region", { name: "Selected findings" });
    expect(within(bar).getAllByText("Select at most 200 findings")).toHaveLength(1);
    for (const name of ["Discuss in chat", "Plan a fix", "Drop", "Move to group"]) {
      expect(within(bar).getByRole("button", { name }).getAttribute("aria-disabled")).toBe("true");
    }
    expect(
      within(bar).getByRole("button", { name: "Clear" }).getAttribute("aria-disabled"),
    ).toBeNull();
  }, 30_000);

  it("disables every action with one reason while someone else is authoring", async () => {
    renderPage(<FindingsPage />, "/f/atlas/findings", atlas({}), { holder: "other" });
    await screen.findByRole("group", { name: "Show findings" });
    const discuss = blockButton("Rebuild budget", "Discuss in chat");
    expect(discuss.getAttribute("aria-disabled")).toBe("true");
    const why = document.getElementById(discuss.getAttribute("aria-describedby")!);
    expect(why?.textContent).toContain("Ada");
    expect(blockButton("Rebuild budget", "Drop").getAttribute("aria-disabled")).toBe("true");
  });

  it("draws no action for a reader who cannot triage", async () => {
    const view = await mount();
    act(() => {
      view.store.set(featureRolesAtom, new Map([["atlas", "viewer"]]));
      view.store.set(serverInfoAtom, hostedInfo({ read_only: [] }));
    });
    expect(row("F-1")).not.toBeNull();
    for (const name of ["Drop", "Discuss in chat", "Plan a fix", "Reopen", /^Group options/]) {
      expect(screen.queryByRole("button", { name })).toBeNull();
    }
    expect(screen.queryByRole("checkbox")).toBeNull();
  });
});

/** `served` with the entry `id` moved to `state`, as the server reads it after a change. */
function after(id: string, patch: Partial<TraceFinding>): TraceView {
  return traceOf({
    findings: FINDINGS.map((held) => (held.finding.id === id ? { ...held, ...patch } : held)),
  });
}

const dropped = (id: string) => after(id, { state: "dropped" });

/**
 * Replaces the trace behind the page with one whose ledger has `hash`, as a `trace_changed` event
 * does, and waits until the page holds it.
 */
async function ledgerChanges(store: ReturnType<typeof renderPage>["store"], hash: string) {
  served = { ...served, ledger_hash: hash };
  await act(() => loadTrace(store, "atlas"));
  await waitFor(() => expect(store.get(traceAtom("atlas")).trace?.ledger_hash).toBe(hash));
}

const checkbox = (id: string) => within(row(id)).getByRole("checkbox");
const announced = (words: string) =>
  screen.getAllByRole("status").some((region) => region.textContent === words);
const confirmButton = async (name: string) => {
  const button = await screen.findByRole("button", { name });
  await waitFor(() => expect(button.getAttribute("aria-disabled")).toBeNull());
  return button;
};

async function dropFromRowMenu(id: string) {
  press(within(row(id)).getByRole("button", { name: `More actions for ${id}` }));
  press(await screen.findByRole("menuitem", { name: "Drop…" }));
  press(await confirmButton("Confirm drop"));
}

describe("a dialog and the ledger behind it", () => {
  it("sends the hash held when the drop dialog opened", async () => {
    const { store } = await mount();
    await ledgerRead();
    press(blockButton("Rebuild budget", "Drop"));
    await ledgerChanges(store, "sha256:theirs");
    press(await confirmButton("Confirm drop"));
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]!.body.hash).toBe(HASH);
  });

  it("sends the hash held when the rename and new group dialogs opened", async () => {
    const { store } = await mount();
    await ledgerRead();
    press(blockButton("Rebuild budget", "Group options for Rebuild budget"));
    press(await screen.findByRole("menuitem", { name: "Rename…" }));
    await ledgerChanges(store, "sha256:theirs");
    press(await confirmButton("Save group"));
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]!.body.hash).toBe(HASH);
    await ledgerRead();
    tick("F-4");
    press(barButton("Move to group"));
    press(await screen.findByRole("menuitem", { name: "New group…" }));
    fireEvent.change(await screen.findByRole("textbox", { name: "Group title" }), {
      target: { value: "Budgets" },
    });
    // The page took the hash of the reloaded trace; the dialog keeps the one it opened with.
    await ledgerChanges(store, "sha256:later");
    press(await confirmButton("Create group"));
    await waitFor(() => expect(posts).toHaveLength(2));
    expect(posts[1]!.body.hash).toBe("sha256:theirs");
  });

  it("blocks every Drop while the trace holds no ledger hash, and offers Retry", async () => {
    served = traceOf({ ledger_hash: null });
    await mount();
    expect(await screen.findByText("The ledger could not be read"));
    for (const drop of [blockButton("Rebuild budget", "Drop"), blockButton("Flag names", "Drop")]) {
      expect(drop.getAttribute("aria-disabled")).toBe("true");
      press(drop);
    }
    press(within(row("F-4")).getByRole("button", { name: "More actions for F-4" }));
    const item = await screen.findByRole("menuitem", { name: "Drop…" });
    expect(item.getAttribute("aria-disabled")).toBe("true");
    fireEvent.keyDown(item, { key: "Escape" });
    tick("F-4");
    const bar = screen.getByRole("region", { name: "Selected findings" });
    expect(within(bar).getByRole("button", { name: "Drop" }).getAttribute("aria-disabled")).toBe(
      "true",
    );
    expect(screen.queryByRole("dialog")).toBeNull();
    served = traceOf();
    press(screen.getByRole("button", { name: "Retry" }));
    await waitFor(() =>
      expect(blockButton("Rebuild budget", "Drop").getAttribute("aria-disabled")).toBeNull(),
    );
    expect(screen.queryByRole("button", { name: "Retry" })).toBeNull();
  });

  it("holds the trace's hash from the first draw, and reads no ledger apart from it", async () => {
    await mount();
    press(blockButton("Rebuild budget", "Drop"));
    const confirm = screen.getByRole("button", { name: "Confirm drop" });
    expect(confirm.getAttribute("aria-disabled")).toBeNull();
    press(confirm);
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]!.body.hash).toBe(HASH);
    expect(docReads).toEqual([]);
  });

  it("sends the hash of the trace on screen, never one read apart from it", async () => {
    served = traceOf({ ledger_hash: "sha256:from-trace" });
    await mount();
    press(within(row("F-5")).getByRole("button", { name: "Reopen" }));
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]!.body.hash).toBe("sha256:from-trace");
    expect(docReads).toEqual([]);
  });

  it("takes the hash of a reloaded trace for the next change", async () => {
    const { store } = await mount();
    await ledgerChanges(store, "sha256:theirs");
    press(blockButton("Rebuild budget", "Group options for Rebuild budget"));
    press(await screen.findByRole("menuitemradio", { name: "Minor" }));
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]!.body.hash).toBe("sha256:theirs");
    expect(docReads).toEqual([]);
  });

  it("keeps the typed title and summary when a rename or a new group is refused", async () => {
    answer = { status: 400, body: { error: "bad", message: "Refused" } };
    await mount();
    await ledgerRead();
    const field = (name: string) => screen.getByRole<HTMLInputElement>("textbox", { name });
    const rename = async () => {
      press(blockButton("Rebuild budget", "Group options for Rebuild budget"));
      press(await screen.findByRole("menuitem", { name: "Rename…" }));
    };
    await rename();
    fireEvent.change(field("Title"), { target: { value: "My title" } });
    fireEvent.change(field("Summary"), { target: { value: "My summary" } });
    press(await confirmButton("Save group"));
    expect(await within(block("Rebuild budget")).findByText("Refused"));
    await ledgerRead();
    await rename();
    expect(field("Title").value).toBe("My title");
    expect(field("Summary").value).toBe("My summary");
    press(screen.getByRole("button", { name: "Cancel" }));

    tick("F-4");
    const newGroup = async () => {
      press(barButton("Move to group"));
      press(await screen.findByRole("menuitem", { name: "New group…" }));
    };
    await newGroup();
    fireEvent.change(field("Group title"), { target: { value: "Budgets" } });
    press(await confirmButton("Create group"));
    await waitFor(() => expect(posts).toHaveLength(2));
    await ledgerRead();
    await newGroup();
    expect(field("Group title").value).toBe("Budgets");
  });

  it("reads the ledger again after a saved change, so the next one is not refused", async () => {
    await mount();
    await ledgerRead();
    served = { ...dropped("F-1"), ledger_hash: "sha256:after" };
    await dropFromRowMenu("F-1");
    await waitFor(() => expect(row("F-1")).toBeNull());
    await ledgerRead();
    await dropFromRowMenu("F-2");
    await waitFor(() => expect(posts).toHaveLength(2));
    expect(posts[1]!.body.hash).toBe("sha256:after");
  });
});

describe("where focus goes after a change", () => {
  it("moves to the next row after a drop, and announces it", async () => {
    await mount();
    await ledgerRead();
    served = dropped("F-1");
    await dropFromRowMenu("F-1");
    await waitFor(() => expect(document.activeElement).toBe(checkbox("F-2")));
    expect(announced("Dropped F-1")).toBe(true);
  });

  it("follows the finding it reopened", async () => {
    await mount();
    await ledgerRead();
    served = after("F-5", { state: "open" });
    const reopen = within(row("F-5")).getByRole("button", { name: "Reopen" });
    reopen.focus();
    press(reopen);
    await waitFor(() => expect(document.activeElement).toBe(checkbox("F-5")));
    expect(announced("Reopened F-5")).toBe(true);
  });

  it("follows the findings a move took, and the ones Clear unticked", async () => {
    await mount();
    await ledgerRead();
    tick("F-3");
    const clear = barButton("Clear");
    clear.focus();
    press(clear);
    await waitFor(() => expect(document.activeElement).toBe(checkbox("F-3")));
    expect(announced("Selection cleared")).toBe(true);
    tick("F-1");
    press(barButton("Move to group"));
    press(await screen.findByRole("menuitem", { name: /Flag names/ }));
    await waitFor(() => expect(document.activeElement).toBe(checkbox("F-1")));
    expect(announced("Moved F-1 to Flag names")).toBe(true);
  });
});

describe("what a block's actions take", () => {
  it("leaves done findings out of a group's Drop and Plan a fix", async () => {
    served = after("F-2", { state: "done", plan: "atlas-done" });
    const { store } = await mount();
    await ledgerRead();
    press(blockButton("Rebuild budget", "Plan a fix"));
    expect(findings(store)).toEqual([expect.objectContaining({ ids: ["F-1"] })]);
    press(blockButton("Rebuild budget", "Drop"));
    expect(screen.getByRole("heading", { name: "Drop F-1" }));
    press(await confirmButton("Confirm drop"));
    await waitFor(() => expect(posts).toHaveLength(1));
    expect(posts[0]!.body.ids).toEqual(["F-1"]);
  });

  it("holds the head and every block to 200 findings", async () => {
    const ids = Array.from({ length: 201 }, (_, n) => `F-${n + 1}`);
    const grouped = ids.map((id) => ledgerEntry({ id, group: "G-1", importance: "high" }));
    const unsorted = ids.map((id) => ledgerEntry({ id: `${id}0000`, sorted: false }));
    served = traceOf({
      findings: [...grouped, ...unsorted],
      finding_groups: [
        ledgerGroup({ id: "G-1", title: "Everything", importance: "high", members: ids }),
      ],
    });
    await mount();
    await ledgerRead();
    const head = document.querySelector<HTMLElement>('button[data-look="primary"]')!;
    const blocked = [
      head,
      ...["Discuss in chat", "Plan a fix", "Drop"].map((n) => blockButton("Everything", n)),
      ...["Discuss in chat", "Drop"].map((n) => blockButton("Not sorted yet", n)),
    ];
    for (const button of blocked) {
      expect(button.getAttribute("aria-disabled")).toBe("true");
      const why = document.getElementById(button.getAttribute("aria-describedby")!);
      expect(why?.textContent).toBe("Select at most 200 findings");
    }
  });

  it("shows each row's importance, and names a row's buttons and a group's menu", async () => {
    await mount();
    expect(row("F-4").querySelector(".findings-row__meta")!.textContent).toContain("Worth doing");
    expect(row("F-1").querySelector(".findings-row__meta")!.textContent).toContain("Important");
    for (const name of ["Discuss in chat", "Reopen"]) {
      const button = within(row("F-5")).getByRole("button", { name });
      const described = button.getAttribute("aria-describedby")!.split(" ");
      expect(described.map((id) => document.getElementById(id)?.textContent)).toContain("F-5");
    }
    expect(blockButton("Flag names", "Group options for Flag names"));
  });

  it("lists a group's findings under a disclosure that starts open", async () => {
    await mount();
    const toggle = within(block("Rebuild budget")).getByRole("button", { name: "3 findings" });
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    const list = document.getElementById(toggle.getAttribute("aria-controls")!)!;
    expect(list.contains(row("F-1"))).toBe(true);
    expect(list.hidden).toBe(false);
    press(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    expect(list.hidden).toBe(true);
    expect(within(block("Not sorted yet")).queryByRole("button", { name: "1 finding" })).toBeNull();
  });
});

describe("what a row and a reader are offered", () => {
  const menuOf = async (id: string) => {
    press(within(row(id)).getByRole("button", { name: `More actions for ${id}` }));
    await screen.findByRole("menuitem", { name: "Plan a fix" });
    const names = screen.getAllByRole("menuitem").map((item) => item.textContent);
    fireEvent.keyDown(screen.getByRole("menu"), { key: "Escape" });
    await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
    return names;
  };

  it("gives a set-aside row Reopen and no Drop, an open one Drop and no Reopen", async () => {
    await mount();
    await ledgerRead();
    expect(within(row("F-1")).queryByRole("button", { name: "Reopen" })).toBeNull();
    expect(await menuOf("F-1")).toContain("Drop…");
    expect(within(row("F-5")).getByRole("button", { name: "Reopen" }));
    expect(await menuOf("F-5")).not.toContain("Drop…");
  });

  it("takes the actions from a commenter and gives them back to an editor", async () => {
    const view = await mount();
    const asRole = (role: "commenter" | "editor") =>
      act(() => {
        view.store.set(featureRolesAtom, new Map([["atlas", role]]));
        view.store.set(serverInfoAtom, hostedInfo({ read_only: [] }));
      });
    asRole("commenter");
    expect(screen.queryByRole("button", { name: "Drop" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Reopen" })).toBeNull();
    asRole("editor");
    expect(blockButton("Rebuild budget", "Drop"));
    expect(within(row("F-5")).getByRole("button", { name: "Reopen" }));
  });
});

describe("a selection and the ledger moving", () => {
  it("says the file changed, and sends only what is still listed on the next try", async () => {
    answer = {
      status: 409,
      body: { result: "conflict", current_text: "x", current_hash: "sha256:theirs" },
    };
    await mount();
    await ledgerRead();
    ["F-1", "F-3"].forEach(tick);
    const bar = () => screen.getByRole("region", { name: "Selected findings" });
    const dropSelection = async () => {
      press(within(bar()).getByRole("button", { name: "Drop" }));
      press(await confirmButton("Confirm drop"));
    };
    served = dropped("F-3");
    await dropSelection();
    expect(await within(bar()).findByText(/The findings file changed/));
    await waitFor(() => expect(within(bar()).getByText("1 selected")));
    await dropSelection();
    await waitFor(() => expect(posts).toHaveLength(2));
    expect(posts.map((post) => post.body.ids)).toEqual([["F-1", "F-3"], ["F-1"]]);
  });

  it.each([
    ["Clear", () => press(barButton("Clear"))],
    ["unticking", () => tick("F-1")],
  ])("forgets a refused move once %s empties the selection", async (_, empty) => {
    answer = {
      status: 409,
      body: { result: "conflict", current_text: "x", current_hash: "sha256:theirs" },
    };
    await mount();
    await ledgerRead();
    const bar = () => screen.getByRole("region", { name: "Selected findings" });
    tick("F-1");
    press(barButton("Move to group"));
    press(await screen.findByRole("menuitem", { name: /Flag names/ }));
    expect(await within(bar()).findByText(/The findings file changed/));
    empty();
    expect(screen.queryByRole("region", { name: "Selected findings" })).toBeNull();
    tick("F-3");
    expect(within(bar()).queryByText(/The findings file changed/)).toBeNull();
  });

  it("announces the count in a live region mounted before the first tick", async () => {
    await mount();
    const before = [...document.querySelectorAll('[aria-live="polite"]')];
    tick("F-1");
    const live = [...document.querySelectorAll('[aria-live="polite"]')].filter(
      (region) => region.textContent === "1 selected",
    );
    expect(live).toHaveLength(1);
    expect(before).toContain(live[0]);
    const bar = screen.getByRole("region", { name: "Selected findings" });
    // The bar's own count is plain text, so it is not announced a second time.
    expect(within(bar).getByText("1 selected").closest("[aria-live]")).toBeNull();
  });
});
