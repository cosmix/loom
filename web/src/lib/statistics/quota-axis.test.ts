import { describe, expect, it } from "vitest";

import { domain, nearestIndex, share, ticks } from "@/lib/statistics/quota-axis";

/// A window of `days` days ending on 30 November 2026.
function window(days: number) {
  const to = new Date(2026, 10, 30);
  const from = new Date(2026, 10, 30 - days + 1);
  return { from, to, days, preset: null };
}

describe("quota axis", () => {
  it("spans the first day's start to the last day's end", () => {
    const [start, end] = domain(window(7));

    expect(end - start).toBe(7 * 86_400);
  });

  it("ticks a week once a day and a month once a week", () => {
    expect(ticks(window(7))).toHaveLength(7);
    const month = ticks(window(30));
    expect(month).toHaveLength(5);
    expect(month[1].at - month[0].at).toBe(7 * 86_400);
  });

  it("never draws more than seven labels, from a week to ten years", () => {
    for (const days of [7, 8, 14, 15, 30, 60, 90, 99, 180, 365, 730, 3660]) {
      expect(ticks(window(days)).length).toBeLessThanOrEqual(7);
      expect(ticks(window(days)).length).toBeGreaterThan(1);
    }
  });

  it("ticks a year at month starts and names the year once", () => {
    const labels = ticks(window(365)).map((tick) => tick.label);

    expect(labels[0]).toMatch(/\d{4}/);
    expect(labels.slice(1).filter((label) => /\d{4}/.test(label)).length).toBeLessThanOrEqual(1);
    for (const tick of ticks(window(365))) {
      expect(new Date(tick.at * 1000).getDate()).toBe(1);
    }
  });

  it("keeps every tick inside the plot", () => {
    for (const days of [7, 30, 365]) {
      for (const tick of ticks(window(days))) {
        const fraction = share(tick.at, domain(window(days)));
        expect(fraction).toBeGreaterThanOrEqual(0);
        expect(fraction).toBeLessThan(1);
      }
    }
  });

  it("finds the reading nearest a place along the plot", () => {
    const span: [number, number] = [0, 100];
    const points = [{ at: 10 }, { at: 40 }, { at: 90 }];

    expect(nearestIndex(points, 0, span)).toBe(0);
    expect(nearestIndex(points, 0.6, span)).toBe(1);
    expect(nearestIndex(points, 0.7, span)).toBe(2);
  });
});
