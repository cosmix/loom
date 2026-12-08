import { describe, expect, it } from "vitest";

import fixture from "@/api/fixtures/statistics.json";
import { globalStatsSchema } from "@/api/statistics";
import { stepSecsFor } from "@/lib/statistics/step";
import { at, hour, model, plan, stage, stats, usage, viewOf } from "@/lib/statistics/test-data";

// Tuesday 17 November 10:00 and Saturday 14 November 22:00.
const data = stats(
  [
    plan(
      "week",
      [stage([hour(at(14, 22), 1800), hour(at(17, 10), 3600)])],
      [model("m", usage(300))],
    ),
  ],
  { skipped: { unreadable: 1, oversize: 2, unsupported: 3 }, truncated: true },
);

describe("buildView", () => {
  it("counts only the matching weekdays and hours, in time and in tokens", () => {
    const weekdays = viewOf(data, { weekdays: [0, 1, 2, 3, 4] });
    const evening = viewOf(data, { hours: [22] });

    expect(weekdays.kpis.agentSecs.current).toBe(3600);
    expect(weekdays.kpis.value.current).toBeCloseTo(200);
    expect(evening.kpis.agentSecs.current).toBe(1800);
    expect(evening.kpis.value.current).toBeCloseTo(100);
  });

  it("puts a plan active on two days on both rows and counts it once", () => {
    const result = viewOf(data, { from: "2026-11-14", to: "2026-11-17" });

    expect(result.days.map((day) => day.plans)).toEqual([1, 0, 0, 1]);
    expect(result.kpis.plans.current).toBe(1);
  });

  it("labels the selection with its runs", () => {
    const label = viewOf(data, { weekdays: [0, 1, 2, 3, 4], hours: [9, 10, 11] }).selection.label;

    expect(label).toContain(" · Mon–Fri · 09:00–12:00");
    expect(viewOf(data).selection.label).toContain(" · every weekday · all day");
  });

  it("reports what the archive holds and what it skipped", () => {
    expect(viewOf(data).coverage).toEqual({
      plans: 1,
      activeHours: 2,
      projects: 1,
      firstActive: new Date(2026, 10, 14, 22),
      skipped: 6,
      truncated: true,
    });
  });

  it("returns only finite numbers for an empty archive", () => {
    const result = viewOf(stats([]), { range: "all" });
    const numbers: number[] = [];
    JSON.stringify(result, (_, value: unknown) => {
      if (typeof value === "number") numbers.push(value);
      return value;
    });

    expect(numbers.every(Number.isFinite)).toBe(true);
    expect(result.window.days).toBe(1);
  });

  it("names the unrated models of every plan a figure can draw on", () => {
    const rates = { priced: { input: 1, cache_write: 1, cache_read: 1, output: 1 } };
    // Tuesday 17 and Saturday 14 November, and 1 August, before both periods.
    const reach = stats([
      plan("now", [stage([hour(at(17, 10), 3600)])], [model("priced"), model("z-now", usage(40))]),
      plan("saturday", [stage([hour(at(14, 22), 1800)])], [model("x-saturday")]),
      plan("old", [stage([hour(at(1, 10, 7), 3600)])], [model("b-old"), model("z-now")]),
      plan("other", [stage([hour(at(17, 10), 3600)])], [model("a-other-project")], "beta"),
    ]);
    const weekdays = [0, 1, 2, 3, 4];
    const result = viewOf(reach, { unit: "cost", weekdays, projects: ["alpha"] }, rates);

    expect(result.byWeekday[5].value).toBe(0);
    expect(result.unpriced).toEqual(["b-old", "x-saturday", "z-now"]);
    expect(result.models.map((row) => row.model)).toEqual(["priced", "z-now"]);
    expect(result.kinds.input).toBeCloseTo(140);
    expect(viewOf(reach, { unit: "tokens" }, rates).unpriced).toEqual([]);
  });

  it("reads the wire fixture", () => {
    const result = viewOf(globalStatsSchema.parse(fixture), { range: "all" });

    expect(result.coverage).toMatchObject({ plans: 3, activeHours: 6, projects: 3 });
  });

  describe("concurrency, effort and shape", () => {
    const result = viewOf(globalStatsSchema.parse(fixture), { range: "all" });
    const plans = globalStatsSchema.parse(fixture).plans;

    it("counts the plans with and without an agents series, and those the server left out", () => {
      expect(result.concurrency.plans).toEqual({ withSeries: 2, withoutSeries: 1 });
      expect(result.concurrency.skipped).toBe(1);
      expect(result.concurrency.stepSecs).toBe(stepSecsFor(result.window.days));
      expect(result.concurrency.peak?.total).toBeGreaterThan(0);
    });

    it("reads concurrency over the view's lane", () => {
      const codex = viewOf(globalStatsSchema.parse(fixture), { range: "all", lane: "codex" });

      expect(codex.concurrency.peak?.main ?? 0).toBe(0);
      expect(codex.concurrency.peak?.subagent ?? 0).toBe(0);
    });

    it("totals the agents of the plans' models, in the effort rows and the model mix", () => {
      const agents = plans.flatMap((p) => p.models).reduce((sum, use) => sum + use.agents, 0);

      expect(result.effort.rows.reduce((sum, row) => sum + row.agents, 0)).toBe(agents);
      expect(result.models.reduce((sum, row) => sum + row.agents, 0)).toBe(agents);
      expect(result.effort.byEffort.reduce((sum, row) => sum + row.agents, 0)).toBe(agents);
    });

    it("gives shares of 1 when every model is priced", () => {
      expect(result.effort.rows.reduce((sum, row) => sum + row.share, 0)).toBeCloseTo(1);
      expect(result.effort.byEffort.reduce((sum, row) => sum + row.share, 0)).toBeCloseTo(1);
      expect(result.effort.byEffort.map((row) => row.effort)).toEqual(["high", "medium", null]);
    });

    it("shapes the selected plans with their names", () => {
      expect(result.shape.rows).toHaveLength(3);
      expect(result.shape.rows.map((row) => row.name).sort()).toEqual(
        plans.map((p) => p.plan_name).sort(),
      );
      expect(result.shape.max.wallSecs).toBe(14400);
      expect(result.shape.rows.every((row) => row.freshPerStage > 0)).toBe(true);
    });
  });

  describe("comparison", () => {
    // 7 days ending Friday 20 November: the 14th to the 20th, and the 7th to the 13th before it.
    const both = stats([
      plan("now", [stage([hour(at(17, 10), 3600)])]),
      plan("before", [stage([hour(at(9, 10), 1800)])]),
    ]);
    const alone = stats([plan("now", [stage([hour(at(17, 10), 3600)])])]);
    const days = (span: { from: number; to: number } | null) =>
      span === null ? null : span.to - span.from + 1;

    it("is ready when the period before holds activity, and names that period", () => {
      const { comparison, kpis } = viewOf(both, { range: 7 });

      expect(comparison.state).toBe("ready");
      expect(days(comparison.before)).toBe(7);
      expect(kpis.plans).toEqual({ current: 1, previous: 1 });
    });

    it("is empty when the period before holds no activity", () => {
      const { comparison, kpis } = viewOf(alone, { range: 7 });

      expect(comparison.state).toBe("empty");
      expect(days(comparison.before)).toBe(7);
      expect(kpis.plans.previous).toBeNull();
    });

    it("is off when the operator turned it off, even with activity before", () => {
      const { comparison, kpis } = viewOf(both, { range: 7, compare: false });

      expect(comparison).toEqual({ state: "off", before: null });
      expect(kpis.plans.previous).toBeNull();
    });

    it("has no period before the all preset, whatever the archive holds", () => {
      const { comparison, kpis } = viewOf(both, { range: "all" });

      expect(comparison).toEqual({ state: "all", before: null });
      expect(kpis.plans.previous).toBeNull();
    });

    it("compares explicit dates as it does a preset", () => {
      const { comparison } = viewOf(both, { from: "2026-11-14", to: "2026-11-20" });

      expect(comparison.state).toBe("ready");
    });
  });
});
