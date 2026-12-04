import { act, cleanup, render, screen } from "@testing-library/react";
import { createStore, Provider } from "jotai";
import { afterEach, beforeAll, expect, it, vi } from "vitest";

import { initClient } from "@/plan/api/client";
import optionsFixture from "@/plan/api/fixtures/pressure-options.json";
import pressureRunFixture from "@/plan/api/fixtures/pressure-run.json";
import stateFixture from "@/plan/api/fixtures/run-state.json";
import hostedFixture from "@/plan/api/fixtures/server-info-hosted.json";
import soloFixture from "@/plan/api/fixtures/server-info.json";
import stripFixture from "@/plan/api/fixtures/run-strip.json";
import { serverInfoSchema, type OfferView, type ServerInfo } from "@/plan/api/schema";
import { pressureRunSchema, type PressureRunView } from "@/plan/api/schema-pressure";
import { runStripSchema } from "@/plan/api/schema-run";
import { pressureRunAtom } from "@/plan/chat/pressure/use-pressure";
import { runOffer } from "@/plan/offers/actions";
import { pressureDialogAtom } from "@/plan/offers/actions-pressure";
import { runDialogAtom } from "@/plan/offers/actions-run";
import { planSocketAtom, serverInfoAtom } from "@/plan/state/atoms";
import { fakePlanSocket } from "@/test/fake-plan-socket";

import { HandoffMounts } from "./handoff-mounts";
import { runStripAtom } from "./use-run";

const pressure: OfferView = {
  id: "p",
  kind: "pressure_test",
  label: "Pressure",
  target: "plan.md",
};
const run: OfferView = { id: "r", kind: "start_run", label: "Run", target: "plan.md" };
const soloServer = serverInfoSchema.parse({ ...soloFixture, read_only: [] });

function mount(server: ServerInfo | null = soloServer) {
  const store = createStore();
  const harness = fakePlanSocket();
  store.set(planSocketAtom, harness.socket);
  store.set(serverInfoAtom, server);
  initClient(store);
  const fetchSpy = vi.fn<typeof fetch>(async (input) => {
    const url = String(input);
    if (url === "/api/pressure/options") return new Response(JSON.stringify(optionsFixture));
    if (url === "/api/run/state") return new Response(JSON.stringify(stateFixture));
    return new Response(JSON.stringify({ error: "not_found", message: url }), { status: 404 });
  });
  vi.stubGlobal("fetch", fetchSpy);
  const view = render(
    <Provider store={store}>
      <HandoffMounts />
    </Provider>,
  );
  return { store, fetchSpy, ...harness, ...view };
}

// The dialogs are a lazy chunk, transformed on its first import, which can outlast findBy*'s
// 1000 ms under load. Importing it here moves that cost out of the assertions' timeout.
beforeAll(() => import("@/plan/run/handoff-dialogs"));

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

it("wires the real subscriptions, offer actions and dialogs, and removes them on unmount", async () => {
  const { store, container, count, receive, unmount } = mount();
  expect(container.innerHTML).toBe("");
  expect(count("pressure_run")).toBe(1);
  expect(count("run_strip")).toBe(1);

  const pressureRun: PressureRunView = pressureRunSchema.parse(pressureRunFixture);
  receive({ type: "pressure_run", ...pressureRun });
  expect(store.get(pressureRunAtom)).toEqual(pressureRun);
  const strip = runStripSchema.parse(stripFixture);
  receive({ type: "run_strip", ...strip });
  expect(store.get(runStripAtom)).toEqual(strip);

  act(() => {
    expect(runOffer(pressure)).toBe(true);
  });
  expect(store.get(pressureDialogAtom)).toEqual({ open: true, plan: "plan.md" });
  expect(await screen.findByText("Pressure-test a plan")).toBeTruthy();

  act(() => {
    expect(runOffer(run)).toBe(true);
  });
  expect(store.get(runDialogAtom)).toEqual({ open: true, plan: "plan.md" });
  expect((await screen.findAllByText("Start a run")).length).toBeGreaterThan(0);

  unmount();
  expect(count("pressure_run")).toBe(0);
  expect(count("run_strip")).toBe(0);
  expect(runOffer(pressure)).toBe(false);
  expect(runOffer(run)).toBe(false);
});

it("waits for the initial mode and skips execution subscriptions and requests when hosted", () => {
  const { store, fetchSpy, count, resync } = mount(null);
  expect(fetchSpy).not.toHaveBeenCalled();

  act(() => store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture)));
  resync();
  expect(fetchSpy).not.toHaveBeenCalled();
  expect(count("run_strip")).toBe(0);
  expect(count("pressure_run")).toBe(0);
  expect(runOffer(run)).toBe(false);
  expect(runOffer(pressure)).toBe(false);
});

it("installs the solo subscriptions as soon as the hello sets the mode", async () => {
  const { store, fetchSpy, count } = mount(null);
  await act(async () => {
    store.set(serverInfoAtom, soloServer);
    expect(count("run_strip")).toBe(1);
    expect(count("pressure_run")).toBe(1);
  });
  expect(fetchSpy.mock.calls.map(([url]) => url)).toEqual([
    "/api/pressure/options",
    "/api/run/state",
  ]);
});

it("renders no handoff dialog when hosted even if both dialogs were opened", async () => {
  const { HandoffDialogs } = await import("./handoff-dialogs");
  const store = createStore();
  store.set(serverInfoAtom, serverInfoSchema.parse(hostedFixture));
  store.set(pressureDialogAtom, { open: true, plan: "plan.md" });
  store.set(runDialogAtom, { open: true, plan: "plan.md" });
  render(
    <Provider store={store}>
      <HandoffDialogs />
    </Provider>,
  );
  expect(screen.queryAllByRole("dialog")).toEqual([]);
});
