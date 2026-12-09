import { describe, expect, it } from "vitest";

import { planShape } from "@/lib/statistics/shape";
import { flatten } from "@/lib/statistics/slices";
import { at, hour, model, plan, stage, stats, usage } from "@/lib/statistics/test-data";

// "short": 1 hour, 1 stage. "long": 2 hours, 2 stages side by side. "gapped": 3 hours
// with a gap, 1 stage.
const data = stats([
  plan("short", [stage([hour(at(2, 9), 600)])]),
  plan("long", [
    stage([hour(at(3, 9), 3600), hour(at(3, 10), 3600)]),
    stage([hour(at(3, 9), 1800)]),
  ]),
  plan("gapped", [stage([hour(at(4, 8), 1800), hour(at(4, 10), 900)])]),
]);
const flat = flatten(data);

describe("planShape", () => {
  it("returns no rows and zeros for no plans", () => {
    expect(planShape(flat, [])).toEqual({
      rows: [],
      median: { stages: 0, wallSecs: 0, executionSecs: 0, gain: 0, freshPerStage: 0 },
      max: { stages: 0, wallSecs: 0, gain: 0 },
    });
  });

  it("shapes one plan, whose medians and maxima are its own values", () => {
    const shape = planShape(flat, [1]);

    expect(shape.rows).toEqual([
      {
        plan: 1,
        name: "Plan long",
        stages: 2,
        wallSecs: 7200,
        executionSecs: 9000,
        gain: 1.25,
        agentSecsPerStage: 4500,
        freshPerStage: 50,
      },
    ]);
    expect(shape.median).toEqual({
      stages: 2,
      wallSecs: 7200,
      executionSecs: 9000,
      gain: 1.25,
      freshPerStage: 50,
    });
    expect(shape.max).toEqual({ stages: 2, wallSecs: 7200, gain: 1.25 });
  });

  it("orders three plans by wall time and takes their medians and maxima", () => {
    const shape = planShape(flat, [0, 1, 2]);

    expect(shape.rows.map((row) => row.plan)).toEqual([2, 1, 0]);
    expect(shape.rows[0]).toMatchObject({
      name: "Plan gapped",
      wallSecs: 10800,
      agentSecsPerStage: 2700,
      freshPerStage: 100,
    });
    expect(shape.rows.map((row) => row.freshPerStage)).toEqual([100, 50, 100]);
    expect(shape.median.freshPerStage).toBe(100);
    expect(shape.median.stages).toBe(1);
    expect(shape.median.wallSecs).toBe(7200);
    expect(shape.median.executionSecs).toBe(2700);
    expect(shape.median.gain).toBeCloseTo(0.25);
    expect(shape.max).toEqual({ stages: 2, wallSecs: 10800, gain: 1.25 });
  });

  it("breaks wall time ties by plan index", () => {
    const tied = flatten(
      stats([plan("a", [stage([hour(at(2, 9), 600)])]), plan("b", [stage([hour(at(2, 9), 600)])])]),
    );

    expect(planShape(tied, [1, 0]).rows.map((row) => row.plan)).toEqual([0, 1]);
  });

  it("takes the mean of the two middle values for an even count", () => {
    const shape = planShape(flat, [0, 1]);

    expect(shape.median.stages).toBe(1.5);
    expect(shape.median.wallSecs).toBe(5400);
    expect(shape.median.executionSecs).toBe(4800);
    expect(shape.median.gain).toBeCloseTo((1.25 + 1 / 6) / 2);
    expect(shape.median.freshPerStage).toBe(75);
  });

  it("reads gain as 0 when wall time is 0", () => {
    const still = flatten(
      stats([{ ...plan("still", [stage([hour(at(5, 9), 600)])]), wall_secs: 0 }]),
    );

    expect(planShape(still, [0]).rows[0].gain).toBe(0);
  });

  it("reads agent seconds per stage as 0 with no stage", () => {
    const bare = flatten(stats([{ ...plan("bare", [stage([hour(at(6, 9), 600)])]), stages: [] }]));

    expect(planShape(bare, [0]).rows[0]).toMatchObject({
      stages: 0,
      agentSecsPerStage: 0,
      freshPerStage: 0,
    });
  });

  it("sums fresh tokens over every model and lane of the plan", () => {
    const mixed = flatten(
      stats([
        plan(
          "mixed",
          [stage([hour(at(7, 9), 600)]), stage([hour(at(7, 9), 600)])],
          [model("a", usage(100, 20, 500, 30)), model("b", usage(40), "codex")],
        ),
      ]),
    );

    expect(planShape(mixed, [0]).rows[0].freshPerStage).toBe(95);
  });
});
