import { describe, expect, it } from "vitest";

import { planFlowSchema, planStatsSchema, tokenFlowSchema } from "@/api/schema";
import { sampleRecordJson } from "@/components/plan-overview/sample-record";

const usage = { input: 1, cache_write: 2, cache_read: 3, output: 4 };
const working = { main: [0, 1, 1], subagent: [0, 0, 3], codex: [0, 0, 1], agy: [0, 2, 0] };
const plan = { total: usage, rate: usage, series: [0, 5, 9], working };

describe("plan flow working series", () => {
  it("accepts the pinned shape", () => {
    expect(planFlowSchema.parse(plan).working).toEqual(working);
  });

  it("accepts older flows and bounds the active average by the run peak", () => {
    expect(planFlowSchema.parse(plan).concurrency).toBeUndefined();
    const concurrency = { peak: 12, mean_while_working: 4.25 };
    expect(planFlowSchema.parse({ ...plan, concurrency }).concurrency).toEqual(concurrency);
    for (const mean_while_working of [0, 12.1]) {
      expect(
        planFlowSchema.safeParse({ ...plan, concurrency: { peak: 12, mean_while_working } })
          .success,
      ).toBe(false);
    }
  });

  it("is required on the status frame's plan", () => {
    const { working: _omitted, ...without } = plan;

    expect(planFlowSchema.safeParse(without).success).toBe(false);
    expect(tokenFlowSchema.shape.plan).toBe(planFlowSchema);
  });

  it.each(["main", "subagent", "codex", "agy"] as const)("refuses a missing %s array", (kind) => {
    const { [kind]: _omitted, ...rest } = working;

    expect(planFlowSchema.safeParse({ ...plan, working: rest }).success).toBe(false);
  });

  it.each([
    ["a negative value", [0, -1, 1]],
    ["a fractional value", [0, 0.5, 1]],
  ])("refuses %s", (_name, bad) => {
    expect(planFlowSchema.safeParse({ ...plan, working: { ...working, main: bad } }).success).toBe(
      false,
    );
  });

  it("keeps the agy column as its own series", () => {
    expect(planFlowSchema.parse(plan).working.agy).toEqual([0, 2, 0]);
  });

  it("refuses an unknown kind", () => {
    expect(
      planFlowSchema.safeParse({ ...plan, working: { ...working, reviewer: [0, 0, 0] } }).success,
    ).toBe(false);
  });
});

describe("plan stats archived working series", () => {
  const archive = { start: 1764930000, bucket_secs: 30, ...working };

  it("parses a record with the archive and one without", () => {
    expect(planStatsSchema.parse({ ...sampleRecordJson, working: archive }).working).toEqual(
      archive,
    );
    expect(planStatsSchema.safeParse(sampleRecordJson).success).toBe(true);
  });

  it("is strict about its keys and values", () => {
    const parse = (value: unknown) =>
      planStatsSchema.safeParse({ ...sampleRecordJson, working: value }).success;

    expect(parse({ ...archive, extra: [1] })).toBe(false);
    expect(parse({ ...archive, codex: undefined })).toBe(false);
    expect(parse({ ...archive, agy: undefined })).toBe(false);
    expect(parse({ ...archive, subagent: [1.5] })).toBe(false);
    expect(parse({ ...archive, main: [-1] })).toBe(false);
    expect(parse({ ...archive, start: 1.5 })).toBe(false);
  });
});
