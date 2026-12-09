import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { formatShare, formatValue } from "@/components/statistics/format";
import { MetricStrip } from "@/components/statistics/metric-strip";
import { dayLabel } from "@/lib/statistics/labels";
import { DEFAULT_PARAMS } from "@/lib/statistics/params";
import type { StatsView } from "@/lib/statistics/view";

/// Ten days from Monday 2 November, the dates on the 5th to the 9th.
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
    coverage: { firstActive: new Date(2026, 10, 2) },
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

function mount() {
  const { container } = render(
    <MetricStrip view={view(new Date(2026, 10, 5))} params={DEFAULT_PARAMS} onParams={vi.fn()} />,
  );
  return { container };
}

afterEach(cleanup);

describe("MetricStrip", () => {
  it("has five rows on the page's date axis and no date slider of its own", () => {
    mount();
    expect(screen.queryAllByRole("slider")).toEqual([]);
    const rows = screen.getAllByRole("img").map((row) => row.getAttribute("aria-label"));
    expect(rows).toEqual([
      "Fresh tokens per day",
      "Agent time per day",
      "Plans active per day",
      "Friction per day",
      "Cache hit per day",
    ]);
    const axis = new RegExp(`^One bar per day from ${dayLabel(new Date(2026, 10, 2))} to today`);
    expect(screen.getByText(axis)).toBeTruthy();
  });

  it("runs the band of the dates through every row", () => {
    const { container } = mount();
    const bands = [...container.querySelectorAll<HTMLElement>(".st-mband")];
    expect(bands).toHaveLength(5);
    expect(new Set(bands.map((band) => `${band.style.left} ${band.style.right}`))).toEqual(
      new Set(["30% 20%"]),
    );
    const row = screen.getByRole("img", { name: "Friction per day" });
    const out = [...row.querySelectorAll(".st-day")].map((day) => day.hasAttribute("data-out"));
    expect(out).toEqual([true, true, true, false, false, false, false, false, true, true]);
  });

  it("formats each figure and daily peak for its kind", () => {
    mount();
    for (const text of [formatValue("tokens", 12000), "1h 30m", "3", formatShare(0.25)]) {
      expect(screen.getByText(text)).toBeTruthy();
    }
    expect(screen.getByText("in the dates, daily peak 1h 00m")).toBeTruthy();
    expect(screen.getByText(`in the dates, daily peak ${formatShare(0.5)}`)).toBeTruthy();
  });
});
