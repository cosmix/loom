import { describe, expect, it } from "vitest";

import { dayFromKey, dayOf, keyOf } from "@/lib/statistics/days";
import { DEFAULT_PARAMS } from "@/lib/statistics/params";
import { previousSpan, resolveWindow } from "@/lib/statistics/select";
import {
  at,
  hour,
  model,
  NOW,
  plan,
  stage,
  stats,
  usage,
  viewOf,
} from "@/lib/statistics/test-data";

const today = dayOf(NOW);

describe("resolveWindow", () => {
  it("holds today and the six days before for the 7 day preset", () => {
    const window = resolveWindow({ ...DEFAULT_PARAMS, range: 7 }, today, null);

    expect([keyOf(window.from), keyOf(window.to), window.days]).toEqual([
      "2026-11-14",
      "2026-11-20",
      7,
    ]);
  });

  it("lets from and to override the preset", () => {
    const params = { ...DEFAULT_PARAMS, range: 7 as const, from: "2026-10-01", to: "2026-10-03" };

    const window = resolveWindow(params, today, null);

    expect([window.days, window.preset]).toEqual([3, null]);
    expect(keyOf(previousSpan(window).from)).toBe("2026-09-28");
    expect(keyOf(previousSpan(window).to)).toBe("2026-09-30");
  });

  it("runs from the oldest slice for all, and from today without one", () => {
    const all = { ...DEFAULT_PARAMS, range: "all" as const };

    expect(resolveWindow(all, today, dayFromKey("2026-11-11")).days).toBe(10);
    expect(resolveWindow(all, today, null).days).toBe(1);
  });

  it("bounds a window typed into the address bar", () => {
    const params = { ...DEFAULT_PARAMS, from: "1000-01-01", to: "9999-12-31" };

    expect(resolveWindow(params, today, null).days).toBe(3660);
  });
});

describe("the previous period", () => {
  const one = (id: string, day: number, start: number, month = 10) =>
    plan(id, [stage([hour(at(day, start, month), 3600)])]);
  // The 7 day window is 14 to 20 November; the one before is 7 to 13 November.
  const data = stats([
    one("now", 17, 10),
    one("before-tuesday", 10, 10),
    one("before-saturday", 7, 10),
    one("before-night", 10, 2),
    one("older", 6, 10),
    one("much-older", 1, 10, 8),
  ]);

  it("is the one immediately before, under the same weekdays and hours", () => {
    const result = viewOf(data, { range: 7, weekdays: [1], hours: [10] });

    expect(result.kpis.plans).toEqual({ current: 1, previous: 1 });
    expect(result.kpis.agentSecs).toEqual({ current: 3600, previous: 3600 });
  });

  it("counts every matching plan of those days only", () => {
    expect(viewOf(data, { range: 7 }).kpis.plans.previous).toBe(3);
  });

  it("is absent for all, with compare off and when it holds nothing", () => {
    expect(viewOf(data, { range: "all" }).kpis.plans.previous).toBeNull();
    expect(viewOf(data, { range: 7, compare: false }).kpis.value.previous).toBeNull();
    const empty = viewOf(data, { from: "2026-09-01", to: "2026-09-02" });
    expect(empty.kpis.plans).toEqual({ current: 1, previous: null });
  });
});

describe("the selection", () => {
  const data = stats([
    plan("claude", [stage([hour(at(17, 10), 3600)])], [model("opus")], "alpha"),
    plan("codex", [stage([hour(at(17, 11), 1800)])], [model("terra", undefined, "codex")], null),
  ]);

  it("drops a plan without usage in the lane and keeps the other's time whole", () => {
    const result = viewOf(data, { lane: "codex" });

    expect(result.plans.map((row) => row.id)).toEqual(["codex"]);
    expect(result.kpis.agentSecs.current).toBe(1800);
    expect(result.heat.cells[1][10]).toBe(0);
  });

  it("drops a plan whose only entry in the lane has no tokens", () => {
    const idle = stats([
      ...data.plans,
      plan(
        "idle",
        [stage([hour(at(17, 12), 600)])],
        [model("opus"), model("terra", usage(0), "codex")],
      ),
    ]);

    const result = viewOf(idle, { lane: "codex" });

    expect(result.plans.map((row) => row.id)).toEqual(["codex"]);
    expect(result.kpis.agentSecs.current).toBe(1800);
  });

  it("keeps a deselected project listed", () => {
    const result = viewOf(data, { projects: ["Unlabelled"] });

    expect(result.projects).toEqual([
      { name: "alpha", plans: 1, selected: false },
      { name: "Unlabelled", plans: 1, selected: true },
    ]);
    expect(result.coverage).toMatchObject({ plans: 1, projects: 1 });
  });
});
