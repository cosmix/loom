import { describe, expect, it } from "vitest";

import type { PlanModelStats } from "@/api/schema";
import { at, hour, model, plan, stage, stats, usage, viewOf } from "@/lib/statistics/test-data";

function using(
  id: string,
  effort: string | null,
  tokens = usage(100),
  agents = 1,
  lane: "claude" | "codex" = "claude",
): PlanModelStats {
  return { ...model(id, tokens, lane), effort, agents };
}

// Tuesday 17 and Saturday 14 November, one hour each with equal weight.
const week = [stage([hour(at(14, 22), 1800), hour(at(17, 10), 1800)])];

describe("effort rows", () => {
  it("is empty without a selection", () => {
    expect(viewOf(stats([])).effort).toEqual({ rows: [], byEffort: [] });
  });

  it("ranks rows by value, then model, then effort", () => {
    const data = stats([
      plan("a", week, [
        using("b", "low"),
        using("b", "high"),
        using("a", "medium"),
        using("c", null, usage(300)),
      ]),
    ]);
    const { rows } = viewOf(data).effort;

    expect(rows.map((row) => [row.model, row.effort])).toEqual([
      ["c", null],
      ["a", "medium"],
      ["b", "high"],
      ["b", "low"],
    ]);
    expect(rows.reduce((sum, row) => sum + row.share, 0)).toBeCloseTo(1);
  });

  it("scales tokens by the selected share but counts a plan's agents whole", () => {
    const data = stats([plan("a", week, [using("m", "high", usage(400), 2)])]);
    const [row] = viewOf(data, { weekdays: [0, 1, 2, 3, 4] }).effort.rows;

    expect(row).toMatchObject({ model: "m", effort: "high", agents: 2, share: 1 });
    expect(row.fresh).toBeCloseTo(200);
    expect(row.value).toBeCloseTo(200);
  });

  it("adds the agents of every plan that ran a model", () => {
    const data = stats([
      plan("a", week, [using("m", "high", usage(100), 2)]),
      plan("b", week, [using("m", "high", usage(100), 3)]),
    ]);
    const { rows } = viewOf(data).effort;

    expect(rows).toHaveLength(1);
    expect(rows[0]).toMatchObject({ agents: 5, fresh: 200 });
  });

  it("measures fresh tokens apart from value and cache hit", () => {
    const data = stats([plan("a", week, [using("m", "high", usage(100, 50, 300, 25))])]);
    const [row] = viewOf(data, { unit: "weighted" }).effort.rows;

    expect(row.fresh).toBe(175);
    expect(row.value).not.toBe(175);
    expect(row.cacheHit).toBeCloseTo(300 / 450);
  });

  it("keeps an unpriced model at 0 value and gives the rest the whole share", () => {
    const rates = { priced: { input: 1, cache_write: 1, cache_read: 1, output: 1 } };
    const data = stats([
      plan("a", week, [using("priced", "high"), using("unrated", "high", usage(500))]),
    ]);
    const view = viewOf(data, { unit: "cost" }, rates);
    const unpriced = view.effort.rows.find((row) => row.model === "unrated");

    expect(view.unpriced).toEqual(["unrated"]);
    expect(unpriced).toMatchObject({ value: 0, share: 0, fresh: 500, agents: 1 });
    expect(view.effort.rows.find((row) => row.model === "priced")?.share).toBe(1);
  });

  it("follows the lane filter", () => {
    const data = stats([
      plan("a", week, [using("c", "high"), using("x", "high", usage(100), 4, "codex")]),
    ]);
    const { rows } = viewOf(data, { lane: "codex" }).effort;

    expect(rows.map((row) => [row.model, row.lane, row.agents])).toEqual([["x", "codex", 4]]);
  });
});

describe("effort totals", () => {
  it("orders levels xhigh, high, medium, low, others alphabetically, none last", () => {
    const efforts = [null, "max", "low", "ultra", "medium", "high", "xhigh"];
    const data = stats([
      plan(
        "a",
        week,
        efforts.map((effort, i) => using(`m${i}`, effort)),
      ),
    ]);
    const { byEffort } = viewOf(data).effort;

    expect(byEffort.map((total) => total.effort)).toEqual([
      "xhigh",
      "high",
      "medium",
      "low",
      "max",
      "ultra",
      null,
    ]);
  });

  it("sums agents, fresh tokens and value per level; shares add up to 1", () => {
    const data = stats([
      plan("a", week, [
        using("a", "high", usage(300), 2),
        using("b", "high", usage(100), 1),
        using("c", "low", usage(100), 5),
      ]),
    ]);
    const { byEffort } = viewOf(data).effort;

    expect(byEffort).toEqual([
      { effort: "high", agents: 3, fresh: 400, value: 400, share: 0.8 },
      { effort: "low", agents: 5, fresh: 100, value: 100, share: 0.2 },
    ]);
  });
});
