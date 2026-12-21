import { afterEach, beforeEach, describe, expect, it } from "vitest";

import fixture from "@/api/fixtures/statistics.json";
import { globalStatsSchema, type GlobalStats } from "@/api/statistics";
import { whenText } from "@/components/statistics/agents-math";
import { concurrencyOf, MAX_STEPS, type Concurrency } from "@/lib/statistics/concurrency";
import { dayOf } from "@/lib/statistics/days";
import { DEFAULT_PARAMS, type StatsParams } from "@/lib/statistics/params";
import { eligibleSlices, filtersOf, resolveWindow, selectSlices } from "@/lib/statistics/select";
import { flatten } from "@/lib/statistics/slices";
import {
  at,
  hour,
  model,
  NOW,
  plan,
  stage,
  stats,
  usage,
  withWorking,
} from "@/lib/statistics/test-data";

/// The figures for `data` under the page's own selection of plans and slices.
function run(data: GlobalStats, chosen: Partial<StatsParams> = {}, stepSecs = 3600): Concurrency {
  const params = { ...DEFAULT_PARAMS, ...chosen };
  const flat = flatten(data);
  const window = resolveWindow(params, dayOf(NOW), flat.firstDay);
  const filters = filtersOf(params);
  const picked = selectSlices(eligibleSlices(flat, filters, params), window, filters);
  return concurrencyOf({
    data,
    chosen: picked,
    window,
    filters,
    lane: params.lane,
    stepSecs,
  });
}

const TEN = at(17, 10);
const CLAUDE = model("claude-sonnet-5-6");
const CODEX = model("gpt-6.1-terra", usage(100), "codex");

// Tuesday 17 November from 10:00, three cells:
//   10:00  a: 1 main                       total 1, one plan
//   10:05  a: 1 main 2 sub, b: 1 main      total 4, two plans
//   10:10  a: 1 main 1 sub, b: 1 main 3 cx total 6, two plans
const a = withWorking(plan("a", [stage([hour(TEN, 3600)])]), TEN, [1, 1, 1], [0, 2, 1]);
const b = withWorking(
  plan("b", [stage([hour(TEN, 3600)])], [CLAUDE, CODEX]),
  TEN + 300,
  [1, 1],
  [0, 0],
  [0, 3],
);
const bare = plan("bare", [stage([hour(TEN, 3600)])]);
const data = stats([a, b, bare]);

