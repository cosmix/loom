import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { DEFAULT_PARAMS, type StatsParams } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

import { UsageChart } from "./usage-chart";

const bucket = (label: string, from: number, to: number, total: number, plans: number) => ({
  label,
  start: new Date(2026, 10, from),
  end: new Date(2026, 10, to),
  plans,
  total,
  byModel: [
    { model: "opus", value: total / 4 },
    { model: "terra", value: (total * 3) / 4 },
  ],
});

const view = {
  unit: "tokens",
  unitLabel: "Fresh tokens",
  unpriced: [],
  kpis: { value: { current: 6000 } },
  models: [
    { model: "opus", effort: "high", color: "var(--series-1)", share: 0.2 },
    { model: "opus", effort: "low", color: "var(--series-1)", share: 0.05 },
    { model: "terra", effort: null, color: "var(--series-2)", share: 0.75 },
  ],
  buckets: [bucket("Week one", 2, 8, 4000, 2), bucket("Week two", 9, 15, 2000, 1)],
} as unknown as StatsView;

function renderChart(shown: StatsView = view) {
  const onParams = vi.fn<(next: StatsParams) => void>();
  const params = { ...DEFAULT_PARAMS, bucket: "week" as const };
  render(<UsageChart view={shown} params={params} onParams={onParams} />);
  return onParams;
}

afterEach(cleanup);

describe("statistics usage chart", () => {
  it("reads out the focused bar, and the selection otherwise", () => {
    renderChart();
    const readout = screen.getByTestId("usage-readout");
    expect(readout.textContent).toBe("6.0kwhole selection");

    const bar = screen.getByRole("button", { name: "Week two: 2.0k, 1 plan" });
    fireEvent.focus(bar);
    expect(readout.textContent).toBe("2.0kWeek two · 1 plan");

    fireEvent.blur(bar);
    expect(readout.textContent).toBe("6.0kwhole selection");
  });

  it("narrows the dates to the clicked bar's days", () => {
    const onParams = renderChart();

    fireEvent.click(screen.getByRole("button", { name: "Week one: 4.0k, 2 plans" }));

    expect(onParams.mock.lastCall![0]).toMatchObject({
      from: "2026-11-02",
      to: "2026-11-08",
      bucket: "day",
    });
  });

  it("switches the bar size", () => {
    const onParams = renderChart();
    const sizes = within(screen.getByRole("group", { name: "Bar size" }));
    expect(sizes.getByRole("button", { name: "Week" }).getAttribute("aria-pressed")).toBe("true");

    fireEvent.click(sizes.getByRole("button", { name: "Month" }));

    expect(onParams.mock.lastCall![0].bucket).toBe("month");
  });

  it("lists each model once with the share of all its efforts", () => {
    renderChart();
    const items = within(screen.getByRole("list", { name: "Models" })).getAllByRole("listitem");
    expect(items.map((item) => item.textContent?.trim())).toEqual(["opus 25%", "terra 75%"]);
  });

  it("shows a dash for a bar whose usage has no rate while other bars are priced", () => {
    renderChart({
      ...view,
      unit: "cost",
      unpriced: ["terra"],
      buckets: [bucket("Monday", 2, 2, 8, 1), bucket("Tuesday", 3, 3, 0, 1)],
    });

    expect(screen.getByRole("button", { name: "Monday: $8.00, 1 plan" })).toBeTruthy();
    fireEvent.focus(screen.getByRole("button", { name: "Tuesday: —, 1 plan" }));
    expect(screen.getByTestId("usage-readout").textContent).toBe("—Tuesday · 1 plan");
  });

  it("calls a model without a rate unpriced in the cost legend", () => {
    renderChart({ ...view, unit: "cost", unpriced: ["terra"] });
    const items = within(screen.getByRole("list", { name: "Models" })).getAllByRole("listitem");
    expect(items.map((item) => item.textContent?.trim())).toEqual(["opus 25%", "terra unpriced"]);
  });
});
