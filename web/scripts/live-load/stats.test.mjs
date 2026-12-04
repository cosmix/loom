import { describe, expect, it } from "vitest";
import { percentile, verdict } from "./stats.mjs";

describe("live load statistics", () => {
  it("uses the nearest rank without changing the input order", () => {
    const samples = Object.freeze([20, 2, 100, 4]);
    expect(percentile(samples, 51)).toBe(20);
    expect(percentile(samples, 0)).toBe(2);
    expect(percentile(samples, 100)).toBe(100);
    expect(samples).toEqual([20, 2, 100, 4]);
  });

  it("passes at the threshold and fails with no measurements", () => {
    expect(verdict({ samples: [200], threshold_ms: 200 })).toEqual({ p95: 200, pass: true });
    expect(verdict({ samples: [], threshold_ms: 200 })).toEqual({ p95: Number.NaN, pass: false });
  });
});
