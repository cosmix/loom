import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore } from "jotai";
import { Provider } from "jotai/react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import authoringFixture from "@/plan/api/fixtures/authoring.json";
import checklistFixture from "@/plan/api/fixtures/checklist.json";
import docFixture from "@/plan/api/fixtures/files-doc.json";
import treeFixture from "@/plan/api/fixtures/files-tree.json";
import serverInfoFixture from "@/plan/api/fixtures/server-info.json";
import traceFixture from "@/plan/api/fixtures/trace.json";
import {
  authoringViewSchema,
  checklistViewSchema,
  serverInfoSchema,
  type ChecklistView,
} from "@/plan/api/schema";
import { traceViewSchema, type TraceView } from "@/plan/api/schema-trace";
import { routes } from "@/plan/router";
import { activeFeatureAtom, authoringAtom, projectAtom, serverInfoAtom } from "@/plan/state/atoms";

import { ledgerEntry, ledgerGroup } from "./entry-kit";

// The panel's desktop region, without its socket and transcript.
vi.mock("@/plan/chat/panel", async (original) => ({
  ...(await original<typeof import("@/plan/chat/panel")>()),
  ChatPanel: () => <aside aria-label="Chat" />,
  ChatRegistrations: () => null,
}));

const WIDE_QUERY = "(min-width: 1024px)";
const S03 = "doc/product/demo/section_03.md";
const FIRST_PLAN = "doc/plans/demo/PLAN-first.md";
/** The ledger's save hash, as the trace carries it. */
const HASH = "sha256:1ed9e7c0ffee";
const MARKUP_TITLE = "<img src=x onerror=alert(1)>";
const MARKUP_TEXT = "**bold**";
const DROPS = "/api/findings/status-many";
const STATUS = "/api/findings/status";

type Call = { url: URL; method: string; body: string | null };

let calls: Call[] = [];
let trace: TraceView;

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json" },
  });
}

function requestUrl(input: RequestInfo | URL): URL {
  const raw = typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
  return new URL(raw, "http://localhost");
}

/** The fixture trace, with section 03 written and a ledger of one open finding in one group. */
function baseTrace(): TraceView {
  const view = traceViewSchema.parse({ ...structuredClone(traceFixture), ledger_hash: HASH });
  view.documents.find((doc) => doc.path === S03)!.progress = "written";
  view.findings = [ledgerEntry({ id: "F-1", group: "G-1", text: "Rebuild ignores briefs" })];
  view.finding_groups = [ledgerGroup({ id: "G-1", title: "Rebuild budget", members: ["F-1"] })];
  return view;
}

function answer(url: URL, method: string): Response {
  const { pathname } = url;
  if (pathname === "/api/tree") return json(treeFixture);
  if (pathname === "/api/trace/demo") return json(trace);
  if (pathname === "/api/doc") {
    return json({ ...docFixture, path: `doc/${url.searchParams.get("path")}`, hash: HASH });
  }
  if (pathname.startsWith(STATUS) && method === "POST") {
    return json({ result: "saved", hash: "sha256:after", validation: null });
  }
  if (pathname === "/api/implemented-by") return json({ sections: {} });
  return json({ error: "not_found", message: "no such page" }, 404);
}

function stubServer(): void {
  vi.stubGlobal("fetch", (input: RequestInfo | URL, init?: RequestInit): Promise<Response> => {
    const url = requestUrl(input);
    const method = init?.method ?? (input instanceof Request ? input.method : "GET");
    const body = typeof init?.body === "string" ? init.body : null;
    calls.push({ url, method, body });
    return Promise.resolve(answer(url, method));
  });
}

function posted(path: string): unknown[] {
  return calls
    .filter((call) => call.method === "POST" && call.url.pathname === path)
    .map((call) => (call.body === null ? null : JSON.parse(call.body)));
}

function stubMedia(): void {
  vi.stubGlobal("matchMedia", (query: string) => ({
    matches: query === WIDE_QUERY,
    media: query,
    addEventListener() {},
    removeEventListener() {},
  }));
}

function section(number: string, name: string) {
  return { number, name, written: true, open_questions: 0 };
}

