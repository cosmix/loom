import { describe, expect, it } from "vitest";

import { stepSecsFor } from "@/lib/statistics/step";

describe("stepSecsFor", () => {
  it.each([
    [1, 900],
    [3, 3600],
    [7, 3600],
    [8, 10800],
    [22, 10800],
    [23, 21600],
    [45, 21600],
    [46, 86400],
    [1000, 86400],
  ])("takes the round step for a window of %i days", (days, secs) => {
    expect(stepSecsFor(days)).toBe(secs);
  });

  it("keeps a window of up to 180 days within 180 steps", () => {
    for (let days = 1; days <= 180; days += 1) {
      expect((days * 86400) / stepSecsFor(days)).toBeLessThanOrEqual(180);
    }
  });

  it("falls back to the shortest step for an empty window", () => {
    expect(stepSecsFor(0)).toBe(300);
  });
});
