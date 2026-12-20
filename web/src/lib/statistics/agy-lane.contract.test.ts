import { expect, it } from "vitest";

import type { PlanModelStats } from "@/api/schema";
import type { GlobalStats } from "@/api/statistics";
import { concurrencyOf, type Concurrency } from "@/lib/statistics/concurrency";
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
function run(data: GlobalStats, chosen: Partial<StatsParams>): Concurrency {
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
    stepSecs: 3600,
  });
}

it("the agy lane counts agy workers and nothing else", () => {
  const ten = at(17, 10);
  const models: PlanModelStats[] = [
    model("claude-sonnet-5-5"),
    model("gpt-6.1-terra", usage(100), "codex"),
    { ...model("gemini-helium"), lane: "agy" },
  ];
  const digest = withWorking(
    plan("mixed", [stage([hour(ten, 3600)])], models),
    ten,
    [2, 2, 2],
    [1, 1, 1],
    [1, 1, 1],
    [1, 1, 1],
  );

  const result = run(stats([digest]), { lane: "agy" });

  expect(result.peak).toMatchObject({ main: 0, subagent: 0, codex: 0, agy: 1, total: 1 });
});
