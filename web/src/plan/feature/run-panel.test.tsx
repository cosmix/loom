import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, expect, it, vi } from "vitest";

import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import traceFixture from "@/plan/api/fixtures/trace.json";
import { serverInfoSchema } from "@/plan/api/schema";
import type { FindingGroup, TraceFinding } from "@/plan/api/schema-trace";
import {
  atlas,
  offer,
  planRow,
  renderPage,
  runState,
  runStrip,
  stripSocket,
} from "@/plan/feature/pages-kit";
import type { ReactNode } from "react";

import { MetaplanPage } from "@/plan/feature/document-page";
import { registerOfferAction } from "@/plan/offers/actions";
import { runDialogAtom } from "@/plan/offers/actions-run";
import { fetchRunState } from "@/plan/run/use-run";
import { projectAtom, serverInfoAtom } from "@/plan/state/atoms";
import { ledgerEntry, ledgerGroup } from "@/plan/trace/entry-kit";

// Keep the page's above slot while leaving the summary renderer out of these panel tests.
vi.mock("@/plan/concept/concept-route", () => ({
  ConceptRoute: ({ above, ledger }: { above?: ReactNode; ledger?: ReactNode }) => (
    <>
      <dl>{ledger}</dl>
      {above}
    </>
  ),
}));

const PATH = "/f/atlas/metaplan";
const ONE = "doc/plans/atlas/PLAN-one.md";
const TWO = "doc/plans/atlas/PLAN-two.md";
const handler = vi.fn();
let unregister: (() => void)[] = [];

beforeEach(() => {
  handler.mockReset();
  unregister = [registerOfferAction("plan_follow_ups", handler)];
});

afterEach(() => {
  cleanup();
  unregister.forEach((remove) => remove());
  vi.unstubAllGlobals();
});

/** The server's answer to `/api/run/state`, read afresh on each request. */
function serveRunState(answer: () => Response): void {
  vi.stubGlobal("fetch", () => Promise.resolve(answer()));
}
const json = (body: unknown, status = 200) => new Response(JSON.stringify(body), { status });

const written = atlas({ plan_rows: [planRow("one", "written"), planRow("two", "written")] });
const start = () => screen.getAllByRole("button", { name: "Start a run" });

it("omits the hosted metaplan Run row without requesting run state", () => {
  const store = createStore();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(projectAtom, { checklists: [written], standalone: [], moves: [] });
  const fetchSpy = vi.fn<typeof fetch>(async () => json(traceFixture));
  vi.stubGlobal("fetch", fetchSpy);
  const router = createMemoryRouter([{ path: "/f/:feature/metaplan", element: <MetaplanPage /> }], {
    initialEntries: [PATH],
  });
  render(
    <Provider store={store}>
      <RouterProvider router={router} />
    </Provider>,
  );

  expect(screen.queryByText("Run")).toBeNull();
  expect(screen.queryByRole("button", { name: "Start a run" })).toBeNull();
  expect(fetchSpy.mock.calls.map(([url]) => url)).not.toContain("/api/run/state");
});

it("draws one Start a run button for the first written plan, however many are written", () => {
  const { store } = renderPage(<MetaplanPage />, PATH, written, {
    holder: "me",
    run: runState({ workspace: "done", active_plan: null, preselected: null }),
  });

  expect(start()).toHaveLength(1);
  fireEvent.click(start()[0]!);
  expect(store.get(runDialogAtom)).toEqual({ open: true, plan: ONE });
});

it("targets the start_run offer's plan, then the preselected one", () => {
  const offered = atlas({
    plan_rows: [planRow("one", "written"), planRow("two", "written")],
    primary: offer("start_run", "Start a run", TWO),
  });
  const first = renderPage(<MetaplanPage />, PATH, offered, { holder: "me" });
  fireEvent.click(start()[0]!);
  expect(first.store.get(runDialogAtom).plan).toBe(TWO);
  first.unmount();

  const preselected = renderPage(<MetaplanPage />, PATH, written, {
    holder: "me",
    run: runState({ workspace: "done", active_plan: null, preselected: TWO }),
  });
  fireEvent.click(start()[0]!);
  expect(preselected.store.get(runDialogAtom).plan).toBe(TWO);
});

it("ignores a preselected plan that is not a written plan of this feature", () => {
  const { store } = renderPage(<MetaplanPage />, PATH, written, {
    holder: "me",
    run: runState({ workspace: "done", active_plan: null, preselected: "doc/plans/PLAN-x.md" }),
  });
  fireEvent.click(start()[0]!);
  expect(store.get(runDialogAtom).plan).toBe(ONE);
});

