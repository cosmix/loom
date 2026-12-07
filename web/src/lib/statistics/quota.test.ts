import { describe, expect, it } from "vitest";

import { at, stats, viewOf } from "@/lib/statistics/test-data";

type Window = "five-hour" | "seven-day";

const point = (day: number, used: number, reset = false, window: Window = "seven-day") => ({
  at: at(day, 12),
  window,
  used_percent: used,
  reset,
});

const data = stats([], {
  quota: [
    {
      provider: "claude",
      plan: "max",
      points: [
        point(1, 99),
        point(14, 40),
        point(15, 92),
        point(16, 5, true),
        point(16, 100, false, "five-hour"),
        point(17, 60),
        point(18, 10, true),
        point(19, 95),
      ],
    },
  ],
});

describe("quota", () => {
  it("takes the last reading before each of two resets and the latest one", () => {
    const [claude] = viewOf(data, { range: 7 }).quota;

    expect(claude.points.map((p) => p.usedPercent)).toEqual([40, 92, 5, 60, 10, 95]);
    expect(claude).toMatchObject({ medianPeak: 92, tightWindows: 2, latest: 95 });
  });

  it("ignores the weekday, hour and project selection", () => {
    const filtered = viewOf(data, { range: 7, weekdays: [0], hours: [1], projects: ["none"] });

    expect(filtered.quota[0].points).toHaveLength(6);
  });

  it("holds no figure for days without a reading", () => {
    const [claude] = viewOf(data, { from: "2026-11-05", to: "2026-11-06" }).quota;

    expect(claude).toMatchObject({ points: [], medianPeak: null, latest: null });
  });
});
