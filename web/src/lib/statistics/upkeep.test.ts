import { describe, expect, it } from "vitest";

import { at, stats, usage, viewOf } from "@/lib/statistics/test-data";

const row = (project: string, day: number, trigger: string, input: number) => ({
  project,
  at: at(day, 10),
  trigger,
  model: null,
  tokens: usage(input, 0, 9999, 1),
});

const data = stats([], {
  upkeep: [
    row("alpha", 17, "background", 10),
    row("alpha", 18, "button", 20),
    row("beta", 17, "refinement", 100),
    row("beta", 17, "unheard-of", 500),
    row("alpha", 1, "background", 700),
  ],
});

describe("upkeep", () => {
  it("sums fresh tokens per project and named trigger in the window", () => {
    expect(viewOf(data, { range: 7 }).upkeep).toEqual([
      {
        project: "beta",
        byTrigger: { background: 0, button: 0, refinement: 101 },
        total: 101,
      },
      { project: "alpha", byTrigger: { background: 11, button: 21, refinement: 0 }, total: 32 },
    ]);
  });

  it("follows the weekday and project selection", () => {
    const rows = viewOf(data, { range: 7, weekdays: [2], projects: ["alpha"] }).upkeep;

    expect(rows.map((r) => [r.project, r.total])).toEqual([["alpha", 21]]);
  });
});
