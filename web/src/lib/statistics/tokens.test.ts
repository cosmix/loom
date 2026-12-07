import { describe, expect, it } from "vitest";

import { at, hour, model, plan, stage, stats, usage, viewOf } from "@/lib/statistics/test-data";
import { hourShares, measurePlan } from "@/lib/statistics/tokens";

const nine = at(3, 9);
const ten = at(3, 10);

describe("hourShares", () => {
  it("splits a stage by executing seconds, ignoring its other phases", () => {
    const stages = [stage([hour(nine, 600), hour(ten, 1800, { adjudication: 1800 })])];

    expect(hourShares(stages)).toEqual([[0.25, 0.75]]);
  });

  it("falls back to all phases for a stage that never executed", () => {
    const stages = [stage([hour(nine, 0, { contract: 100 }), hour(ten, 0, { waiting: 300 })])];

    expect(hourShares(stages)).toEqual([[0.25, 0.75]]);
  });

  it("weighs each stage by its tokens", () => {
    const stages = [stage([hour(nine, 60)], usage(300)), stage([hour(ten, 6000)], usage(100))];

    expect(hourShares(stages)).toEqual([[0.75], [0.25]]);
  });

  it("splits a plan without stage tokens by agent time", () => {
    const stages = [stage([hour(nine, 100, { waiting: 900 }), hour(ten, 300)], usage(0))];

    expect(hourShares(stages)).toEqual([[0.25, 0.75]]);
  });

  it("gives every hour of a stage without seconds the same weight", () => {
    expect(hourShares([stage([hour(nine, 0), hour(ten, 0)], usage(0))])).toEqual([[0.5, 0.5]]);
  });
});

describe("tokens in a selection", () => {
  const data = stats([
    plan(
      "three",
      [stage([hour(at(3, 9), 100), hour(at(3, 10), 100), hour(at(3, 11), 100)], usage(7))],
      [model("claude-sonnet-5-5", usage(1000, 2000, 3000, 4000))],
    ),
  ]);

  it("returns the plan's exact totals when the selection covers it", () => {
    const result = viewOf(data);

    expect(result.kpis.value.current).toBe(7000);
    expect(result.kinds).toEqual(usage(1000, 2000, 3000, 4000));
  });

  it("takes the selected hours' share of each kind", () => {
    const result = viewOf(data, { hours: [10] });

    expect(result.kinds.cache_read).toBeCloseTo(1000);
    expect(result.kpis.value.current).toBeCloseTo(7000 / 3);
  });
});

describe("measurePlan", () => {
  const models = [model("priced"), model("unpriced"), model("other", usage(50), "codex")];
  const card = { priced: { input: 1, cache_write: 1, cache_read: 1, output: 1 } };

  it("keeps an unpriced model out of the value without pricing it at zero", () => {
    const measure = measurePlan(models, "claude", "cost", card);

    expect(measure.models.map((use) => use.value)).toEqual([0.0001, null]);
    expect(measure.value).toBeCloseTo(0.0001);
    expect(measure.priced).toBe(true);
    expect(measurePlan(models, "codex", "cost", card).priced).toBe(false);
  });

  it("weighs the kinds in the weighted measure", () => {
    const one = [model("m", usage(10, 10, 10, 10))];

    expect(measurePlan(one, "all", "weighted", {}).value).toBeCloseTo(73.5);
    expect(measurePlan(one, "all", "tokens", {}).value).toBe(30);
  });
});
