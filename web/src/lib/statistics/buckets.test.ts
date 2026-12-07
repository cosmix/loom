import { describe, expect, it } from "vitest";

import { dayKey } from "@/lib/statistics/params";
import { at, hour, model, plan, stage, stats, usage, viewOf } from "@/lib/statistics/test-data";

// Sunday 1 November at 23:00 and Monday 2 November at 00:00: one hour apart, on
// two days, in two weeks. 31 October at 23:00 is in another month.
const data = stats([
  plan(
    "edges",
    [stage([hour(at(31, 23, 9), 100), hour(at(1, 23), 100), hour(at(2, 0), 200)])],
    [model("m", usage(400))],
  ),
]);

function buckets(bucket: "day" | "week" | "month") {
  const result = viewOf(data, { from: "2026-10-31", to: "2026-11-09", bucket });
  return result.buckets.map((b) => [dayKey(b.start), dayKey(b.end), b.total, b.plans]);
}

describe("buckets", () => {
  it("cuts days at local midnight and keeps the empty ones", () => {
    const days = buckets("day");

    expect(days).toHaveLength(10);
    expect(days.slice(0, 4)).toEqual([
      ["2026-10-31", "2026-10-31", 100, 1],
      ["2026-11-01", "2026-11-01", 100, 1],
      ["2026-11-02", "2026-11-02", 200, 1],
      ["2026-11-03", "2026-11-03", 0, 0],
    ]);
  });

  it("starts a week on Monday and counts a plan once per bucket", () => {
    expect(buckets("week")).toEqual([
      ["2026-10-31", "2026-11-01", 200, 1],
      ["2026-11-02", "2026-11-08", 200, 1],
      ["2026-11-09", "2026-11-09", 0, 0],
    ]);
  });

  it("starts a month on the first", () => {
    expect(buckets("month")).toEqual([
      ["2026-10-31", "2026-10-31", 100, 1],
      ["2026-11-01", "2026-11-09", 300, 1],
    ]);
  });

  it("stacks each bucket by model and names it", () => {
    const [first] = viewOf(data, { from: "2026-10-31", to: "2026-10-31" }).buckets;

    expect(first.byModel).toEqual([{ model: "m", value: 100 }]);
    expect(first.label).toContain("31");
  });
});
