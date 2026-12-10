import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { StatisticsError, type StatisticsClient } from "@/api/statistics";
import { sampleRecord } from "@/components/plan-overview/sample-record";
import { DEFAULT_PARAMS, type StatsParams } from "@/lib/statistics/params";
import { stats, viewOf } from "@/lib/statistics/test-data";
import type { StatsView } from "@/lib/statistics/view";

import { PlanDialog } from "./plan-dialog";
import { PlansTable } from "./plans-table";

afterEach(cleanup);

function mount(plan: StatisticsClient["plan"]) {
  const client: StatisticsClient = { load: () => new Promise(() => {}), plan };
  render(<PlanDialog id="plan-one" client={client} onClose={() => {}} />);
}

const PHASES = { contract: 0, executing: 600, adjudication: 0, retry: 0, waiting: 0 };

/// Plan `n` finished on day `n`, so the default order puts plan 1 last.
function row(n: number): StatsView["plans"][number] {
  return {
    id: `p${n}`,
    name: `Plan ${n}`,
    project: "alpha",
    finishedAt: new Date(2026, 10, n, 12),
    share: 0.5,
    activeHours: 1,
    agentSecs: 60,
    parallel: 1.25,
    value: 1000,
    cacheHit: null,
    phaseSecs: PHASES,
  };
}

const view: StatsView = {
  ...viewOf(stats([])),
  plans: Array.from({ length: 12 }, (_, index) => row(index + 1)),
};

const client: StatisticsClient = {
  load: () => new Promise(() => {}),
  plan: () => Promise.resolve(sampleRecord),
};

/// The table with its parameters in state, as the route holds them. "Back" clears the open plan
/// without going through the dialog.
function Page({ initial = DEFAULT_PARAMS }: { initial?: StatsParams }) {
  const [params, setParams] = useState(initial);
  return (
    <>
      <button type="button" onClick={() => setParams({ ...params, plan: null })}>
        Back
      </button>
      <PlansTable view={view} params={params} onParams={setParams} client={client} />
    </>
  );
}

const nameButton = (n: number) => document.getElementById(`st-plan-p${n}`);

function openFromCell(n: number) {
  const tableRow = nameButton(n)?.closest("tr");
  if (!tableRow) throw new Error("the plan's row is not shown");
  fireEvent.click(within(tableRow).getByText("alpha"));
  return screen.findByRole("dialog", { name: sampleRecord.plan_name });
}

async function closedOn(target: () => Element | null) {
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitFor(() => expect(document.activeElement).toBe(target()));
}

describe("PlanDialog", () => {
  it("renders the finished-plan sections of the loaded record", async () => {
    const plan = vi.fn(async () => sampleRecord);
    mount(plan);

    expect(screen.getByRole("status").textContent).toBe("Loading the plan record…");
    expect(screen.getByRole("dialog", { name: "Plan statistics" })).toBeTruthy();
    expect(await screen.findByRole("region", { name: "Timeline" })).toBeTruthy();
    expect(screen.getByRole("region", { name: "Models" })).toBeTruthy();
    expect(screen.getByRole("group", { name: "Totals" }).textContent).toContain("Gate time10m");
    expect(screen.getByRole("heading", { name: sampleRecord.plan_name })).toBeTruthy();
    expect(screen.getByText("plan-one")).toBeTruthy();
    expect(plan).toHaveBeenCalledWith("plan-one", expect.any(AbortSignal));
  });

  it("says a missing plan left the archive", async () => {
    mount(async () => {
      throw new StatisticsError(404, "statistics fetch failed: HTTP 404");
    });

    expect(await screen.findByText("This plan is no longer in the archive")).toBeTruthy();
  });

  it("retries a failed load", async () => {
    const plan = vi
      .fn<StatisticsClient["plan"]>()
      .mockRejectedValueOnce(new StatisticsError(500, "statistics fetch failed: HTTP 500"))
      .mockResolvedValue(sampleRecord);
    mount(plan);

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("HTTP 500");
    expect(alert.textContent).not.toContain("no longer in the archive");
    fireEvent.click(screen.getByRole("button", { name: "Retry" }));

    expect(await screen.findByRole("region", { name: "Timeline" })).toBeTruthy();
    expect(plan).toHaveBeenCalledTimes(2);
  });

  it("focus returns to the plan after the dialog closes", async () => {
    render(<Page />);
    const name = () => nameButton(5);

    const first = await openFromCell(5);
    fireEvent.click(within(first).getByRole("button", { name: "Close" }));
    await closedOn(name);

    await openFromCell(5);
    fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
    await closedOn(name);

    await openFromCell(5);
    // Radix starts listening for outside pointer-downs one task after the dialog mounts.
    await new Promise((resolve) => setTimeout(resolve, 0));
    const scrim = document.querySelector('[data-slot="dialog-overlay"]');
    if (!scrim) throw new Error("the dialog has no scrim");
    // The dialog dismisses once the press on the scrim completes as a click.
    fireEvent.pointerDown(scrim);
    fireEvent.click(scrim);
    await closedOn(name);

    await openFromCell(5);
    // The modal dialog hides the page from the accessibility tree.
    fireEvent.click(screen.getByRole("button", { name: "Back", hidden: true }));
    await closedOn(name);

    cleanup();
    render(<Page initial={{ ...DEFAULT_PARAMS, plan: "p1" }} />);
    expect(nameButton(1)).toBeNull();
    const hidden = await screen.findByRole("dialog", { name: sampleRecord.plan_name });
    fireEvent.click(within(hidden).getByRole("button", { name: "Close" }));
    await closedOn(() => document.getElementById("st-plans-title"));
  });
});
