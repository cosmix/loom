import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { formatShare, formatValue } from "@/components/statistics/format";
import { dayLabel } from "@/lib/statistics/labels";
import { MetricStrip } from "@/components/statistics/metric-strip";
import { DEFAULT_PARAMS } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

const DAYS = Array.from({ length: 10 }, (_, index) => ({
  date: `2026-11-${String(index + 2).padStart(2, "0")}`,
  weekday: index % 7,
  value: index,
  inWindow: index >= 3 && index <= 7,
}));

const series = (key: string, label: string, selected: number, max: number) => ({
  key,
  label,
  selected,
  max,
  values: DAYS.map(() => max),
});

function view(from: Date): StatsView {
  return {
    unit: "tokens",
    window: { from, to: new Date(2026, 10, 9), days: 5, preset: null },
    calendar: { max: 9, days: DAYS },
    series: [
      series("value", "Fresh tokens", 12000, 4000),
      series("agent", "Agent time", 5400, 3600),
      series("plans", "Plans active", 3, 2),
      series("friction", "Friction", 0.25, 0.5),
      series("cacheHit", "Cache hit", 0.9, 1),
    ],
  } as unknown as StatsView;
}

function mount(from = new Date(2026, 10, 5)) {
  const onParams = vi.fn();
  render(<MetricStrip view={view(from)} params={DEFAULT_PARAMS} onParams={onParams} />);
  const handles = (name: "First" | "Last") =>
    screen.getAllByRole("slider", { name: new RegExp(`^${name} day`) }) as HTMLInputElement[];
  return { onParams, handles };
}

afterEach(cleanup);

describe("MetricStrip", () => {
  it("draws five rows whose sliders show the same two positions", () => {
    const { handles } = mount();
    expect(handles("First").map((handle) => handle.value)).toEqual(["3", "3", "3", "3", "3"]);
    expect(handles("Last").map((handle) => handle.value)).toEqual(["7", "7", "7", "7", "7"]);
    expect(handles("First")[1].getAttribute("aria-label")).toBe("First day, on agent time");
    expect(handles("First")[0].getAttribute("aria-valuetext")).toBe(
      `Thu ${dayLabel(new Date(2026, 10, 5))}`,
    );
    expect(screen.getByRole("img", { name: "Friction per day" })).toBeTruthy();
  });

  it("formats each figure and daily peak for its kind", () => {
    mount();
    for (const text of [formatValue("tokens", 12000), "1h 30m", "3", formatShare(0.25)]) {
      expect(screen.getByText(text)).toBeTruthy();
    }
    expect(screen.getByText("in the dates · daily peak 1h 00m")).toBeTruthy();
    expect(screen.getByText(`in the dates · daily peak ${formatShare(0.5)}`)).toBeTruthy();
  });

  it("sets the first date from the third row once, keeping the last", () => {
    const { onParams, handles } = mount();
    fireEvent.change(handles("First")[2], { target: { value: "5" } });
    expect(onParams.mock.calls).toEqual([
      [{ ...DEFAULT_PARAMS, from: "2026-11-07", to: "2026-11-09" }],
    ]);
  });

  it("keeps a first date older than the calendar when only the last handle moves", () => {
    const { onParams, handles } = mount(new Date(2025, 0, 1));
    fireEvent.change(handles("Last")[0], { target: { value: "9" } });
    expect(onParams).toHaveBeenLastCalledWith({
      ...DEFAULT_PARAMS,
      from: "2025-01-01",
      to: "2026-11-11",
    });
  });
});