/** The demo feature with three written sections and plan first. */
function demoChecklist(): ChecklistView {
  const base = checklistFixture.checklists[0]!;
  return checklistViewSchema.parse({
    ...base,
    sections: [section("01", "Alpha"), section("02", "Beta"), section("03", "Gamma")],
    plan_rows: [{ ...base.plan_rows[0]!, slug: "first", path: FIRST_PLAN, title: "First" }],
    secondary: [],
  });
}

function renderRoutes(path: string): void {
  const store = createStore();
  initClient(store);
  store.set(serverInfoAtom, serverInfoSchema.parse({ ...serverInfoFixture, read_only: [] }));
  store.set(authoringAtom, authoringViewSchema.parse({ ...authoringFixture, holder: null }));
  store.set(projectAtom, { checklists: [demoChecklist()], standalone: [], moves: [] });
  store.set(activeFeatureAtom, null);
  const router = createMemoryRouter(routes, { initialEntries: [path] });
  render(
    <Provider store={store}>
      <RouterProvider router={router} />
    </Provider>,
  );
}

/** The row of one finding, once the page has drawn it. */
async function findingRow(id: string): Promise<HTMLElement> {
  return waitFor(() => {
    const row = document.getElementById(`finding-${id}`);
    if (!row) throw new Error(`no row for ${id}`);
    return row;
  });
}

/** A press as a pointer makes it, so a Radix menu trigger and a plain button both act. */
function press(element: HTMLElement): void {
  fireEvent.pointerDown(element, { button: 0, pointerId: 1 });
  fireEvent.pointerUp(element, { button: 0, pointerId: 1 });
  fireEvent.click(element);
}

beforeEach(() => {
  window.localStorage.clear();
  calls = [];
  trace = baseTrace();
  stubMedia();
  stubServer();
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("a row's Drop takes an optional reason and posts the status", async () => {
  renderRoutes("/f/demo/findings");

  const row = await findingRow("F-1");
  press(within(row).getByRole("button", { name: "More actions for F-1" }));
  press(await screen.findByRole("menuitem", { name: "Drop…" }));
  fireEvent.change(await screen.findByRole("textbox", { name: /reason/i }), {
    target: { value: "duplicate" },
  });
  const confirm = screen.getByRole("button", { name: "Confirm drop" });
  // Blocked until the page holds the ledger's hash.
  await waitFor(() => expect(confirm.getAttribute("aria-disabled")).not.toBe("true"));
  press(confirm);

  await waitFor(() => expect(posted(DROPS)).toHaveLength(1));
  expect(posted(DROPS)[0]).toEqual({
    feature: "demo",
    ids: ["F-1"],
    hash: HASH,
    status: { kind: "dropped", detail: "duplicate" },
  });
});

it("Reopen posts an open status for a dropped and a closed finding", async () => {
  trace.findings.push(
    ledgerEntry({ id: "F-8", state: "closed", status: { kind: "closed", detail: "fixed" } }),
    ledgerEntry({ id: "F-9", state: "dropped", status: { kind: "dropped", detail: "no" } }),
  );
  renderRoutes("/f/demo/findings");

  fireEvent.click(await screen.findByRole("button", { name: /Closed$/ }));
  for (const id of ["F-8", "F-9"]) {
    const reopen = within(await findingRow(id)).getByRole("button", { name: "Reopen" });
    await waitFor(() => expect(reopen.getAttribute("aria-disabled")).not.toBe("true"));
    press(reopen);
    await waitFor(() =>
      expect(posted(STATUS)).toContainEqual({
        feature: "demo",
        id,
        hash: HASH,
        status: { kind: "open" },
      }),
    );
  }
});

it("finding markup renders as text", async () => {
  trace.finding_groups[0]!.title = MARKUP_TITLE;
  trace.findings[0]!.finding.text = MARKUP_TEXT;
  renderRoutes("/f/demo/findings");

  await waitFor(() => expect(document.body.textContent).toContain(MARKUP_TITLE));
  expect((await findingRow("F-1")).textContent).toContain(MARKUP_TEXT);
  expect(document.querySelectorAll('img[src="x"]')).toHaveLength(0);
  const bold = [...document.querySelectorAll("strong, b")].filter((element) =>
    /^\s*bold\s*$/.test(element.textContent ?? ""),
  );
  expect(bold).toEqual([]);
});
