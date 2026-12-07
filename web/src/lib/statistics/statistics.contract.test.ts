import { afterEach, describe, expect, it } from "vitest";

import fixture from "@/api/fixtures/statistics.json";
import * as statistics from "@/api/statistics";
import { resetModelColors } from "@/lib/model-color";
import * as params from "@/lib/statistics/params";
import * as rates from "@/lib/statistics/rates";
import * as view from "@/lib/statistics/view";

type Usage = { input: number; cache_write: number; cache_read: number; output: number };
type ModelUse = { model: string; lane: "claude" | "codex"; tokens: Usage };

const NO_RATES: rates.RateCard = {};

function usage(input: number, cacheWrite = 0, cacheRead = 0, output = 0): Usage {
  return { input, cache_write: cacheWrite, cache_read: cacheRead, output };
}

/// Epoch seconds of a local wall-clock time, so a slice lands on the same local
/// day and hour in every time zone.
function local(day: number, hour: number): number {
  return new Date(2026, 10, day, hour).getTime() / 1000;
}

/// One plan with one stage; each hour entry carries `executing` seconds only.
function plan(id: string, hours: [number, number][], models: ModelUse[]) {
  const total = models.reduce((sum, m) => sum + m.tokens.input, 0);
  const executing = hours.reduce((sum, [, secs]) => sum + secs, 0);
  const first = hours[0]![0];
  const last = hours[hours.length - 1]![0] + 3600;
  return {
    plan_id: id,
    plan_name: `Plan ${id}`,
    project: "alpha",
    started_at: new Date(first * 1000).toISOString().replace(".000Z", "Z"),
    ended_at: new Date(last * 1000).toISOString().replace(".000Z", "Z"),
    wall_secs: last - first,
    execution_secs: executing,
    stages: [
      {
        stage_type: "standard",
        status: "completed",
        execution_secs: executing,
        tokens: usage(total),
        phase_secs: { contract: 0, executing, adjudication: 0, retry: 0, waiting: 0 },
        hours: hours.map(([at, secs]) => [at, [0, secs, 0, 0, 0]]),
      },
    ],
    models: models.map((m) => ({
      model: m.model,
      effort: null,
      lane: m.lane,
      agents: 1,
      tokens: m.tokens,
    })),
  };
}

function stats(plans: ReturnType<typeof plan>[]): statistics.GlobalStats {
  return statistics.globalStatsSchema.parse({
    schema_version: 1,
    generated_at: "2026-11-20T12:00:00Z",
    plans,
    truncated: false,
    skipped: { unreadable: 0, oversize: 0, unsupported: 0 },
    quota: [],
    upkeep: [],
  });
}

const sonnet = (tokens: Usage): ModelUse => ({
  model: "claude-sonnet-5-5",
  lane: "claude",
  tokens,
});

afterEach(() => resetModelColors());