it("makes the start button the page's primary only when the checklist's primary is start_run", () => {
  const primary = renderPage(
    <MetaplanPage />,
    PATH,
    atlas({ plan_rows: [planRow("one", "written")], primary: offer("start_run", "Start", ONE) }),
  );
  expect(start()[0]!.getAttribute("data-look")).toBe("primary");
  primary.unmount();

  renderPage(<MetaplanPage />, PATH, atlas({ plan_rows: [planRow("one", "written")] }));
  expect(start()[0]!.getAttribute("data-look")).toBe("secondary");
});

it("blocks the start button with one reason while another browser holds authoring", () => {
  renderPage(<MetaplanPage />, PATH, written, { holder: "other" });

  expect(start()[0]!.getAttribute("aria-disabled")).toBe("true");
  expect(screen.getAllByText("Ada holds authoring")).toHaveLength(1);
});

it("draws the blocked reason as a lock-led line under the run status, which describes the button", () => {
  renderPage(<MetaplanPage />, PATH, written, { holder: "other" });

  const row = screen.getByRole("region", { name: "Run" });
  const button = within(row).getByRole("button", { name: "Start a run" });
  const reason = document.getElementById(button.getAttribute("aria-describedby")!)!;
  expect(reason.textContent).toBe("Ada holds authoring");
  expect(reason.querySelector("svg")).not.toBeNull();
  // The reason sits with the status it blocks; the button is in the row's action column.
  const status = within(row).getByRole("status");
  expect(status.parentElement).toBe(reason.parentElement);
  expect(status.compareDocumentPosition(reason) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(reason.parentElement!.contains(button)).toBe(false);
});

it("labels the Run row and ends it with the Start a run button", async () => {
  renderPage(<MetaplanPage />, PATH, written, { holder: "me" });

  expect(screen.getByText("Run", { selector: ".header-ledger__label" })).toBeTruthy();
  const row = screen.getByRole("region", { name: "Run" });
  expect(
    row.lastElementChild!.contains(within(row).getByRole("button", { name: "Start a run" })),
  ).toBe(true);
});

it("draws no start button when no plan is written", () => {
  renderPage(<MetaplanPage />, PATH, atlas({ plan_rows: [planRow("one", "running")] }), {
    holder: "me",
  });
  expect(screen.queryByRole("button", { name: "Start a run" })).toBeNull();
});

it("reads a run of this feature's plan with its merge progress", () => {
  const checklist = atlas({ plan_rows: [planRow("one", "running"), planRow("two", "written")] });
  renderPage(<MetaplanPage />, PATH, checklist, {
    run: runState({ workspace: "running", active_plan: ONE }),
    strip: runStrip({ plan: ONE, merged: 1, total: 3 }),
  });

  expect(screen.getByText("one is running: 1 of 3 stages merged.")).toBeTruthy();
  expect(screen.getByRole("link", { name: "Open dashboard" })).toBeTruthy();
});

it("does not read another feature's run as this feature's", () => {
  renderPage(<MetaplanPage />, PATH, written, {
    holder: "me",
    run: runState({ workspace: "running", active_plan: "doc/plans/other/PLAN-z.md" }),
    strip: runStrip({ plan: "doc/plans/other/PLAN-z.md", merged: 2, total: 4 }),
  });

  expect(screen.getByText("Another plan holds the workspace.")).toBeTruthy();
  expect(screen.queryByText(/stages merged/)).toBeNull();
  expect(screen.queryByRole("link", { name: "Open dashboard" })).toBeNull();
});

it("says nothing is running, and offers no dashboard link without a dashboard url", () => {
  renderPage(<MetaplanPage />, PATH, written, {
    run: runState({ workspace: "absent", active_plan: null, dashboard_url: null }),
  });

  expect(screen.getByText("Nothing is running.")).toBeTruthy();
  expect(screen.queryByRole("link", { name: "Open dashboard" })).toBeNull();
});

it("says the run state could not be read, with Start blocked, when the request fails", async () => {
  serveRunState(() => json({ error: "internal", message: "boom" }, 500));
  renderPage(<MetaplanPage />, PATH, written, { holder: "me" });

  const status = await screen.findByRole("status");
  expect(status.textContent).toBe("Could not read the run state.");
  expect(screen.queryByText("Nothing is running.")).toBeNull();
  expect(start()[0]!.getAttribute("aria-disabled")).toBe("true");
  expect(screen.getAllByText("Run state unavailable.")).toHaveLength(1);
});

it("says it is checking while the run state request is out, with Start enabled", () => {
  vi.stubGlobal("fetch", () => new Promise<Response>(() => {}));
  renderPage(<MetaplanPage />, PATH, written, { holder: "me" });

  expect(screen.getByRole("status").textContent).toBe("Checking for a run.");
  expect(start()[0]!.getAttribute("aria-disabled")).toBeNull();
});

it("leaves the checking line when the first of two overlapping requests answers", async () => {
  const answers: ((response: Response) => void)[] = [];
  vi.stubGlobal(
    "fetch",
    (input: RequestInfo | URL) =>
      new Promise<Response>((resolve) => {
        // The Findings link reads the trace too; it is not one of the run state requests.
        if (String(input).includes("/api/run/state")) answers.push(resolve);
      }),
  );
  const { store } = renderPage(<MetaplanPage />, PATH, written, { holder: "me" });
  // The shell's own fetch on arrival goes out after the page's, and overtakes it.
  void fetchRunState(store);
  expect(answers).toHaveLength(2);
  expect(screen.getByRole("status").textContent).toBe("Checking for a run.");

  act(() => answers[0]!(json(runState({ workspace: "done", active_plan: null }))));

  expect((await screen.findByRole("status")).textContent).toBe("Nothing is running.");
  act(() => answers[1]!(json({ error: "internal", message: "boom" }, 500)));
  expect(screen.getByRole("status").textContent).toBe("Nothing is running.");
});

it("follows the run state when the strip's plan changes under an open page", async () => {
  const running = runState({ workspace: "running", active_plan: ONE, offer: "none_running" });
  let served: unknown = running;
  serveRunState(() => json(served));
  const checklist = atlas({ plan_rows: [planRow("one", "done"), planRow("two", "written")] });
  const strip = runStrip({ plan: ONE, merged: 1, total: 3 });
  const { store } = renderPage(<MetaplanPage />, PATH, checklist, { run: running, strip });
  const socket = stripSocket(store);
  expect((await screen.findByRole("status")).textContent).toBe(
    "one is running: 1 of 3 stages merged.",
  );

  // The run finished: the plan is renamed, the strip loses it, and the workspace reads done.
  served = runState({ workspace: "done", active_plan: null, offer: "start", preselected: null });
  act(() => socket.push(runStrip({ plan: null, daemon_running: false, merged: 0, total: 0 })));

  expect(await screen.findByText("Nothing is running.")).toBeTruthy();
  expect(screen.getByRole("status").textContent).toBe("Nothing is running.");
  socket.dispose();
});

it("does not call a plan file left as running a live run", async () => {
  const one = atlas({ plan_rows: [planRow("one", "running"), planRow("two", "written")] });
  const first = renderPage(<MetaplanPage />, PATH, one, {
    run: runState({ workspace: "absent", active_plan: null }),
  });
  expect((await screen.findByRole("status")).textContent).toBe(
    "No run is active here. one still reads as running.",
  );
  expect(screen.queryByText("Nothing is running.")).toBeNull();
  first.unmount();

  const several = atlas({ plan_rows: [planRow("one", "running"), planRow("two", "running")] });
  renderPage(<MetaplanPage />, PATH, several, {
    run: runState({ workspace: "done", active_plan: null }),
  });
  expect((await screen.findByRole("status")).textContent).toBe(
    "No run is active here. 2 plans still read as running.",
  );
});

it("keeps the plain idle line when no plan reads as running", async () => {
  renderPage(<MetaplanPage />, PATH, written, {
    run: runState({ workspace: "done", active_plan: null }),
  });
  expect((await screen.findByRole("status")).textContent).toBe("Nothing is running.");
});

it("refuses a dashboard url that is not http", () => {
  renderPage(<MetaplanPage />, PATH, written, {
    run: runState({ workspace: "absent", active_plan: null, dashboard_url: "javascript:alert(1)" }),
  });
  expect(screen.queryByRole("link", { name: "Open dashboard" })).toBeNull();
});

it("lists no plans: the spine and the plan pages carry each plan's state", () => {
  renderPage(
    <MetaplanPage />,
    PATH,
    atlas({ plan_rows: [planRow("one", "done"), planRow("two", "written")] }),
  );

  const panel = screen.getByRole("region", { name: "Run" });
  expect(within(panel).queryByRole("list")).toBeNull();
  expect(within(panel).queryByRole("link", { name: "one" })).toBeNull();
  expect(start()).toHaveLength(1);
});

const finished = (secondary: ReturnType<typeof offer>[]) =>
  atlas({
    plan_rows: [planRow("one", "done"), planRow("two", "done")],
    current: { kind: "ready_all_done" },
    secondary,
  });

it("says a finished feature's plans are done and draws no follow-up button", () => {
  renderPage(<MetaplanPage />, PATH, finished([offer("plan_follow_ups", "Plan follow-ups")]));

  expect(screen.getByRole("status").textContent).toBe("Every plan is done.");
  expect(screen.queryByRole("link", { name: /what was built/ })).toBeNull();
  expect(screen.queryByRole("button", { name: "Plan follow-ups" })).toBeNull();
  expect(screen.queryByText("Next round")).toBeNull();
  expect(handler).not.toHaveBeenCalled();
});

it("draws nothing for a feature with no plan: the metaplan's queue offers writing one", () => {
  renderPage(<MetaplanPage />, PATH, atlas({ plan_rows: [] }));

  expect(screen.queryByRole("region", { name: "Run" })).toBeNull();
  expect(screen.queryByRole("status")).toBeNull();
});

/** Serves the run state and the given trace, and counts the trace requests. */
function serveWithTrace(trace: unknown): { traceRequests: () => number } {
  let traces = 0;
  vi.stubGlobal("fetch", (input: RequestInfo | URL) => {
    if (!String(input).includes("/api/trace/")) {
      return Promise.resolve(json(runState({ workspace: "done", active_plan: null })));
    }
    traces += 1;
    return Promise.resolve(json(trace));
  });
  return { traceRequests: () => traces };
}

/** The trace fixture with a ledger of its own. */
const ledger = (findings: TraceFinding[], finding_groups: FindingGroup[] = []) => ({
  ...traceFixture,
  findings,
  finding_groups,
});

it("links the Findings page with the number still open", async () => {
  serveWithTrace(ledger([ledgerEntry({ id: "F-1" }), ledgerEntry({ id: "F-2", state: "done" })]));
  renderPage(<MetaplanPage />, PATH, written, { holder: "me" });

  const row = await screen.findByRole("region", { name: "Findings" });
  expect(within(row).getByText("1 open")).toBeTruthy();
  const link = within(row).getByRole("link", { name: "Open findings" });
  expect(link.getAttribute("href")).toBe("/f/atlas/findings");
  expect(within(row).queryByRole("link", { name: /^Left / })).toBeNull();
});

const from = (plan: string) => `REVIEW-PLAN-atlas-${plan}.md#open-findings (build, 1a2b)`;
const ran = atlas({ plan_rows: [planRow("one", "done"), planRow("two", "done")] });
const left = () => screen.findByRole("link", { name: /^Left / });

it("says what the newest completed run left open, by group, and links to the page", async () => {
  const findings = [
    ledgerEntry({ id: "F-1", source: from("one") }),
    ledgerEntry({ id: "F-2", source: from("two"), group: "G-1" }),
    ledgerEntry({ id: "F-3", source: from("two"), group: "G-1" }),
    ledgerEntry({ id: "F-4", source: from("two"), importance: "high" }),
    ledgerEntry({ id: "F-5", source: from("two"), state: "dropped" }),
    ledgerEntry({ id: "F-6", source: from("two") }),
    // G-1 is important through a member this run did not file: the server shows the group so.
    ledgerEntry({ id: "F-7", group: "G-1", importance: "high" }),
  ];
  serveWithTrace(
    ledger(findings, [
      ledgerGroup({ id: "G-1", importance: "high", members: ["F-2", "F-3", "F-7"] }),
    ]),
  );
  renderPage(<MetaplanPage />, PATH, ran, { holder: "me" });

  const link = await left();
  expect(link.textContent).toBe("Left 3 groups to look at, 2 important");
  expect(link.getAttribute("href")).toBe("/f/atlas/findings");
});

it("drops the important count when nothing the run left is important", async () => {
  serveWithTrace(ledger([ledgerEntry({ id: "F-1", source: from("one") })]));
  renderPage(<MetaplanPage />, PATH, ran, { holder: "me" });

  expect((await left()).textContent).toBe("Left 1 group to look at");
});

it("says nothing for a run with nothing open, or a plan that has not completed", async () => {
  const findings = [
    ledgerEntry({ id: "F-1", source: from("one") }),
    ledgerEntry({ id: "F-2", source: from("two"), state: "planned" }),
    ledgerEntry({ id: "F-3", source: from("three") }),
  ];
  serveWithTrace(ledger(findings));
  const rows = [planRow("one", "done"), planRow("two", "done"), planRow("three", "running")];
  renderPage(<MetaplanPage />, PATH, atlas({ plan_rows: rows }), { holder: "me" });

  await screen.findByRole("region", { name: "Findings" });
  expect(screen.queryByRole("link", { name: /^Left / })).toBeNull();
});

it("draws no Findings link while the ledger is empty", async () => {
  const served = serveWithTrace({ ...traceFixture, findings: [] });
  renderPage(<MetaplanPage />, PATH, written, { holder: "me" });

  await waitFor(() => expect(served.traceRequests()).toBeGreaterThan(0));
  await screen.findByText("Nothing is running.");
  expect(screen.queryByRole("link", { name: /findings/i })).toBeNull();
  expect(screen.queryByRole("region", { name: "Findings" })).toBeNull();
});
