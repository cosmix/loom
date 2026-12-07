import { describe, expect, it } from "vitest";

import { at, hour, plan, stage, stats, viewOf } from "@/lib/statistics/test-data";

const data = stats([
  plan("a", [stage([hour(at(17, 10), 1800, { adjudication: 600, retry: 600, waiting: 900 })])]),
  plan("b", [stage([hour(at(17, 10), 3600), hour(at(18, 10), 0, { waiting: 3600 })])]),
]);

describe("totals", () => {
  const { kpis } = viewOf(data);

  it("counts waiting as no agent time and no active hour", () => {
    expect(kpis.agentSecs.current).toBe(6600);
    expect(kpis.activeHours).toBe(1);
    expect(kpis.parallel).toBeCloseTo(6600 / 3600);
  });

  it("reads friction as adjudication and retry over agent time", () => {
    expect(kpis.friction.current).toBeCloseTo(1200 / 6600);
  });

  it("returns zeros, never NaN, for a selection that holds nothing", () => {
    const empty = viewOf(data, { hours: [3] });

    expect(empty.kpis.parallel).toBe(0);
    expect(empty.kpis.perHour.current).toBe(0);
    expect(empty.kpis.cacheHit.current).toBe(0);
    expect(empty.kpis.friction.current).toBe(0);
    expect(empty.findings).toEqual([]);
    expect(empty.heat.peak).toBeNull();
  });
});
