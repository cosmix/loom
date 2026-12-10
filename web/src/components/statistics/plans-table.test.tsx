import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { StatisticsClient } from "@/api/statistics";
import { DEFAULT_PARAMS, type StatsParams } from "@/lib/statistics/params";
import { stats, viewOf } from "@/lib/statistics/test-data";
import type { StatsView } from "@/lib/statistics/view";

import { PlansTable } from "./plans-table";

afterEach(cleanup);

const PHASES = { contract: 0, executing: 600, adjudication: 0, retry: 0, waiting: 0 };

/// Plan `n` finished on day `n` and ran for `13 - n` minutes, so the two orders oppose.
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
    value: n === 12 ? null : n * 1000,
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
  plan: () => new Promise(() => {}),
};

function mount(params: Partial<StatsParams> = {}) {
  const onParams = vi.fn();
  const chosen = { ...DEFAULT_PARAMS, ...params };
  render(<PlansTable view={view} params={chosen} onParams={onParams} client={client} />);
  return { onParams, chosen };
}

const names = () =>
  within(screen.getByRole("table"))
    .getAllByRole("button", { name: /^Plan \d/ })
    .map((button) => button.textContent);

describe("PlansTable", () => {
  it("sorts by the parameters and shows ten rows until asked for all", () => {
    mount();

    expect(names()).toHaveLength(10);
    expect(names()[0]).toBe("Plan 12");
    fireEvent.click(screen.getByRole("button", { name: "Show all 12 plans" }));
    expect(names()).toHaveLength(12);
    expect(screen.queryByRole("button", { name: /Show all/ })).toBeNull();
  });

  it("keeps a plan without a value last in either direction", () => {
    mount({ sort: "value", dir: "asc" });

    expect(names().slice(0, 2)).toEqual(["Plan 1", "Plan 2"]);
    fireEvent.click(screen.getByRole("button", { name: "Show all 12 plans" }));
    expect(names().at(-1)).toBe("Plan 12");
  });

  it("asks for a new column descending and marks the sorted one", () => {
    const { onParams, chosen } = mount();

    fireEvent.click(screen.getByRole("button", { name: "Agent time" }));

    expect(onParams).toHaveBeenCalledWith({ ...chosen, sort: "agent", dir: "desc" });
    const sorted = screen.getByRole("columnheader", { name: "Last active" });
    expect(sorted.getAttribute("aria-sort")).toBe("descending");
  });

  it("flips the direction on a second click", () => {
    const { onParams, chosen } = mount({ sort: "agent", dir: "desc" });

    fireEvent.click(screen.getByRole("button", { name: "Agent time" }));

    expect(onParams).toHaveBeenCalledWith({ ...chosen, sort: "agent", dir: "asc" });
  });

  it("opens a plan from its name", () => {
    const { onParams, chosen } = mount();

    const button = screen.getByRole("button", { name: "Plan 12" });
    expect(button.getAttribute("aria-haspopup")).toBe("dialog");
    expect(screen.queryByRole("dialog")).toBeNull();
    fireEvent.click(button);

    expect(onParams.mock.calls).toEqual([[{ ...chosen, plan: "p12" }]]);
  });

  it("opens a plan from a cell of its row", () => {
    const { onParams, chosen } = mount();

    const planRow = screen.getByRole("button", { name: "Plan 12" }).closest("tr");
    if (!planRow) throw new Error("the plan's name is not inside a table row");
    fireEvent.click(within(planRow).getByText("alpha"));

    expect(onParams.mock.calls).toEqual([[{ ...chosen, plan: "p12" }]]);
    expect(screen.getByText(/Select a plan for its statistics\./)).toBeTruthy();
  });

  it("shows the open plan in a dialog that Close dismisses", () => {
    const { onParams, chosen } = mount({ plan: "p12" });

    const dialog = screen.getByRole("dialog");
    fireEvent.click(within(dialog).getByRole("button", { name: "Close" }));

    expect(onParams.mock.calls).toEqual([[{ ...chosen, plan: null }]]);
  });
});
