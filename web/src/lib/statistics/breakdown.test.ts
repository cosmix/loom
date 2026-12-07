import { afterEach, describe, expect, it } from "vitest";

import { resetModelColors } from "@/lib/model-color";
import { at, hour, model, plan, stage, stats, usage, viewOf } from "@/lib/statistics/test-data";

const data = stats([
  plan(
    "a",
    [
      stage([hour(at(17, 10), 60)], usage(100), "zeta-custom"),
      stage([hour(at(17, 11), 60)], usage(100), "knowledge-distill"),
      stage([hour(at(17, 12), 60)], usage(100), "standard"),
    ],
    [model("opus", usage(300, 0, 100)), model("sonnet", usage(100))],
  ),
  plan(
    "b",
    [stage([hour(at(18, 10), 60)], usage(100), "alpha-custom")],
    [model("terra", usage(600), "codex")],
  ),
]);

afterEach(() => resetModelColors());

describe("models", () => {
  it("ranks by value and gives shares of the selection", () => {
    const rows = viewOf(data).models;

    expect(rows.map((row) => [row.model, row.value, row.share])).toEqual([
      ["terra", 600, 0.6],
      ["opus", 300, 0.3],
      ["sonnet", 100, 0.1],
    ]);
    expect(rows[1].cacheHit).toBeCloseTo(0.25);
  });

  it("keeps a model's colour when a filter removes the others", () => {
    const colour = viewOf(data).models.find((row) => row.model === "sonnet")?.color;
    resetModelColors();
    const filtered = viewOf(data, { hours: [10], weekdays: [1], lane: "claude" });

    expect(colour).toBeTruthy();
    expect(filtered.models.find((row) => row.model === "sonnet")?.color).toBe(colour);
  });

  it("names an unpriced model once and leaves it out of the cost totals", () => {
    const card = { opus: { input: 10, cache_write: 0, cache_read: 0, output: 0 } };

    const result = viewOf(data, { unit: "cost" }, card);

    expect(result.unpriced).toEqual(["sonnet", "terra"]);
    expect(result.models.map((row) => [row.model, row.share])).toEqual([
      ["opus", 1],
      ["sonnet", 0],
      ["terra", 0],
    ]);
    expect(result.days.flatMap((day) => day.byModel.map((part) => part.model))).toEqual(["opus"]);
    expect(result.kpis.value.current).toBeCloseTo(0.003);
    expect(result.plans.map((row) => [row.id, row.value])).toEqual([
      ["b", null],
      ["a", 0.003],
    ]);
  });
});

describe("phases and plans", () => {
  it("lists the stage types in their order, then the others alphabetically", () => {
    expect(viewOf(data).phases.map((row) => row.stageType)).toEqual([
      "standard",
      "knowledge-distill",
      "alpha-custom",
      "zeta-custom",
    ]);
  });

  it("states how much of each plan the selection holds", () => {
    const [row] = viewOf(data, { hours: [11] }).plans;

    expect(row).toMatchObject({ id: "a", activeHours: 1, agentSecs: 60, parallel: 60 / 3600 });
    expect(row.share).toBeCloseTo(1 / 3);
    expect(row.value).toBeCloseTo(400 / 3);
  });
});