describe("concurrencyOf", () => {
  it("adds plans cell by cell and per kind and finds the peak", () => {
    const result = run(data);

    expect(result.peak).toEqual({
      main: 2,
      subagent: 1,
      codex: 3,
      agy: 0,
      total: 6,
      at: TEN + 600,
      plans: 2,
    });
    expect(result.levels).toEqual([
      { agents: 1, secs: 300 },
      { agents: 4, secs: 300 },
      { agents: 6, secs: 300 },
    ]);
    expect(result.workingSecs).toBe(900);
    expect(result.meanWhileWorking).toBeCloseTo(11 / 3);
    expect(result.plans).toEqual({ withSeries: 2, withoutSeries: 1 });
  });

  it("keeps the earliest cell of a tied peak", () => {
    const flat = withWorking(plan("flat", [stage([hour(TEN, 3600)])]), TEN, [2, 2]);

    expect(run(stats([flat])).peak).toMatchObject({
      at: TEN,
      total: 2,
      plans: 1,
    });
  });

  it("counts main and subagents for claude and workers for codex", () => {
    const claude = run(data, { lane: "claude" });
    expect(claude.peak).toEqual({
      main: 2,
      subagent: 2,
      codex: 0,
      agy: 0,
      total: 4,
      at: TEN + 300,
      plans: 2,
    });
    expect(claude.levels.map((level) => level.agents)).toEqual([1, 3, 4]);

    // The lane drops the plans without codex tokens, as the rest of the page does.
    const codex = run(data, { lane: "codex" });
    expect(codex.peak).toEqual({
      main: 0,
      subagent: 0,
      codex: 3,
      agy: 0,
      total: 3,
      at: TEN + 600,
      plans: 1,
    });
    expect(codex.plans).toEqual({ withSeries: 1, withoutSeries: 0 });
  });

  it("keeps agy workers out of the claude lane and counts them in all", () => {
    const digest = withWorking(
      plan("mixed", [stage([hour(TEN, 3600)])], [model("claude-sonnet-5-6")]),
      TEN,
      [1],
      [0],
      [0],
      [3],
    );

    expect(run(stats([digest]), { lane: "claude" }).peak).toMatchObject({ main: 1, agy: 0 });
    expect(run(stats([digest]), { lane: "all" }).peak).toMatchObject({ main: 1, agy: 3, total: 4 });
  });

  it("keeps a cell by its local hour and day and its plan's project", () => {
    const late = at(17, 10, 10) + 55 * 60;
    const across = withWorking(
      plan("across", [stage([hour(TEN, 3600), hour(at(17, 11), 3600)])]),
      late,
      [1, 2],
    );
    expect(run(stats([across]), { hours: [11] }).peak).toMatchObject({
      at: at(17, 11),
      total: 2,
    });
    expect(run(stats([across]), { hours: [10] }).peak).toMatchObject({
      at: late,
      total: 1,
    });

    // A 7-day window starts on Saturday the 14th: the cell before its midnight is out.
    const midnight = at(14, 0);
    const edge = withWorking(plan("edge", [stage([hour(midnight, 600)])]), midnight - 300, [5, 1]);
    expect(run(stats([edge]), { range: 7 }).levels).toEqual([{ agents: 1, secs: 300 }]);

    const elsewhere = withWorking(
      plan("beta", [stage([hour(TEN, 3600)])], [CLAUDE], "beta"),
      TEN,
      [9],
    );
    const chosen = run(stats([a, elsewhere]), { projects: ["alpha"] });
    expect(chosen.peak?.total).toBe(3);
    expect(chosen.plans).toEqual({ withSeries: 1, withoutSeries: 0 });
  });

  it("gives each step its busiest cell and its mean over the step", () => {
    const result = run(data);
    const step = result.steps.find((entry) => entry.at <= TEN && TEN < entry.at + entry.secs);

    expect(result.stepSecs).toBe(3600);
    expect(step?.peak).toEqual({ main: 2, subagent: 1, codex: 3, agy: 0, total: 6 });
    expect(step?.mean.total).toBeCloseTo(11 / 12);
    expect(step?.mean.main).toBeCloseTo(5 / 12);
    expect(step?.mean.subagent).toBeCloseTo(3 / 12);
    expect(step?.mean.codex).toBeCloseTo(3 / 12);
    const idle = result.steps.filter((entry) => entry !== step);
    expect(idle.every((entry) => entry.peak.total === 0 && entry.mean.total === 0)).toBe(true);
    // 30 days ending Friday 20 November, from local midnight to local midnight.
    const last = result.steps[result.steps.length - 1];
    expect(result.steps[0].at).toBe(new Date(2026, 9, 22).getTime() / 1000);
    expect(last.at + last.secs).toBe(new Date(2026, 10, 21).getTime() / 1000);
  });

  it("rounds the step up to whole cells and widens it past the step limit", () => {
    expect(run(data, {}, 1000).stepSecs).toBe(1200);
    const fine = run(data, {}, 300);
    expect(fine.steps.length).toBeLessThanOrEqual(MAX_STEPS);
    expect(fine.stepSecs % 300).toBe(0);
    expect(fine.stepSecs).toBeGreaterThan(300);
  });

  it("reports nothing when no selected plan has a series", () => {
    const result = run(stats([bare]));

    expect(result.peak).toBeNull();
    expect(result.meanWhileWorking).toBeNull();
    expect(result.levels).toEqual([]);
    expect(result.plans).toEqual({ withSeries: 0, withoutSeries: 1 });
  });

  it("reads the wire fixture", () => {
    const result = run(globalStatsSchema.parse(fixture), { range: "all" });

    expect(result.peak).toEqual({
      main: 1,
      subagent: 2,
      codex: 1,
      agy: 0,
      total: 4,
      at: 1793747100,
      plans: 1,
    });
    expect(result.meanWhileWorking).toBeCloseTo(2.4);
    expect(result.plans).toEqual({ withSeries: 2, withoutSeries: 1 });
  });
});

