import { describe, expect, it } from "vitest";

import { flatten, UNLABELLED } from "@/lib/statistics/slices";
import { at, hour, model, plan, stage, stats } from "@/lib/statistics/test-data";

const data = stats(
  [
    plan(
      "a",
      [stage([hour(at(3, 23), 600, { waiting: 60 }), hour(at(4, 0), 300)])],
      [model("zulu"), model("alpha")],
      null,
    ),
  ],
  {
    upkeep: [
      {
        project: "alpha",
        at: at(3, 1),
        trigger: "button",
        model: "mike",
        tokens: { input: 1, cache_write: 0, cache_read: 0, output: 0 },
      },
    ],
  },
);

describe("flatten", () => {
  it("places each hour on its local day, weekday and hour", () => {
    const places = flatten(data).slices.map((s) => [s.weekday, s.hour, s.agent]);

    expect(places).toEqual([
      [1, 23, 600],
      [2, 0, 300],
    ]);
  });

  it("labels a plan without a project and sorts every model id of the payload", () => {
    const flat = flatten(data);

    expect(flat.plans[0].project).toBe(UNLABELLED);
    expect(flat.plans[0].agentSecs).toBe(900);
    expect(flat.plans[0]).toMatchObject({ wallSecs: 7200, executionSecs: 900, stages: 1 });
    expect(flat.modelIds).toEqual(["alpha", "mike", "zulu"]);
    expect(flat.firstActive).toEqual(new Date(2026, 10, 3, 23));
  });

  it("builds a payload's slices once", () => {
    expect(flatten(data)).toBe(flatten(data));
  });
});
