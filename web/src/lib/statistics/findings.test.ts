import { describe, expect, it } from "vitest";

import { at, hour, model, plan, stage, stats, usage, viewOf } from "@/lib/statistics/test-data";

const data = stats([
  plan(
    "now",
    [stage([hour(at(17, 10), 3000, { adjudication: 600 })])],
    [model("opus", usage(300)), model("sonnet", usage(100))],
  ),
  plan("before", [stage([hour(at(10, 10), 3600)])]),
]);

describe("findings", () => {
  it("compares friction, names the top model and the busiest hour", () => {
    const { findings } = viewOf(data, { range: 7 });

    expect(findings).toEqual([
      {
        tag: "Friction",
        lead: "16.7% of agent time went to adjudication and retry,",
        rest: "up 16.7 points on the 7 days before.",
      },
      { tag: "Spend", lead: "opus carries 75%", rest: "of fresh tokens in this selection." },
      {
        tag: "Rhythm",
        lead: "Busiest hour is Tue 10:00,",
        rest: "and agents ran 1.0 wide across 1 active hour.",
      },
    ]);
  });

  it("states the friction total when there is nothing to compare with", () => {
    const [friction] = viewOf(data, { range: 7, compare: false }).findings;

    expect(friction.rest).toBe("10m in total.");
  });

  it("leaves out a finding whose figure is zero", () => {
    const calm = viewOf(data, { from: "2026-11-10", to: "2026-11-10" });

    expect(calm.findings.map((found) => found.tag)).toEqual(["Spend", "Rhythm"]);
  });
});
