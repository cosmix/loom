import { describe, expect, it } from "vitest";

import { at, hour, model, plan, stage, stats, usage, viewOf } from "@/lib/statistics/test-data";

const one = (id: string, start: number, tokens: number, project = "alpha") =>
  plan(id, [stage([hour(start, 3600)])], [model("m", usage(tokens))], project);

// Tuesday 17 November at 10:00 and 22:00, Wednesday 18 at 10:00, and Tuesday
// 6 October, outside the default 30 days.
const data = stats([
  one("tue-day", at(17, 10), 100),
  one("tue-night", at(17, 22), 20),
  one("wed-day", at(18, 10), 3),
  one("old", at(6, 10, 9), 5000),
  one("beta", at(17, 10), 7, "beta"),
]);
const chosen = { weekdays: [1], hours: [10], projects: ["alpha"] };

describe("the linked views", () => {
  const result = viewOf(data, chosen);
  const dayAt = (date: string) => result.calendar.days.findIndex((day) => day.date === date);

  it("keeps the calendar to whole weeks over thirteen weeks, ending today", () => {
    const { days } = result.calendar;

    expect(days[0].weekday).toBe(0);
    expect(days[days.length - 1].date).toBe("2026-11-20");
    expect(days.length).toBeGreaterThanOrEqual(92);
    expect(days.length).toBeLessThanOrEqual(98);
  });

  it("ignores the window in the calendar and honours the other filters", () => {
    expect(result.calendar.days[dayAt("2026-10-06")]).toMatchObject({
      value: 5000,
      inWindow: false,
    });
    expect(result.calendar.days[dayAt("2026-11-17")]).toMatchObject({
      value: 100,
      inWindow: true,
    });
    expect(result.calendar.days[dayAt("2026-11-18")].value).toBe(0);
    expect(result.calendar.max).toBe(5000);
  });

  it("ignores the weekday selection in the weekday profile only", () => {
    expect(result.byWeekday.map((bar) => bar.value)).toEqual([0, 100, 3, 0, 0, 0, 0]);
    expect(result.byWeekday.map((bar) => bar.selected)).toEqual([
      false,
      true,
      false,
      false,
      false,
      false,
      false,
    ]);
  });

  it("ignores the hour selection in the hour profile only", () => {
    expect(result.byHour[10].value).toBe(100);
    expect(result.byHour[22]).toEqual({ value: 20, selected: false });
  });

  it("aligns every series with the calendar and ignores the window", () => {
    for (const series of result.series) {
      expect(series.values).toHaveLength(result.calendar.days.length);
    }
    expect(result.series[0].values[dayAt("2026-10-06")]).toBe(5000);
    expect(result.series[1].values[dayAt("2026-10-06")]).toBe(3600);
  });

  it("states each series' figure for the selection as its KPI does", () => {
    const { kpis } = result;

    expect(result.series.map((series) => [series.key, series.selected])).toEqual([
      ["value", kpis.value.current],
      ["agent", kpis.agentSecs.current],
      ["plans", kpis.plans.current],
      ["friction", kpis.friction.current],
      ["cacheHit", kpis.cacheHit.current],
    ]);
    expect(kpis.value.current).toBe(100);
  });

  it("reaches back to an older window, 53 weeks at most", () => {
    const far = viewOf(data, { from: "2024-01-01", to: "2026-11-20" });

    expect(Math.ceil(far.calendar.days.length / 7)).toBe(53);
    expect(far.calendar.days[far.calendar.days.length - 1].date).toBe("2026-11-20");
  });
});

describe("day rows", () => {
  it("lists the window's selected weekdays, newest first, with only the chosen hours", () => {
    const rows = viewOf(data, { range: 7, weekdays: [1, 2], hours: [10] }).days;

    expect(rows.map((row) => [row.date, row.plans, row.value, row.topModel])).toEqual([
      ["2026-11-18", 1, 3, "m"],
      ["2026-11-17", 2, 107, "m"],
    ]);
  });

  it("leaves the shares of an idle day empty", () => {
    const idle = viewOf(data, { range: 7 }).days[0];

    expect(idle).toMatchObject({ date: "2026-11-20", plans: 0, cacheHit: null });
    expect(idle).toMatchObject({ friction: null, topModel: null, byModel: [] });
  });
});
