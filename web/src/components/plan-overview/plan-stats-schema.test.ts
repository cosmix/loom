import { describe, expect, it } from "vitest";

import fixtureJson from "@/api/fixtures/snapshot.json";
import { planStatsSchema, snapshotSchema } from "@/api/schema";

import { sampleRecordJson } from "./sample-record";

const withRecord = (record: unknown) => ({
  ...fixtureJson,
  status: { ...fixtureJson.status, plan_stats: record },
});

describe("plan stats schema", () => {
  it("parses a populated record, nulls and open spans included", () => {
    const record = snapshotSchema.parse(withRecord(sampleRecordJson)).status.plan_stats;

    expect(record?.stages.map((stage) => stage.status)).toEqual([
      "completed",
      "skipped",
      "completed",
    ]);
    expect(record?.stages[1]?.started_at).toBeNull();
    expect(record?.stages[2]?.phases.at(-1)?.ended_at).toBeNull();
    expect(record?.models[0]?.lane).toBe("codex");
  });

  it("tolerates absent nullable fields and a status without plan_stats", () => {
    const sparse = structuredClone(sampleRecordJson) as Record<string, unknown>;
    const stage = { ...(sparse.stages as Array<Record<string, unknown>>)[1] };
    delete stage.started_at;
    delete stage.model;
    sparse.stages = [stage];

    expect(planStatsSchema.safeParse(sparse).success).toBe(true);
    expect(snapshotSchema.parse(fixtureJson).status.plan_stats).toBeUndefined();
  });

  it("pins schema_version to 2 and rejects unknown keys", () => {
    expect(planStatsSchema.safeParse({ ...sampleRecordJson, schema_version: 1 }).success).toBe(
      false,
    );
    expect(planStatsSchema.safeParse(sampleRecordJson).success).toBe(true);
    expect(planStatsSchema.safeParse({ ...sampleRecordJson, extra: 1 }).success).toBe(false);
    const phase = { phase: "waiting", started_at: "2026-11-21T09:00:00Z", extra: 1 };
    const stage = { ...sampleRecordJson.stages[0], phases: [phase] };
    expect(planStatsSchema.safeParse({ ...sampleRecordJson, stages: [stage] }).success).toBe(false);
    const model = { ...sampleRecordJson.models[0], lane: "other" };
    expect(planStatsSchema.safeParse({ ...sampleRecordJson, models: [model] }).success).toBe(false);
  });

  it("parses a stage's gates and rejects an unknown key or a negative figure in them", () => {
    const gates = sampleRecordJson.stages[0]!.gates!;
    const parse = (changed: Record<string, unknown>) => {
      const stage = { ...sampleRecordJson.stages[0], gates: { ...gates, ...changed } };
      return planStatsSchema.safeParse({ ...sampleRecordJson, stages: [stage] });
    };

    expect(parse({}).data?.stages[0]?.gates?.slowest[0]?.label).toBe("acceptance-3");
    expect(parse({ command: "cargo test" }).success).toBe(false);
    expect(parse({ wall_secs: -1 }).success).toBe(false);
    const entry = { label: "acceptance-3", secs: 410, runs: 2, command: "cargo test" };
    expect(parse({ slowest: [entry] }).success).toBe(false);
  });

  it("reads phases and the completion time on a stage summary, and their absence", () => {
    const withSpans = structuredClone(fixtureJson);
    Object.assign(withSpans.status.stages[0], {
      completed_at: null,
      phases: [{ phase: "contract", started_at: "2026-11-21T09:00:00Z", ended_at: null }],
    });
    const parsed = snapshotSchema.parse(withSpans).status.stages[0];

    expect(parsed?.phases?.[0]?.phase).toBe("contract");
    expect(parsed?.completed_at).toBeNull();
    expect(snapshotSchema.parse(fixtureJson).status.stages[0]?.phases).toBeUndefined();
  });

  it("accepts a record without review_rounds and languages, and with them", () => {
    const withFields = planStatsSchema.safeParse(sampleRecordJson);
    expect(withFields.success).toBe(true);
    expect(withFields.data?.languages).toEqual(["rust", "typescript"]);
    expect(withFields.data?.stages.map((stage) => stage.review_rounds)).toEqual([3, undefined, 2]);

    const withoutFields = structuredClone(sampleRecordJson) as Record<string, unknown>;
    delete withoutFields.languages;
    withoutFields.stages = (withoutFields.stages as Array<Record<string, unknown>>).map((stage) => {
      const copy = { ...stage };
      delete copy.review_rounds;
      return copy;
    });
    const parsedWithout = planStatsSchema.safeParse(withoutFields);
    expect(parsedWithout.success).toBe(true);
    expect(parsedWithout.data?.languages).toBeUndefined();
    expect(parsedWithout.data?.stages.every((stage) => stage.review_rounds === undefined)).toBe(
      true,
    );

    const zeroAndEmpty = {
      ...sampleRecordJson,
      languages: [],
      stages: [{ ...sampleRecordJson.stages[0], review_rounds: 0 }],
    };
    const parsedEdge = planStatsSchema.safeParse(zeroAndEmpty);
    expect(parsedEdge.success).toBe(true);
    expect(parsedEdge.data?.languages).toEqual([]);
    expect(parsedEdge.data?.stages[0]?.review_rounds).toBe(0);
  });

  it("rejects a negative or fractional review_rounds and a non-string language", () => {
    const withRounds = (value: unknown) => ({
      ...sampleRecordJson,
      stages: [{ ...sampleRecordJson.stages[0], review_rounds: value }],
    });

    expect(planStatsSchema.safeParse(withRounds(-1)).success).toBe(false);
    expect(planStatsSchema.safeParse(withRounds(1.5)).success).toBe(false);
    expect(planStatsSchema.safeParse(withRounds(null)).success).toBe(false);
    expect(
      planStatsSchema.safeParse({ ...sampleRecordJson, languages: ["rust", 42] }).success,
    ).toBe(false);
    expect(planStatsSchema.safeParse({ ...sampleRecordJson, languages: null }).success).toBe(false);
  });

  it("parses the wait totals and rejects a missing provider, an unknown key and a negative figure", () => {
    const parsed = planStatsSchema.safeParse(sampleRecordJson);
    expect(parsed.success).toBe(true);
    expect(parsed.data?.native_children_unreported).toBe(3);
    expect(parsed.data?.waits?.codex.behind_limit.secs).toBe(40);
    expect(parsed.data?.waits?.claude.shifted_leading).toBe(5);

    expect(
      planStatsSchema.safeParse({ ...sampleRecordJson, native_children_unreported: "3" }).success,
    ).toBe(false);
    expect(
      planStatsSchema.safeParse({ ...sampleRecordJson, native_children_unreported: -1 }).success,
    ).toBe(false);

    const waits = sampleRecordJson.waits;
    expect(
      planStatsSchema.safeParse({ ...sampleRecordJson, waits: { ...waits, claude: undefined } })
        .success,
    ).toBe(false);
    expect(
      planStatsSchema.safeParse({
        ...sampleRecordJson,
        waits: {
          ...waits,
          codex: { ...waits.codex, behind_ceiling: { ...waits.codex.behind_ceiling, extra: 1 } },
        },
      }).success,
    ).toBe(false);
    expect(
      planStatsSchema.safeParse({
        ...sampleRecordJson,
        waits: { ...waits, stages: { secs: -1, count: 0 } },
      }).success,
    ).toBe(false);

    const withoutWaits = structuredClone(sampleRecordJson) as Record<string, unknown>;
    delete withoutWaits.waits;
    delete withoutWaits.native_children_unreported;
    expect(planStatsSchema.safeParse(withoutWaits).success).toBe(true);
  });
});
