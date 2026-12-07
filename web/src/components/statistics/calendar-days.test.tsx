import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { CalendarDays, keyLabel, windowText } from "@/components/statistics/calendar-days";
import { formatValue } from "@/components/statistics/format";
import { dayLabel } from "@/lib/statistics/labels";
import type { StatsView } from "@/lib/statistics/view";

const WINDOW: StatsView["window"] = {
  from: new Date(2026, 10, 3),
  to: new Date(2026, 10, 4),
  days: 2,
  preset: null,
};
const CALENDAR: StatsView["calendar"] = {
  max: 1000,
  days: [
    { date: "2026-11-02", weekday: 0, value: 0, inWindow: false },
    { date: "2026-11-03", weekday: 1, value: 1000, inWindow: true },
    { date: "2026-11-04", weekday: 2, value: 200, inWindow: true },
  ],
};

function mount() {
  const weekdays = [true, true, false, true, true, true, true];
  render(
    <CalendarDays
      calendar={CALENDAR}
      window={WINDOW}
      weekdays={weekdays}
      format={(value) => formatValue("tokens", value)}
    />,
  );
}

afterEach(cleanup);

describe("CalendarDays", () => {
  it("names the grid with the selected dates and holds no control", () => {
    mount();
    const grid = screen.getByRole("img");
    expect(grid.getAttribute("aria-label")).toBe(
      `Activity per day; selected dates ${dayLabel(WINDOW.from)} – ${dayLabel(WINDOW.to)} · 2 days`,
    );
    expect(screen.queryAllByRole("button")).toEqual([]);
  });

  it("steps each day's fill by its share of the largest day", () => {
    mount();
    const cells = Array.from(screen.getByRole("img").children);
    expect(cells.map((cell) => cell.getAttribute("data-level"))).toEqual(["0", "4", "1"]);
    expect(cells.map((cell) => cell.getAttribute("title")?.split(" · ")[0])).toEqual([
      `Mon ${dayLabel(new Date(2026, 10, 2))}`,
      `Tue ${dayLabel(new Date(2026, 10, 3))}`,
      `Wed ${dayLabel(new Date(2026, 10, 4))}`,
    ]);
  });

  it("outlines a day in the window unless its weekday is left out", () => {
    mount();
    const cells = Array.from(screen.getByRole("img").children);
    expect(cells.map((cell) => cell.className)).toEqual([
      "st-cd",
      "st-cd st-cd-in",
      "st-cd st-cd-left",
    ]);
  });
});

describe("date text", () => {
  it("names a calendar day by its own date, whatever the time zone", () => {
    expect(keyLabel("2026-01-09")).toBe(dayLabel(new Date(2026, 0, 9)));
  });

  it("adds the years when the window crosses one, and counts a single day", () => {
    const from = new Date(2025, 11, 31);
    const to = new Date(2026, 0, 1);
    const text = windowText({ from, to, days: 2, preset: null });
    expect(text).toContain("2025");
    expect(text).toContain("2026");
    expect(text).toContain("· 2 days");
    expect(windowText({ from: to, to, days: 1, preset: null })).toBe(`${dayLabel(to)} · 1 day`);
  });
});
