import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { DayTable } from "@/components/statistics/day-table";
import { formatShare, formatValue } from "@/components/statistics/format";
import { dayLabel } from "@/lib/statistics/labels";
import { DEFAULT_PARAMS } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

const DAYS = Array.from({ length: 12 }, (_, index) => {
  const active = index !== 1;
  return {
    date: `2026-11-${String(20 - index).padStart(2, "0")}`,
    weekday: 0,
    plans: active ? 2 : 0,
    activeHours: active ? 3 : 0,
    agentSecs: active ? 5400 : 0,
    value: active ? 4000 : 0,
    byModel: active ? [{ model: "model-a", value: 4000 }] : [],
    cacheHit: active ? 0.5 : null,
    friction: active ? 0.1 : null,
    topModel: active ? "model-a" : null,
  };
});

const VIEW = {
  unit: "tokens",
  unitLabel: "Fresh tokens",
  days: DAYS,
  models: [{ model: "model-a", color: "var(--series-1)" }],
} as unknown as StatsView;

function mount() {
  const onParams = vi.fn();
  render(<DayTable view={VIEW} params={DEFAULT_PARAMS} onParams={onParams} />);
  return onParams;
}

const date = (day: number) => dayLabel(new Date(2026, 10, day));

const cells = (row: number) =>
  Array.from(screen.getAllByRole("row")[row].querySelectorAll("td"), (cell) => cell.textContent);

afterEach(cleanup);

describe("DayTable", () => {
  it("lists a day's figures and its split by model", () => {
    mount();
    expect(cells(1)).toEqual([
      `${date(20)} Mon`,
      "2",
      "3",
      "1h 30m",
      formatValue("tokens", 4000),
      "",
      formatShare(0.5),
      formatShare(0.1),
      "model-a",
    ]);
    const split = `model-a ${formatValue("tokens", 4000)}`;
    expect(screen.getAllByRole("img", { name: split })).toHaveLength(9);
  });

  it("shows a dash in every figure of a day without activity", () => {
    mount();
    expect(cells(2)).toEqual([`${date(19)} Mon`, "—", "—", "—", "—", "", "—", "—", "—"]);
  });

  it("shows a dash for a day whose usage has no rate while other days are priced", () => {
    const monday = { ...DAYS[0], value: 4, byModel: [{ model: "model-a", value: 4 }] };
    const tuesday = { ...DAYS[2], value: 0, byModel: [], topModel: null };
    const view: StatsView = {
      ...VIEW,
      unit: "cost",
      unpriced: ["model-b"],
      models: [...VIEW.models, { ...VIEW.models[0], model: "model-b" }],
      days: [tuesday, monday],
    };

    render(<DayTable view={view} params={DEFAULT_PARAMS} onParams={vi.fn()} />);

    expect(cells(1)[4]).toBe("—");
    expect(cells(2)[4]).toBe("$4.00");
    expect(screen.getByRole("img", { name: "No priced usage" })).toBeDefined();
    expect(screen.queryByRole("img", { name: "No usage" })).toBeNull();
  });

  it("narrows the dates to a clicked day", () => {
    const onParams = mount();
    fireEvent.click(screen.getByRole("button", { name: date(18) }));
    expect(onParams.mock.calls).toEqual([
      [{ ...DEFAULT_PARAMS, from: "2026-11-18", to: "2026-11-18" }],
    ]);
  });

  it("reveals the days past the tenth on request", () => {
    mount();
    expect(screen.queryByRole("button", { name: date(9) })).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Show all 12 days" }));
    expect(screen.getByRole("button", { name: date(9) })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /^Show all/ })).toBeNull();
  });
});
