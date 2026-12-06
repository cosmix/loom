import { act, cleanup, render, screen, within } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import type { ReactNode } from "react";
import { createMemoryRouter, RouterProvider } from "react-router";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import checklistFixture from "@/plan/api/fixtures/checklist.json";
import hello from "@/plan/api/fixtures/hello.json";
import optionsFixture from "@/plan/api/fixtures/pressure-options.json";
import runStateFixture from "@/plan/api/fixtures/run-state.json";
import hostedInfoFixture from "@/plan/api/fixtures/server-info-hosted.json";
import serverInfoFixture from "@/plan/api/fixtures/server-info.json";
import { checklistViewSchema, serverInfoSchema } from "@/plan/api/schema";
import { runStateSchema } from "@/plan/api/schema-run";
import { MetaplanPage } from "@/plan/feature/document-page";
import { runDialogAtom } from "@/plan/offers/actions-run";
import { AbandonDialog } from "@/plan/run/abandon-dialog";
import { DashboardButton } from "@/plan/run/dashboard-button";
import { PressureTestAction, PressureTestDetail } from "@/plan/run/plan-run-actions";
import { RunDialog } from "@/plan/run/run-dialog";
import { runStateAtom } from "@/plan/run/use-run";
import { SettingsDialog } from "@/plan/settings/settings-dialog";
import {
  authoringAtom,
  connectionAtom,
  projectAtom,
  serverInfoAtom,
  youAtom,
} from "@/plan/state/atoms";

// Contracts `hosted-hides-run-controls` and `operator-settings-read-only-when-hosted`: a hosted
// planner (ServerInfo.hosted set) draws no execution control and shows the operator's fetch
// policy read-only. The viewer holds authoring, so a solo planner would draw every control.

// Keep the page's above slot while leaving the summary renderer out, as the run panel tests do.
vi.mock("@/plan/concept/concept-route", () => ({
  ConceptRoute: ({ above, ledger }: { above?: ReactNode; ledger?: ReactNode }) => (
    <>
      <dl>{ledger}</dl>
      {above}
    </>
  ),
}));

const PLAN = "doc/plans/atlas/PLAN-one.md";
const hostedView = { ...hostedInfoFixture.hosted, sign_out_url: null };

const offer = (kind: "start_run" | "pressure_test", label: string) => ({
  id: kind,
  kind,
  label,
  target: PLAN,
  feature: "atlas",
});

/** Feature atlas with one written plan, offering a run and a pressure test. */
const checklist = checklistViewSchema.parse({
  ...checklistFixture.checklists[0]!,
  feature: "atlas",
  primary: offer("start_run", "Start a run"),
  secondary: [offer("pressure_test", "Pressure-test")],
  items: [],
  plan_rows: [
    {
      slug: "one",
      path: PLAN,
      title: "Plan one",
      state: "written",
      pressure_date: null,
      listed: true,
    },
  ],
});

/** A run of atlas's plan with a dashboard and an abandon record: what solo draws controls for. */
const runState = runStateSchema.parse({
  ...runStateFixture,
  workspace: "stopped",
  active_plan: PLAN,
  preselected: PLAN,
  plans: [{ path: PLAN, slug: "one", listed: true }],
  abandon: { ...runStateFixture.abandon, plan: PLAN },
});

const requested: string[] = [];

function reply(url: string): Response {
  const body = url.includes("/api/run/state")
    ? runStateFixture
    : url.includes("/api/pressure/options")
      ? optionsFixture
      : url.includes("/api/web-fetch")
        ? { mode: "listed", domains: ["docs.rs", "example.com"], revision: 0 }
        : {};
  return new Response(JSON.stringify(body), {
    status: 200,
    headers: { "Content-Type": "application/json" },
  });
}

beforeEach(() => {
  requested.length = 0;
  vi.stubGlobal(
    "fetch",
    vi.fn(async (input: RequestInfo | URL) => {
      const url = input instanceof Request ? input.url : String(input);
      requested.push(url);
      return reply(url);
    }),
  );
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

/** A hosted planner's store where this browser holds authoring. */
function hostedStore() {
  const store = createStore();
  store.set(
    serverInfoAtom,
    serverInfoSchema.parse({ ...serverInfoFixture, read_only: [], hosted: hostedView }),
  );
  store.set(youAtom, hello.you);
  store.set(authoringAtom, { holder: { ...hello.you, away_since: null, frees_at: null } });
  store.set(connectionAtom, { phase: "open", everOpen: true, lastMessageAt: Date.now() });
  store.set(projectAtom, { checklists: [checklist], standalone: [], moves: [] });
  store.set(runStateAtom, runState);
  store.set(runDialogAtom, { open: true, plan: PLAN });
  initClient(store);
  return store;
}

/** Lets mount effects run and their requests start. */
async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 50));
  });
}

const CONTROL = /start a run|pressure-test|abandon|commit|dashboard/i;

describe("hosted operation contracts", () => {
  it("hosted-hides-run-controls", async () => {
    const store = hostedStore();
    const page = (
      <>
        <MetaplanPage />
        <PressureTestAction path={PLAN} date={null} />
        <PressureTestDetail />
        <DashboardButton />
        <AbandonDialog state={runState} />
        <RunDialog />
      </>
    );
    const router = createMemoryRouter([{ path: "/f/:feature/*", element: page }], {
      initialEntries: ["/f/atlas/metaplan"],
    });
    const { container } = render(
      <Provider store={store}>
        <RouterProvider router={router} />
      </Provider>,
    );
    await settle();

    // The metaplan page drew its concept route (ledger and gaps), so the absences below are
    // the hosted page's and not an empty or loading render.
    expect(container.querySelector("dl")).not.toBeNull();
    expect(container.querySelector(".plan-gaps")).not.toBeNull();
    expect(screen.queryByText("Loading the feature")).toBeNull();
    expect(screen.queryAllByRole("button", { name: CONTROL })).toEqual([]);
    expect(screen.queryAllByRole("link", { name: CONTROL })).toEqual([]);
    expect(screen.queryAllByRole("checkbox", { name: CONTROL })).toEqual([]);
    expect(screen.queryAllByRole("dialog")).toEqual([]);
    expect(screen.queryByText("Run")).toBeNull();
    expect(screen.queryByText("Start a run")).toBeNull();
    expect(requested.filter((url) => url.includes("/api/run/state"))).toEqual([]);
  });

  it("operator-settings-read-only-when-hosted", async () => {
    const store = hostedStore();
    store.set(runDialogAtom, { open: false, plan: null });
    render(
      <Provider store={store}>
        <SettingsDialog open onOpenChange={() => {}} />
      </Provider>,
    );
    act(() => {
      screen.getByRole("tab", { name: "Web fetches" }).click();
    });
    await settle();

    const heading = await screen.findByRole("heading", {
      name: "Chosen by whoever runs this planner",
    });
    expect(heading).toBeTruthy();
    const dialog = screen.getByRole("dialog");
    expect(within(dialog).getByText("docs.rs")).toBeTruthy();
    expect(within(dialog).getByText("example.com")).toBeTruthy();
    expect(dialog.querySelectorAll("input, textarea, select")).toHaveLength(0);
    expect(within(dialog).queryAllByRole("button", { name: /save|add|paste|remove/i })).toEqual([]);
  });
});
