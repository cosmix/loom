import { describe, expect, it } from "vitest";

import { at, hour, plan, stage, stats, viewOf } from "@/lib/statistics/test-data";

// Monday 16 November 23:00, Sunday 15 November 00:00, and a day before the window.
const data = stats([
  plan("monday", [stage([hour(at(16, 23), 1000, { waiting: 500 })])]),
  plan("sunday", [stage([hour(at(15, 0), 3000)])]),
  plan("earlier", [stage([hour(at(2, 5), 3600)])]),
]);

describe("heat", () => {
  const result = viewOf(data, { range: 7, weekdays: [0], hours: [23] });

  it("holds agent seconds on the local weekday and hour, whatever the clock selection", () => {
    expect(result.heat.cells[0][23]).toBe(1000);
    expect(result.heat.cells[6][0]).toBe(3000);
    expect(result.heat.cells[0][5]).toBe(0);
    expect(result.heat.max).toBe(3000);
  });

  it("names the busiest selected cell as the peak", () => {
    expect(result.heat.peak).toEqual({ day: 0, hour: 23 });
    expect(viewOf(data, { range: 7 }).heat.peak).toEqual({ day: 6, hour: 0 });
  });
});