describe("statistics contract", () => {
  it("previous window is the one immediately before the range", () => {
    const now = new Date(2026, 10, 20, 12);
    const at = (daysBefore: number) => new Date(2026, 10, 20 - daysBefore, 10).getTime() / 1000;
    const plans = [
      plan("recent-1", [[at(5), 3600]], [sonnet(usage(100))]),
      plan("recent-2", [[at(5), 3600]], [sonnet(usage(100))]),
      plan("previous", [[at(40), 3600]], [sonnet(usage(100))]),
      ...[1, 2, 3, 4, 5].map((n) => plan(`old-${n}`, [[at(100), 3600]], [sonnet(usage(100))])),
    ];
    const chosen = { ...params.DEFAULT_PARAMS, range: 30 as const, compare: true };

    const result = view.buildView(stats(plans), chosen, NO_RATES, now);

    expect(result.kpis.plans).toEqual({ current: 2, previous: 1 });
  });

  it("a model without a rate is reported as unpriced and left out of the cost", () => {
    const now = new Date(2026, 10, 20, 12);
    const million = usage(1_000_000, 0, 0, 1_000_000);
    const card: rates.RateCard = {
      "claude-sonnet-5-5": { input: 3, cache_write: 3.75, cache_read: 0.3, output: 15 },
    };
    const data = stats([
      plan(
        "priced",
        [[local(19, 10), 3600]],
        [sonnet(million), { model: "claude-mystery-1", lane: "claude", tokens: million }],
      ),
    ]);
    const chosen = { ...params.DEFAULT_PARAMS, range: 7 as const, unit: "cost" as const };

    const result = view.buildView(data, chosen, card, now);

    expect(rates.usageCost("claude-mystery-1", million, card)).toBeNull();
    expect(rates.usageCost("claude-sonnet-5-5", million, card)).toBeCloseTo(18);
    expect(result.unpriced).toEqual(["claude-mystery-1"]);
    expect(result.kpis.value.current).toBeCloseTo(18);
    expect(result.plans.map((row) => row.value)).toEqual([expect.closeTo(18)]);
  });

  it("malformed url parameters fall back to the defaults", () => {
    const query = new URLSearchParams(
      "range=zzz&from=2026-02-30&to=2026-01-01&dow=9&hours=20-30&unit=dollars&bucket=&sort=drop&dir=up&plan=a%2Fb",
    );

    expect(params.parseParams(query)).toEqual(params.DEFAULT_PARAMS);

    const valid = params.parseParams(new URLSearchParams("range=7&dow=0-4&hours=22-23,0-5"));
    expect(valid.range).toBe(7);
    expect(valid.weekdays).toEqual([0, 1, 2, 3, 4]);
    expect(valid.hours).toEqual([0, 1, 2, 3, 4, 5, 22, 23]);
  });

  it("weekday and hour selection counts only the matching hours", () => {
    // 2026-11-03 is a Tuesday and 2026-11-07 the following Saturday.
    const data = stats([
      plan(
        "week",
        [
          [local(3, 10), 3600],
          [local(7, 22), 1800],
        ],
        [sonnet(usage(300))],
      ),
    ]);
    const now = new Date(2026, 10, 8, 12);
    const span = { ...params.DEFAULT_PARAMS, from: "2026-11-03", to: "2026-11-07" };

    const weekdays = view.buildView(data, { ...span, weekdays: [0, 1, 2, 3, 4] }, NO_RATES, now);
    expect(weekdays.kpis.agentSecs.current).toBe(3600);
    expect(weekdays.kpis.value.current).toBeCloseTo(200);

    const evening = view.buildView(data, { ...span, hours: [20, 21, 22, 23] }, NO_RATES, now);
    expect(evening.kpis.agentSecs.current).toBe(1800);
    expect(evening.kpis.value.current).toBeCloseTo(100);
  });

  it("a plan active on two days is listed on both and counted once", () => {
    const data = stats([
      plan(
        "overnight",
        [
          [local(3, 23), 1800],
          [local(4, 1), 1800],
        ],
        [sonnet(usage(100))],
      ),
    ]);
    const now = new Date(2026, 10, 8, 12);
    const chosen = { ...params.DEFAULT_PARAMS, from: "2026-11-03", to: "2026-11-04" };

    const result = view.buildView(data, chosen, NO_RATES, now);

    const rows = result.days.map((day) => [day.date, day.plans]);
    expect(rows).toEqual([
      ["2026-11-04", 1],
      ["2026-11-03", 1],
    ]);
    expect(result.kpis.plans.current).toBe(1);
  });

  it("a model keeps its colour when a lane filter removes other models", () => {
    const data = stats([
      plan(
        "claude-plan",
        [[local(3, 10), 3600]],
        [{ model: "claude-opus-5-5", lane: "claude", tokens: usage(500) }, sonnet(usage(400))],
      ),
      plan(
        "codex-plan",
        [[local(4, 10), 3600]],
        [{ model: "gpt-6.1-terra", lane: "codex", tokens: usage(300) }],
      ),
    ]);
    const now = new Date(2026, 10, 8, 12);
    const span = { ...params.DEFAULT_PARAMS, from: "2026-11-03", to: "2026-11-04" };
    const colourOf = (result: view.StatsView, model: string) =>
      result.models.find((row) => row.model === model)?.color;

    const all = view.buildView(data, { ...span, lane: "all" }, NO_RATES, now);
    resetModelColors();
    const codex = view.buildView(data, { ...span, lane: "codex" }, NO_RATES, now);

    expect(all.models.map((row) => row.model).sort()).toEqual([
      "claude-opus-5-5",
      "claude-sonnet-5-5",
      "gpt-6.1-terra",
    ]);
    expect(codex.models.map((row) => row.model)).toEqual(["gpt-6.1-terra"]);
    expect(colourOf(all, "gpt-6.1-terra")).toBeTruthy();
    expect(colourOf(codex, "gpt-6.1-terra")).toBe(colourOf(all, "gpt-6.1-terra"));
  });

  it("the wire fixture parses under the strict schema", () => {
    const parsed = statistics.globalStatsSchema.parse(fixture);
    expect(parsed.plans).toHaveLength(3);

    const widened = structuredClone(fixture) as { plans: Record<string, unknown>[] };
    widened.plans[0]!.surprise = true;
    expect(statistics.globalStatsSchema.safeParse(widened).success).toBe(false);
  });
});
