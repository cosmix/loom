import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";

import { StatisticsError, type StatisticsClient } from "@/api/statistics";
import { countsText } from "@/components/plan-overview/plan-math";
import { sampleRecord } from "@/components/plan-overview/sample-record";
import { DEFAULT_PARAMS, type StatsParams } from "@/lib/statistics/params";
import { stats, viewOf } from "@/lib/statistics/test-data";
import type { StatsView } from "@/lib/statistics/view";

import { PlansTable } from "./plans-table";

afterEach(cleanup);

const PHASES = { contract: 0, executing: 600, adjudication: 0, retry: 0, waiting: 0 };

function row(n: number): StatsView["plans"][number] {
  return {
    id: `p${n}`,
    name: `Plan ${n}`,
    project: "alpha",
    finishedAt: new Date(2026, 10, n, 12),
    share: 0.5,
    activeHours: 1,
    agentSecs: (13 - n) * 60,
    parallel: 1.25,
    value: n * 1000,
    cacheHit: null,
    phaseSecs: PHASES,
  };
}

const view: StatsView = {
  ...viewOf(stats([])),
  plans: Array.from({ length: 3 }, (_, index) => row(index + 1)),
};

const found: StatisticsClient = {
  load: () => new Promise(() => {}),
  plan: () => Promise.resolve(sampleRecord),
};

const gone: StatisticsClient = {
  load: () => new Promise(() => {}),
  plan: () => Promise.reject(new StatisticsError(404, "statistics fetch failed: HTTP 404")),
};

function mount(client: StatisticsClient, params: Partial<StatsParams> = {}) {
  const onParams = vi.fn();
  const chosen = { ...DEFAULT_PARAMS, ...params };
  render(<PlansTable view={view} params={chosen} onParams={onParams} client={client} />);
  return { onParams, chosen };
}

// One top-level it() per contract carrying the whole contract name: vitest joins describe and it
// with " > ", so loom's space-joined -t filter would select nothing under a describe block.
it("an open plan shows its statistics in a closable dialog", async () => {
  const { onParams, chosen } = mount(found, { plan: "p2" });

  const dialog = await screen.findByRole("dialog", { name: sampleRecord.plan_name });
  await within(dialog).findByText(countsText(sampleRecord));
  await within(dialog).findByRole("region", { name: "Plan statistics" });
  await within(dialog).findByRole("button", { name: "Copy summary" });
  await within(dialog).findByText(/^Saved to/);
  expect(await screen.findAllByRole("region", { name: "Plan statistics" })).toHaveLength(1);
  expect(await screen.findAllByRole("button", { name: "Close" })).toHaveLength(1);
  expect(screen.queryByRole("region", { name: "Plan breakdown" })).toBeNull();
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(screen.queryByText(/This view stays open/)).toBeNull();

  fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
  expect(onParams).toHaveBeenCalledWith({ ...chosen, plan: null });

  cleanup();
  const again = mount(found, { plan: "p2" });
  const reopened = await screen.findByRole("dialog", { name: sampleRecord.plan_name });
  fireEvent.click(await within(reopened).findByRole("button", { name: "Close" }));
  expect(again.onParams).toHaveBeenCalledWith({ ...again.chosen, plan: null });
});

it("a click anywhere on a plan row opens that plan", async () => {
  const { onParams, chosen } = mount(found);

  const name = await screen.findByRole("button", { name: "Plan 2" });
  const planRow = name.closest("tr");
  if (planRow === null) throw new Error("the plan's name is not inside a table row");
  fireEvent.click(await within(planRow).findByText("alpha"));
  expect(onParams).toHaveBeenCalledTimes(1);
  expect(onParams).toHaveBeenCalledWith({ ...chosen, plan: "p2" });

  cleanup();
  const fresh = mount(found);
  fireEvent.click(await screen.findByRole("button", { name: "Plan 2" }));
  expect(fresh.onParams).toHaveBeenCalledTimes(1);
  expect(fresh.onParams).toHaveBeenCalledWith({ ...fresh.chosen, plan: "p2" });
});

it("a plan missing from the archive says so in the dialog", async () => {
  mount(gone, { plan: "p2" });

  const dialog = await screen.findByRole("dialog");
  await within(dialog).findByText(/This plan is no longer in the archive/);
  await within(dialog).findByRole("button", { name: "Close" });
  expect(screen.queryByRole("region", { name: "Plan statistics" })).toBeNull();
});