// Daylight saving in Europe/Berlin: clocks went forward on Sunday 29 March 2026 (a 23 hour
// day) and back on Sunday 25 October 2026 (a 25 hour day). `process.env.TZ` is read by the
// date functions at the next call, so it is set per test and put back after.
describe("concurrencyOf across a daylight-saving change", () => {
  /// Local midnight in the zone set below; a date made before `beforeEach` would use the host's.
  const midnight = (month: number, date: number) => new Date(2026, month, date).getTime() / 1000;
  const SPRING = () => midnight(2, 29);
  const AUTUMN = () => midnight(9, 25);
  let zone: string | undefined;

  beforeEach(() => {
    zone = process.env.TZ;
    process.env.TZ = "Europe/Berlin";
  });
  afterEach(() => {
    if (zone === undefined) delete process.env.TZ;
    else process.env.TZ = zone;
  });

  it("starts every daily column on local midnight over a year", () => {
    const result = run(stats([a]), { range: 365 }, 86400);
    const lengths = result.steps.map((step) => step.secs);

    for (const { at } of result.steps) {
      const date = new Date(at * 1000);
      expect([date.getHours(), date.getMinutes()]).toEqual([0, 0]);
      expect(whenText(at, result.stepSecs)).not.toContain(":");
    }
    expect(result.steps).toHaveLength(365);
    expect(lengths.filter((secs) => secs === 82800)).toHaveLength(1);
    expect(lengths.filter((secs) => secs === 90000)).toHaveLength(1);
    expect(result.steps.find((step) => step.at === SPRING())?.secs).toBe(82800);
    expect(result.steps.find((step) => step.at === AUTUMN())?.secs).toBe(90000);
  });

  it("gives a 90 day window over the autumn change 90 whole days", () => {
    const result = run(stats([a]), { range: 90 }, 86400);

    expect(result.steps).toHaveLength(90);
    expect(result.steps.every((step) => step.secs >= 82800)).toBe(true);
    const last = result.steps[89];
    expect(last.at + last.secs).toBe(midnight(10, 21));
  });

  it("divides a daily column's mean by its real length", () => {
    // Every cell of Sunday 29 March, 23 real hours, holds one main agent.
    const start = SPRING();
    const cells = Array.from({ length: 23 * 12 }, () => 1);
    const day = withWorking(plan("dst", [stage([hour(start, 3600)])]), start, cells);
    const flat = flatten(stats([day]));
    const params = { ...DEFAULT_PARAMS, range: "all" as const };
    const window = resolveWindow(params, dayOf(NOW), flat.firstDay);
    const filters = filtersOf(params);
    const out = concurrencyOf({
      data: stats([day]),
      chosen: selectSlices(eligibleSlices(flat, filters, params), window, filters),
      window: { ...window, to: window.from },
      filters,
      lane: "all",
      stepSecs: 86400,
    });

    expect(out.steps).toHaveLength(1);
    expect(out.steps[0].secs).toBe(82800);
    expect(out.steps[0].mean.main).toBeCloseTo(1);
  });

  it("counts the cells of the repeated hour once, in one 2 hour step, on 25 October", () => {
    // Every cell of the 25 real hours of Sunday 25 October holds one main agent.
    const start = AUTUMN();
    const cells = Array.from({ length: 25 * 12 }, () => 1);
    const day = withWorking(plan("dst", [stage([hour(start, 3600)])]), start, cells);
    const out = run(stats([day]), { from: "2026-10-25", to: "2026-10-25" }, 3600);

    // The repeated 02:00 is two real hours long: one step, not two steps of the same label.
    expect(out.steps.filter((step) => step.secs === 7200)).toHaveLength(1);
    expect(out.steps).toHaveLength(24);
    const repeated = out.steps.find((step) => step.secs === 7200)!;
    expect(repeated.at).toBe(start + 2 * 3600);
    expect(repeated.peak.main).toBe(1);
    expect(repeated.mean.main).toBeCloseTo(1);
    // 25 hours of cells, each counted once.
    expect(out.workingSecs).toBe(25 * 3600);
    expect(out.levels).toEqual([{ agents: 1, secs: 25 * 3600 }]);
  });

  it("keeps 6 hour steps on local 00, 06, 12 and 18 across both changes", () => {
    for (const range of [30, 90, 365] as const) {
      const { steps } = run(stats([a]), { range }, 21600);

      for (const [i, { at, secs }] of steps.entries()) {
        const date = new Date(at * 1000);
        expect([date.getMinutes(), date.getHours() % 6]).toEqual([0, 0]);
        expect(secs).toBeGreaterThan(0);
        if (i > 0) expect(at).toBe(steps[i - 1].at + steps[i - 1].secs);
      }
    }
    const spring = run(stats([a]), { range: 365 }, 21600).steps;
    expect(spring.find((step) => step.at === SPRING())?.secs).toBe(5 * 3600);
    const autumn = run(stats([a]), { range: 30 }, 21600).steps;
    expect(autumn.find((step) => step.at === AUTUMN())?.secs).toBe(7 * 3600);
  });
});
